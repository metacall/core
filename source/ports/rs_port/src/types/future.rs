//! asynchronous MetaCall future bindings: `std::future::Future`, blocking waits, and callbacks.

use crate::{
    call::{decode_call_return, raw_args_ptr, IntoArgs},
    error::{AsyncError, CallError, ConversionError, Error, ThrownError},
    ffi::{panic_payload_message, throw_metacall_error},
    runtime::{active_runtime_rc, RuntimeInner},
    value::{FromValue, FromValueOwned, IntoValue, Value, ValueRef, ValueView},
};
use metacall_sys::{
    metacall_await_future, metacall_function_t, metacall_future_t, metacall_value_copy,
    metacall_value_create_null, metacall_value_destroy, metacall_value_t, metacall_value_to_future,
    metacallfv_await_s,
};
use std::{
    ffi::c_void,
    fmt::{self, Debug, Display, Formatter},
    future::{Future as StdFuture, IntoFuture},
    marker::PhantomData,
    mem::ManuallyDrop,
    panic::{catch_unwind, AssertUnwindSafe},
    pin::Pin,
    ptr::{self, NonNull},
    rc::Rc,
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc, Condvar, Mutex,
    },
    task::{Context, Poll, Waker},
    time::{Duration, Instant},
};

// ---------------------------------------------------------------------------
// Callback return adapter (infallible `T: IntoValue` or fallible `Result<T, E>`)
// ---------------------------------------------------------------------------

mod sealed {
    pub struct InfallibleCallback;
    pub struct FallibleCallback;
}

/// converts the return value of a `.then` / `.catch` / `.await_with` / `register_raw` /
/// `closure_raw` closure into a raw MetaCall value owned by C.
pub trait IntoCallbackReturn<M> {
    fn into_callback_raw(self) -> *mut metacall_value_t;
}

impl<T: IntoValue> IntoCallbackReturn<sealed::InfallibleCallback> for T {
    fn into_callback_raw(self) -> *mut metacall_value_t {
        match self.into_raw_value() {
            Ok(ptr) => ptr,
            Err(err) => throw_metacall_error(c"RustConversionError", &err.to_string()),
        }
    }
}

impl<T: IntoValue, E: Display> IntoCallbackReturn<sealed::FallibleCallback> for Result<T, E> {
    fn into_callback_raw(self) -> *mut metacall_value_t {
        match self {
            Ok(val) => match val.into_raw_value() {
                Ok(ptr) => ptr,
                Err(err) => throw_metacall_error(c"RustConversionError", &err.to_string()),
            },
            Err(err) => throw_metacall_error(c"RustError", &err.to_string()),
        }
    }
}

// ---------------------------------------------------------------------------
// Pure-Rust, Miri-testable async context and slot state machine
// ---------------------------------------------------------------------------

/// reference-counted context shared between the Rust caller and C's `void *data` pointer.
///
/// `c_ref_taken` guarantees C's cloned `Arc` reference is reclaimed at most once, even when a
/// loader invokes `reject` synchronously during `metacall_await_future` and then returns `NULL`.
pub(crate) struct AwaitCtx<S> {
    c_ref_taken: AtomicBool,
    state: S,
}

impl<S> AwaitCtx<S> {
    pub(crate) fn new(state: S) -> Arc<Self> {
        Arc::new(Self {
            c_ref_taken: AtomicBool::new(false),
            state,
        })
    }

    pub(crate) fn into_c_ptr(arc: &Arc<Self>) -> *mut c_void {
        Arc::into_raw(Arc::clone(arc)).cast_mut().cast()
    }

    /// claims C's reference inside a callback trampoline.
    ///
    /// # Safety
    /// `raw` must be a live pointer previously produced by [`Self::into_c_ptr`].
    pub(crate) unsafe fn claim_from_c(raw: *mut c_void) -> Option<Arc<Self>> {
        if raw.is_null() {
            return None;
        }
        let ptr = raw.cast::<Self>();
        // SAFETY: `raw` is a valid live `Arc<Self>` pointer until `c_ref_taken` transitions.
        if unsafe { (*ptr).c_ref_taken.swap(true, Ordering::AcqRel) } {
            return None;
        }
        // SAFETY: `swap` returned `false`, so this call exclusively takes ownership of C's ref.
        Some(unsafe { Arc::from_raw(ptr) })
    }

    /// reclaims C's reference on the caller side if C returned `NULL` without invoking a callback.
    ///
    /// # Safety
    /// `raw` must match the pointer handed to C from `&self` (`Arc::as_ptr` equal).
    pub(crate) unsafe fn reclaim_on_null(&self, raw: *mut c_void) {
        if !raw.is_null() && !self.c_ref_taken.swap(true, Ordering::AcqRel) {
            // SAFETY: no callback claimed C's ref and C failed before attaching.
            unsafe { drop(Arc::from_raw(raw.cast::<Self>())) };
        }
    }

    pub(crate) fn state(&self) -> &S {
        &self.state
    }
}

enum SlotState<T> {
    Pending { waker: Option<Waker> },
    Ready(Result<T, Error>),
    Completed,
    Cancelled,
}

pub(crate) struct FutureSlot<T> {
    inner: Mutex<SlotState<T>>,
}

impl<T> FutureSlot<T> {
    pub(crate) fn new() -> Self {
        Self {
            inner: Mutex::new(SlotState::Pending { waker: None }),
        }
    }

    pub(crate) fn is_cancelled(&self) -> bool {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        matches!(*guard, SlotState::Cancelled)
    }

    pub(crate) fn complete(&self, result: Result<T, Error>) {
        let waker = {
            let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            match std::mem::replace(&mut *guard, SlotState::Completed) {
                SlotState::Pending { waker } => {
                    *guard = SlotState::Ready(result);
                    waker
                }
                SlotState::Cancelled => {
                    *guard = SlotState::Cancelled;
                    None
                }
                other => {
                    *guard = other;
                    None
                }
            }
        };
        // always wake outside the lock to avoid deadlocking inline-polling executors.
        if let Some(waker) = waker {
            waker.wake();
        }
    }

    pub(crate) fn cancel(&self) {
        let prev = {
            let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            std::mem::replace(&mut *guard, SlotState::Cancelled)
        };
        // drop any stored `Ready(res)` / `Waker` outside the lock.
        drop(prev);
    }

    pub(crate) fn poll(&self, cx: &mut Context<'_>) -> Poll<Result<T, Error>> {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        match &mut *guard {
            SlotState::Pending { waker } => {
                if !waker.as_ref().is_some_and(|w| w.will_wake(cx.waker())) {
                    *waker = Some(cx.waker().clone());
                }
                Poll::Pending
            }
            SlotState::Ready(_) => {
                let prev = std::mem::replace(&mut *guard, SlotState::Completed);
                match prev {
                    SlotState::Ready(res) => Poll::Ready(res),
                    _ => unreachable!(),
                }
            }
            SlotState::Completed | SlotState::Cancelled => {
                panic!("metacall future polled after completion");
            }
        }
    }
}

enum BlockState<T> {
    Pending,
    Ready(Result<T, Error>),
    Cancelled,
}

pub(crate) struct BlockSlot<T> {
    mutex: Mutex<BlockState<T>>,
    condvar: Condvar,
}

impl<T> BlockSlot<T> {
    pub(crate) fn new() -> Self {
        Self {
            mutex: Mutex::new(BlockState::Pending),
            condvar: Condvar::new(),
        }
    }

    pub(crate) fn is_cancelled(&self) -> bool {
        let guard = self.mutex.lock().unwrap_or_else(|e| e.into_inner());
        matches!(*guard, BlockState::Cancelled)
    }

    pub(crate) fn complete(&self, result: Result<T, Error>) {
        {
            let mut guard = self.mutex.lock().unwrap_or_else(|e| e.into_inner());
            if matches!(*guard, BlockState::Pending) {
                *guard = BlockState::Ready(result);
            }
        }
        self.condvar.notify_one();
    }

    pub(crate) fn wait(&self) -> Result<T, Error> {
        let mut guard = self.mutex.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            match std::mem::replace(&mut *guard, BlockState::Cancelled) {
                BlockState::Pending => {
                    *guard = BlockState::Pending;
                    guard = self.condvar.wait(guard).unwrap_or_else(|e| e.into_inner());
                }
                BlockState::Ready(res) => return res,
                BlockState::Cancelled => return Err(AsyncError::Timeout.into()),
            }
        }
    }

    pub(crate) fn wait_timeout(&self, timeout: Duration) -> Result<T, Error> {
        let Some(deadline) = Instant::now().checked_add(timeout) else {
            return self.wait();
        };
        let mut guard = self.mutex.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            match std::mem::replace(&mut *guard, BlockState::Cancelled) {
                BlockState::Pending => {
                    let Some(remaining) = deadline.checked_duration_since(Instant::now()) else {
                        return Err(AsyncError::Timeout.into());
                    };
                    *guard = BlockState::Pending;
                    let (next, _) = self
                        .condvar
                        .wait_timeout(guard, remaining)
                        .unwrap_or_else(|e| e.into_inner());
                    guard = next;
                }
                BlockState::Ready(res) => return res,
                BlockState::Cancelled => return Err(AsyncError::Timeout.into()),
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Cross-thread raw value carrier for `!Send` return handles (`Value`, `Object`, ...)
// ---------------------------------------------------------------------------

/// exclusively owned `metacall_value_t` copied on the foreign runtime thread and handed back to
/// the MetaCall init thread (matching `node_loader_impl_func_call_safe`'s cross-thread transfer).
struct SendRawValue(NonNull<metacall_value_t>);

// SAFETY: `SendRawValue` holds unique ownership of a freshly copied `metacall_value_t`, never
// aliased across threads, and `LocalFuture` / `block_on` keep `RuntimeInner` alive until after
// `SendRawValue` is either unwrapped on the MetaCall thread or destroyed.
unsafe impl Send for SendRawValue {}

impl SendRawValue {
    fn clone_from_c_arg(arg: *mut metacall_value_t) -> Result<Self, ConversionError> {
        // SAFETY: `arg` is valid for the duration of the loader's resolve callback.
        let copied = if arg.is_null() {
            unsafe { metacall_value_create_null() }
        } else {
            unsafe { metacall_value_copy(arg) }
        };
        NonNull::new(copied)
            .map(Self)
            .ok_or(ConversionError::AllocationFailed)
    }

    fn into_value(self, runtime: Option<Rc<RuntimeInner>>) -> Value {
        let this = ManuallyDrop::new(self);
        Value::from_raw_with_runtime(this.0.as_ptr(), runtime)
            .expect("SendRawValue pointer is non-null")
    }
}

impl Drop for SendRawValue {
    fn drop(&mut self) {
        // SAFETY: uniquely owned and not yet transferred to a `Value`.
        unsafe { metacall_value_destroy(self.0.as_ptr()) };
    }
}

fn thrown_error_from_raw(raw: *mut metacall_value_t) -> ThrownError {
    // SAFETY: `raw` is borrowed for the duration of the loader's reject callback.
    match unsafe { ValueRef::from_raw(raw) } {
        Some(v) => match v.view() {
            ValueView::Throwable(th) => th.to_thrown_error(),
            ValueView::Exception(ex) => ex.to_thrown_error(),
            ValueView::String(s) => {
                let msg = s.to_string_lossy().into_owned();
                ThrownError {
                    display: msg.clone(),
                    message: msg,
                    label: None,
                    code: 0,
                    stacktrace: None,
                }
            }
            other => {
                let msg = format!("{other:?}");
                ThrownError {
                    display: msg.clone(),
                    message: msg,
                    label: None,
                    code: 0,
                    stacktrace: None,
                }
            }
        },
        None => ThrownError {
            message: "promise rejected with null".to_owned(),
            label: None,
            code: 0,
            stacktrace: None,
            display: "promise rejected with null".to_owned(),
        },
    }
}

// ---------------------------------------------------------------------------
// C trampolines: typed `Send` future, raw `LocalFuture`, blocking wait, callbacks
// ---------------------------------------------------------------------------

unsafe extern "C" fn typed_future_resolve<T>(
    arg: *mut metacall_value_t,
    data: *mut c_void,
) -> *mut metacall_value_t
where
    T: for<'a> FromValue<'a> + Send + 'static,
{
    let _ = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: `data` was produced by `AwaitCtx::into_c_ptr`.
        let Some(ctx) = (unsafe { AwaitCtx::<FutureSlot<T>>::claim_from_c(data) }) else {
            return;
        };
        if ctx.state().is_cancelled() {
            return;
        }
        let decoded = catch_unwind(AssertUnwindSafe(|| {
            // SAFETY: `arg` is valid for the duration of this callback.
            match unsafe { ValueRef::from_raw(arg) } {
                Some(v) => T::from_value(v).map_err(Error::Conversion),
                None => {
                    let null = Value::null().map_err(Error::Conversion)?;
                    T::from_value(null.as_ref()).map_err(Error::Conversion)
                }
            }
        }));
        match decoded {
            Ok(res) => ctx.state().complete(res),
            Err(payload) => {
                ctx.state()
                    .complete(Err(AsyncError::CallbackPanicked(panic_payload_message(
                        payload,
                    ))
                    .into()))
            }
        }
    }));
    ptr::null_mut()
}

unsafe extern "C" fn typed_future_reject<T>(
    arg: *mut metacall_value_t,
    data: *mut c_void,
) -> *mut metacall_value_t
where
    T: Send + 'static,
{
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let Some(ctx) = (unsafe { AwaitCtx::<FutureSlot<T>>::claim_from_c(data) }) else {
            return;
        };
        if ctx.state().is_cancelled() {
            return;
        }
        match catch_unwind(AssertUnwindSafe(|| thrown_error_from_raw(arg))) {
            Ok(thrown) => ctx
                .state()
                .complete(Err(AsyncError::Rejected(Box::new(thrown)).into())),
            Err(payload) => {
                ctx.state()
                    .complete(Err(AsyncError::CallbackPanicked(panic_payload_message(
                        payload,
                    ))
                    .into()))
            }
        }
    }));
    ptr::null_mut()
}

unsafe extern "C" fn raw_future_resolve(
    arg: *mut metacall_value_t,
    data: *mut c_void,
) -> *mut metacall_value_t {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let Some(ctx) = (unsafe { AwaitCtx::<FutureSlot<SendRawValue>>::claim_from_c(data) })
        else {
            return;
        };
        if ctx.state().is_cancelled() {
            return;
        }
        match catch_unwind(AssertUnwindSafe(|| {
            SendRawValue::clone_from_c_arg(arg).map_err(Error::Conversion)
        })) {
            Ok(res) => ctx.state().complete(res),
            Err(payload) => {
                ctx.state()
                    .complete(Err(AsyncError::CallbackPanicked(panic_payload_message(
                        payload,
                    ))
                    .into()))
            }
        }
    }));
    ptr::null_mut()
}

unsafe extern "C" fn raw_future_reject(
    arg: *mut metacall_value_t,
    data: *mut c_void,
) -> *mut metacall_value_t {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let Some(ctx) = (unsafe { AwaitCtx::<FutureSlot<SendRawValue>>::claim_from_c(data) })
        else {
            return;
        };
        if ctx.state().is_cancelled() {
            return;
        }
        match catch_unwind(AssertUnwindSafe(|| thrown_error_from_raw(arg))) {
            Ok(thrown) => ctx
                .state()
                .complete(Err(AsyncError::Rejected(Box::new(thrown)).into())),
            Err(payload) => {
                ctx.state()
                    .complete(Err(AsyncError::CallbackPanicked(panic_payload_message(
                        payload,
                    ))
                    .into()))
            }
        }
    }));
    ptr::null_mut()
}

unsafe extern "C" fn block_resolve(
    arg: *mut metacall_value_t,
    data: *mut c_void,
) -> *mut metacall_value_t {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let Some(ctx) = (unsafe { AwaitCtx::<BlockSlot<SendRawValue>>::claim_from_c(data) }) else {
            return;
        };
        if ctx.state().is_cancelled() {
            return;
        }
        match catch_unwind(AssertUnwindSafe(|| {
            SendRawValue::clone_from_c_arg(arg).map_err(Error::Conversion)
        })) {
            Ok(res) => ctx.state().complete(res),
            Err(payload) => {
                ctx.state()
                    .complete(Err(AsyncError::CallbackPanicked(panic_payload_message(
                        payload,
                    ))
                    .into()))
            }
        }
    }));
    ptr::null_mut()
}

unsafe extern "C" fn block_reject(
    arg: *mut metacall_value_t,
    data: *mut c_void,
) -> *mut metacall_value_t {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let Some(ctx) = (unsafe { AwaitCtx::<BlockSlot<SendRawValue>>::claim_from_c(data) }) else {
            return;
        };
        if ctx.state().is_cancelled() {
            return;
        }
        match catch_unwind(AssertUnwindSafe(|| thrown_error_from_raw(arg))) {
            Ok(thrown) => ctx
                .state()
                .complete(Err(AsyncError::Rejected(Box::new(thrown)).into())),
            Err(payload) => {
                ctx.state()
                    .complete(Err(AsyncError::CallbackPanicked(panic_payload_message(
                        payload,
                    ))
                    .into()))
            }
        }
    }));
    ptr::null_mut()
}

type CallbackFn = Box<dyn FnOnce(ValueRef<'_>) -> *mut metacall_value_t + Send + 'static>;

struct CallbackPair {
    resolve: Option<CallbackFn>,
    reject: Option<CallbackFn>,
}

fn invoke_callback_slot(
    arg: *mut metacall_value_t,
    data: *mut c_void,
    is_resolve: bool,
) -> *mut metacall_value_t {
    let outcome = catch_unwind(AssertUnwindSafe(|| {
        let Some(ctx) = (unsafe { AwaitCtx::<Mutex<CallbackPair>>::claim_from_c(data) }) else {
            return ptr::null_mut();
        };
        let pair = {
            let mut guard = ctx.state().lock().unwrap_or_else(|e| e.into_inner());
            CallbackPair {
                resolve: guard.resolve.take(),
                reject: guard.reject.take(),
            }
        };
        let cb = if is_resolve {
            drop(pair.reject);
            pair.resolve
        } else {
            drop(pair.resolve);
            pair.reject
        };

        let Some(cb) = cb else {
            // pass-through when the other branch was omitted (`then` / `catch`).
            return if arg.is_null() {
                ptr::null_mut()
            } else {
                // SAFETY: `arg` is valid for the callback duration; return an owned copy to C.
                unsafe { metacall_value_copy(arg) }
            };
        };

        // SAFETY: `arg` is valid for the duration of this callback.
        match unsafe { ValueRef::from_raw(arg) } {
            Some(v) => cb(v),
            None => match Value::null() {
                Ok(null) => cb(null.as_ref()),
                Err(_) => ptr::null_mut(),
            },
        }
    }));

    match outcome {
        Ok(ptr) => ptr,
        Err(payload) => {
            let msg = panic_payload_message(payload);
            throw_metacall_error(c"RustPanic", &msg)
        }
    }
}

unsafe extern "C" fn chain_resolve(
    arg: *mut metacall_value_t,
    data: *mut c_void,
) -> *mut metacall_value_t {
    invoke_callback_slot(arg, data, true)
}

unsafe extern "C" fn chain_reject(
    arg: *mut metacall_value_t,
    data: *mut c_void,
) -> *mut metacall_value_t {
    invoke_callback_slot(arg, data, false)
}

// ---------------------------------------------------------------------------
// Public `std::future::Future` wrappers
// ---------------------------------------------------------------------------

/// `Send + Unpin` Rust [`std::future::Future`] backed by a MetaCall future or async call.
///
/// decodes `T` directly on the foreign runtime's settlement thread without cloning the C value,
/// so `MetaCallFuture<T>` can be moved into multi-threaded executors such as `tokio::spawn`.
/// for `!Send` MetaCall handle types (`Value`, `Object`, `Function`, `Class`), use
/// [`LocalFuture`].
///
/// # Examples
///
/// ```compile_fail
/// fn assert_send<T: Send>() {}
/// // `Value` is `!Send`, so `MetaCallFuture<Value>` is rejected.
/// assert_send::<metacall::MetaCallFuture<metacall::Value>>();
/// ```
pub struct MetaCallFuture<T: Send + 'static> {
    ctx: Arc<AwaitCtx<FutureSlot<T>>>,
    live_counter: Option<Arc<AtomicUsize>>,
}

impl<T: Send + 'static> MetaCallFuture<T> {
    fn new(ctx: Arc<AwaitCtx<FutureSlot<T>>>, live_counter: Option<Arc<AtomicUsize>>) -> Self {
        if let Some(counter) = &live_counter {
            counter.fetch_add(1, Ordering::AcqRel);
        }
        Self { ctx, live_counter }
    }
}

impl<T: Send + 'static> StdFuture for MetaCallFuture<T> {
    type Output = Result<T, Error>;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        self.ctx.state().poll(cx)
    }
}

impl<T: Send + 'static> Drop for MetaCallFuture<T> {
    fn drop(&mut self) {
        self.ctx.state().cancel();
        if let Some(counter) = self.live_counter.take() {
            counter.fetch_sub(1, Ordering::AcqRel);
        }
    }
}

impl<T: Send + 'static> Debug for MetaCallFuture<T> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("MetaCallFuture").finish_non_exhaustive()
    }
}

enum LocalFutureInner {
    Pending(Arc<AwaitCtx<FutureSlot<SendRawValue>>>),
    Immediate(Option<Error>),
}

/// `!Send + Unpin` Rust [`std::future::Future`] backed by a MetaCall future or async call.
///
/// supports any [`FromValueOwned`] output including `!Send` MetaCall handles (`Value`, `Object`,
/// `Function`, `Class`, `Future`, `Result<T, Throwable>`) and keeps the active [`MetaCall`](crate::MetaCall)
/// runtime alive until dropped.
///
/// # Examples
///
/// ```compile_fail
/// fn assert_send<T: Send>() {}
/// assert_send::<metacall::LocalFuture<metacall::Value>>();
/// ```
pub struct LocalFuture<R: FromValueOwned> {
    inner: LocalFutureInner,
    runtime: Option<Rc<RuntimeInner>>,
    _marker: PhantomData<fn() -> R>,
}

impl<R: FromValueOwned> StdFuture for LocalFuture<R> {
    type Output = Result<R, Error>;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let this = self.as_mut().get_mut();
        match &mut this.inner {
            LocalFutureInner::Pending(ctx) => match ctx.state().poll(cx) {
                Poll::Pending => Poll::Pending,
                Poll::Ready(Ok(raw)) => {
                    let value = raw.into_value(this.runtime.clone());
                    Poll::Ready(decode_call_return(value))
                }
                Poll::Ready(Err(err)) => Poll::Ready(Err(err)),
            },
            LocalFutureInner::Immediate(err) => {
                let err = err.take().expect("metacall future polled after completion");
                Poll::Ready(Err(err))
            }
        }
    }
}

impl<R: FromValueOwned> Drop for LocalFuture<R> {
    fn drop(&mut self) {
        if let LocalFutureInner::Pending(ctx) = &self.inner {
            ctx.state().cancel();
        }
    }
}

impl<R: FromValueOwned> Debug for LocalFuture<R> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("LocalFuture").finish_non_exhaustive()
    }
}

// ---------------------------------------------------------------------------
// Internal attachment helpers (shared by `Future` and `call_async*`)
// ---------------------------------------------------------------------------

fn attach_future_typed<T>(
    raw_future: *mut metacall_future_t,
    live_counter: Option<Arc<AtomicUsize>>,
) -> Result<MetaCallFuture<T>, Error>
where
    T: for<'a> FromValue<'a> + Send + 'static,
{
    let ctx = AwaitCtx::new(FutureSlot::<T>::new());
    let c_ptr = AwaitCtx::into_c_ptr(&ctx);
    // SAFETY: `raw_future` is live; both resolve and reject trampolines are non-null and
    // unwind-safe; `c_ptr` owns one `Arc` refcount.
    let ret = unsafe {
        metacall_await_future(
            raw_future,
            Some(typed_future_resolve::<T>),
            Some(typed_future_reject::<T>),
            c_ptr,
        )
    };
    if ret.is_null() {
        // SAFETY: `c_ptr` came from `ctx`.
        unsafe { ctx.reclaim_on_null(c_ptr) };
        return Err(AsyncError::AwaitFailed.into());
    }
    // drop the chained Promise handle; V8 keeps the reaction callbacks alive on the original.
    // SAFETY: `ret` is non-null and owned by the caller.
    unsafe { metacall_value_destroy(ret) };
    Ok(MetaCallFuture::new(ctx, live_counter))
}

fn attach_future_local<R: FromValueOwned>(
    raw_future: *mut metacall_future_t,
    runtime: Option<Rc<RuntimeInner>>,
) -> Result<LocalFuture<R>, Error> {
    let ctx = AwaitCtx::new(FutureSlot::<SendRawValue>::new());
    let c_ptr = AwaitCtx::into_c_ptr(&ctx);
    let ret = unsafe {
        metacall_await_future(
            raw_future,
            Some(raw_future_resolve),
            Some(raw_future_reject),
            c_ptr,
        )
    };
    if ret.is_null() {
        unsafe { ctx.reclaim_on_null(c_ptr) };
        return Err(AsyncError::AwaitFailed.into());
    }
    unsafe { metacall_value_destroy(ret) };
    Ok(LocalFuture {
        inner: LocalFutureInner::Pending(ctx),
        runtime,
        _marker: PhantomData,
    })
}

fn attach_future_block(
    raw_future: *mut metacall_future_t,
) -> Result<Arc<AwaitCtx<BlockSlot<SendRawValue>>>, Error> {
    let ctx = AwaitCtx::new(BlockSlot::<SendRawValue>::new());
    let c_ptr = AwaitCtx::into_c_ptr(&ctx);
    let ret = unsafe {
        metacall_await_future(raw_future, Some(block_resolve), Some(block_reject), c_ptr)
    };
    if ret.is_null() {
        unsafe { ctx.reclaim_on_null(c_ptr) };
        return Err(AsyncError::AwaitFailed.into());
    }
    unsafe { metacall_value_destroy(ret) };
    Ok(ctx)
}

fn attach_future_callbacks(
    raw_future: *mut metacall_future_t,
    resolve: Option<CallbackFn>,
    reject: Option<CallbackFn>,
    runtime: Option<Rc<RuntimeInner>>,
) -> Result<Future, Error> {
    let ctx = AwaitCtx::new(Mutex::new(CallbackPair { resolve, reject }));
    let c_ptr = AwaitCtx::into_c_ptr(&ctx);
    // always attach both resolve and reject trampolines so C never drops `c_ptr` without cleanup.
    let ret = unsafe {
        metacall_await_future(raw_future, Some(chain_resolve), Some(chain_reject), c_ptr)
    };
    if ret.is_null() {
        unsafe { ctx.reclaim_on_null(c_ptr) };
        return Err(AsyncError::AwaitFailed.into());
    }
    let val = Value::from_raw_with_runtime(ret, runtime).ok_or(AsyncError::AwaitFailed)?;
    if val.kind() == Some(crate::ValueType::Future) {
        Ok(Future::from_checked_value(val))
    } else {
        Err(ConversionError::TypeMismatch {
            expected: "future",
            actual: val.kind(),
        }
        .into())
    }
}

/// invokes `func` asynchronously in a single `metacallfv_await_s` call, returning a `Send` future.
pub(crate) fn call_fn_async_typed<T>(
    func: *mut metacall_function_t,
    args: impl IntoArgs,
    live_counter: Option<Arc<AtomicUsize>>,
) -> Result<MetaCallFuture<T>, Error>
where
    T: for<'a> FromValue<'a> + Send + 'static,
{
    // create `AwaitCtx` inside `with_raw_args` so a conversion error or panic in `IntoArgs`
    // never allocates or leaks a C-side `Arc` reference.
    args.with_raw_args(|raw_args| {
        let ctx = AwaitCtx::new(FutureSlot::<T>::new());
        let c_ptr = AwaitCtx::into_c_ptr(&ctx);
        let ptr = raw_args_ptr(raw_args);
        let len = raw_args.len();
        // SAFETY: `func` is valid, `ptr` is non-null (`metacall_null_args` when empty),
        // `ArgsGuard` destroys `raw_args` after `metacallfv_await_s` returns.
        let raw = unsafe {
            metacallfv_await_s(
                func,
                ptr,
                len,
                Some(typed_future_resolve::<T>),
                Some(typed_future_reject::<T>),
                c_ptr,
            )
        };
        if raw.is_null() {
            unsafe { ctx.reclaim_on_null(c_ptr) };
            return Err(AsyncError::AwaitFailed.into());
        }
        // guard against synchronous throwables returned instead of a future: reclaim `c_ptr`
        // if C did not take it and surface the error immediately instead of hanging forever.
        if let Some(vref) = unsafe { ValueRef::from_raw(raw) } {
            if let ValueView::Throwable(th) = vref.view() {
                let thrown = th.to_thrown_error();
                unsafe {
                    metacall_value_destroy(raw);
                    ctx.reclaim_on_null(c_ptr);
                }
                return Err(CallError::Thrown(Box::new(thrown)).into());
            }
        }
        unsafe { metacall_value_destroy(raw) };
        Ok(MetaCallFuture::new(ctx, live_counter))
    })?
}

/// invokes `func` asynchronously in a single `metacallfv_await_s` call, returning a `!Send`
/// [`LocalFuture`] that supports MetaCall handle return types.
pub(crate) fn call_fn_async_local<R: FromValueOwned>(
    func: *mut metacall_function_t,
    args: impl IntoArgs,
    runtime: Option<Rc<RuntimeInner>>,
) -> Result<LocalFuture<R>, Error> {
    args.with_raw_args(|raw_args| {
        let ctx = AwaitCtx::new(FutureSlot::<SendRawValue>::new());
        let c_ptr = AwaitCtx::into_c_ptr(&ctx);
        let ptr = raw_args_ptr(raw_args);
        let len = raw_args.len();
        let raw = unsafe {
            metacallfv_await_s(
                func,
                ptr,
                len,
                Some(raw_future_resolve),
                Some(raw_future_reject),
                c_ptr,
            )
        };
        if raw.is_null() {
            unsafe { ctx.reclaim_on_null(c_ptr) };
            return Err(AsyncError::AwaitFailed.into());
        }
        if let Some(vref) = unsafe { ValueRef::from_raw(raw) } {
            if let ValueView::Throwable(th) = vref.view() {
                let thrown = th.to_thrown_error();
                unsafe {
                    metacall_value_destroy(raw);
                    ctx.reclaim_on_null(c_ptr);
                }
                return Err(CallError::Thrown(Box::new(thrown)).into());
            }
        }
        unsafe { metacall_value_destroy(raw) };
        Ok(LocalFuture {
            inner: LocalFutureInner::Pending(ctx),
            runtime,
            _marker: PhantomData,
        })
    })?
}

/// invokes `func` asynchronously via `metacallfv_await_s` with explicit resolve/reject callbacks.
pub(crate) fn call_fn_await_with<R1, M1, R2, M2, F1, F2>(
    func: *mut metacall_function_t,
    args: impl IntoArgs,
    on_resolve: F1,
    on_reject: F2,
    runtime: Option<Rc<RuntimeInner>>,
) -> Result<Future, Error>
where
    R1: IntoCallbackReturn<M1>,
    R2: IntoCallbackReturn<M2>,
    F1: FnOnce(ValueRef<'_>) -> R1 + Send + 'static,
    F2: FnOnce(ValueRef<'_>) -> R2 + Send + 'static,
{
    args.with_raw_args(|raw_args| {
        let resolve: CallbackFn = Box::new(move |v| on_resolve(v).into_callback_raw());
        let reject: CallbackFn = Box::new(move |v| on_reject(v).into_callback_raw());
        let ctx = AwaitCtx::new(Mutex::new(CallbackPair {
            resolve: Some(resolve),
            reject: Some(reject),
        }));
        let c_ptr = AwaitCtx::into_c_ptr(&ctx);
        let ptr = raw_args_ptr(raw_args);
        let len = raw_args.len();
        let raw = unsafe {
            metacallfv_await_s(
                func,
                ptr,
                len,
                Some(chain_resolve),
                Some(chain_reject),
                c_ptr,
            )
        };
        if raw.is_null() {
            unsafe { ctx.reclaim_on_null(c_ptr) };
            return Err(AsyncError::AwaitFailed.into());
        }
        let val = Value::from_raw_with_runtime(raw, runtime).ok_or(AsyncError::AwaitFailed)?;
        if val.kind() == Some(crate::ValueType::Future) {
            Ok(Future::from_checked_value(val))
        } else {
            Err(ConversionError::TypeMismatch {
                expected: "future",
                actual: val.kind(),
            }
            .into())
        }
    })?
}

pub(crate) fn call_global_async_typed<T>(
    name: &str,
    args: impl IntoArgs,
    live_counter: Option<Arc<AtomicUsize>>,
) -> Result<MetaCallFuture<T>, Error>
where
    T: for<'a> FromValue<'a> + Send + 'static,
{
    let raw_fn = crate::ffi::with_cstr(name, |c_name| unsafe {
        metacall_sys::metacall_function(c_name)
    })?;
    if raw_fn.is_null() {
        return Err(CallError::NotFound {
            name: name.to_owned(),
        }
        .into());
    }
    call_fn_async_typed(raw_fn, args, live_counter)
}

pub(crate) fn call_global_async_local<R: FromValueOwned>(
    name: &str,
    args: impl IntoArgs,
    runtime: Option<Rc<RuntimeInner>>,
) -> Result<LocalFuture<R>, Error> {
    let raw_fn = crate::ffi::with_cstr(name, |c_name| unsafe {
        metacall_sys::metacall_function(c_name)
    })?;
    if raw_fn.is_null() {
        return Err(CallError::NotFound {
            name: name.to_owned(),
        }
        .into());
    }
    call_fn_async_local(raw_fn, args, runtime)
}

pub(crate) fn call_handle_async_typed<T>(
    handle: *mut metacall_sys::metacall_handle_t,
    name: &str,
    args: impl IntoArgs,
    live_counter: Option<Arc<AtomicUsize>>,
) -> Result<MetaCallFuture<T>, Error>
where
    T: for<'a> FromValue<'a> + Send + 'static,
{
    let raw_fn = crate::ffi::with_cstr(name, |c_name| unsafe {
        metacall_sys::metacall_handle_function(handle, c_name)
    })?;
    if raw_fn.is_null() {
        return Err(CallError::NotFound {
            name: name.to_owned(),
        }
        .into());
    }
    call_fn_async_typed(raw_fn, args, live_counter)
}

pub(crate) fn call_handle_async_local<R: FromValueOwned>(
    handle: *mut metacall_sys::metacall_handle_t,
    name: &str,
    args: impl IntoArgs,
    runtime: Option<Rc<RuntimeInner>>,
) -> Result<LocalFuture<R>, Error> {
    let raw_fn = crate::ffi::with_cstr(name, |c_name| unsafe {
        metacall_sys::metacall_handle_function(handle, c_name)
    })?;
    if raw_fn.is_null() {
        return Err(CallError::NotFound {
            name: name.to_owned(),
        }
        .into());
    }
    call_fn_async_local(raw_fn, args, runtime)
}

// ---------------------------------------------------------------------------
// `FutureRef` and `Future`
// ---------------------------------------------------------------------------

/// zero-copy borrowed reference to a `METACALL_FUTURE` value.
#[derive(Clone, Copy)]
pub struct FutureRef<'a> {
    value: ValueRef<'a>,
}

impl<'a> FutureRef<'a> {
    pub(crate) fn from_checked_value(value: ValueRef<'a>) -> Self {
        Self { value }
    }

    pub fn as_value_ref(self) -> ValueRef<'a> {
        self.value
    }

    pub fn as_raw_future(self) -> *mut metacall_future_t {
        // SAFETY: `self.value` is a live `METACALL_FUTURE`.
        unsafe { metacall_value_to_future(self.value.as_raw()) }
    }

    /// attaches both resolve and reject callbacks, returning the chained [`Future`].
    ///
    /// note on `node_loader` behavior: `node_loader_impl_async_func_{resolve,reject}` converts a
    /// `METACALL_THROWABLE` returned from a callback (including `Err` or a caught Rust panic) into
    /// a JS `Error` value without calling `napi_throw`, so the chained JS promise settles with
    /// that error value rather than rejecting.
    pub fn await_with<R1, M1, R2, M2, F1, F2>(
        self,
        on_resolve: F1,
        on_reject: F2,
    ) -> Result<Future, Error>
    where
        R1: IntoCallbackReturn<M1>,
        R2: IntoCallbackReturn<M2>,
        F1: FnOnce(ValueRef<'_>) -> R1 + Send + 'static,
        F2: FnOnce(ValueRef<'_>) -> R2 + Send + 'static,
    {
        let resolve: CallbackFn = Box::new(move |v| on_resolve(v).into_callback_raw());
        let reject: CallbackFn = Box::new(move |v| on_reject(v).into_callback_raw());
        attach_future_callbacks(
            self.as_raw_future(),
            Some(resolve),
            Some(reject),
            active_runtime_rc(),
        )
    }

    /// attaches a resolve callback, returning the chained [`Future`].
    ///
    /// registers an internal cleanup reject trampoline so Rust's callback allocation never leaks if
    /// the promise rejects. note: `node_loader` converts a reject handler's return value (as well
    /// as `Err`/panic throwables from `on_resolve`) without re-throwing into JS, so use
    /// [`Self::await_with`] or [`Future::into_typed`] when you need explicit rejection handling.
    pub fn then<R, M, F>(self, on_resolve: F) -> Result<Future, Error>
    where
        R: IntoCallbackReturn<M>,
        F: FnOnce(ValueRef<'_>) -> R + Send + 'static,
    {
        let resolve: CallbackFn = Box::new(move |v| on_resolve(v).into_callback_raw());
        attach_future_callbacks(
            self.as_raw_future(),
            Some(resolve),
            None,
            active_runtime_rc(),
        )
    }

    /// attaches a reject callback, forwarding resolved values unchanged into the chained [`Future`].
    ///
    /// see [`Self::await_with`] regarding `node_loader` settling `Err`/panic throwables as values.
    pub fn catch<R, M, F>(self, on_reject: F) -> Result<Future, Error>
    where
        R: IntoCallbackReturn<M>,
        F: FnOnce(ValueRef<'_>) -> R + Send + 'static,
    {
        let reject: CallbackFn = Box::new(move |v| on_reject(v).into_callback_raw());
        attach_future_callbacks(
            self.as_raw_future(),
            None,
            Some(reject),
            active_runtime_rc(),
        )
    }

    /// blocks the current thread until this future settles, requiring no async executor.
    pub fn block_on<R: FromValueOwned>(self) -> Result<R, Error> {
        let ctx = attach_future_block(self.as_raw_future())?;
        let raw = ctx.state().wait()?;
        let val = raw.into_value(active_runtime_rc());
        decode_call_return(val)
    }

    /// blocks the current thread until this future settles or `timeout` elapses.
    pub fn block_on_timeout<R: FromValueOwned>(self, timeout: Duration) -> Result<R, Error> {
        let ctx = attach_future_block(self.as_raw_future())?;
        let raw = ctx.state().wait_timeout(timeout)?;
        let val = raw.into_value(active_runtime_rc());
        decode_call_return(val)
    }

    pub fn to_owned(self) -> Result<Future, ConversionError> {
        Ok(Future::from_checked_value(self.value.to_owned()?))
    }
}

impl Debug for FutureRef<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("FutureRef")
            .field("ptr", &self.as_raw_future())
            .finish()
    }
}

/// owned RAII handle to a `METACALL_FUTURE` value.
///
/// `!Send` and `!Sync`. supports `.await` directly via [`IntoFuture`] (yielding `Result<Value, Error>`),
/// `Send` typed futures via [`Future::into_typed`], `!Send` typed futures via
/// [`Future::into_local`], zero-executor blocking via [`Future::block_on`], and callback
/// chaining via [`Future::await_with`], [`Future::then`], and [`Future::catch`].
///
/// note: MetaCall's C core does not expose a context destructor for unsettled promises, so
/// attaching callbacks to a promise that never settles before process exit leaks its Rust context
/// safely without UB.
#[derive(Clone)]
pub struct Future(Value);

impl Future {
    pub(crate) fn from_checked_value(value: Value) -> Self {
        Self(value)
    }

    pub fn as_ref(&self) -> FutureRef<'_> {
        FutureRef::from_checked_value(self.0.as_ref())
    }

    pub fn as_value_ref(&self) -> ValueRef<'_> {
        self.0.as_ref()
    }

    pub fn into_value(self) -> Value {
        self.0
    }

    pub fn as_raw_future(&self) -> *mut metacall_future_t {
        self.as_ref().as_raw_future()
    }

    /// eagerly attaches this MetaCall future and returns a `Send + Unpin` [`MetaCallFuture`]
    /// decoding into `T`.
    pub fn into_typed<T>(self) -> Result<MetaCallFuture<T>, Error>
    where
        T: for<'a> FromValue<'a> + Send + 'static,
    {
        let counter = self.0.runtime_rc().map(|rt| rt.live_send_futures());
        attach_future_typed(self.as_raw_future(), counter)
    }

    /// eagerly attaches this MetaCall future and returns a `!Send + Unpin` [`LocalFuture`]
    /// decoding into any [`FromValueOwned`] type (including `Value`, `Object`, `Function`).
    pub fn into_local<R: FromValueOwned>(self) -> Result<LocalFuture<R>, Error> {
        attach_future_local(self.as_raw_future(), self.0.runtime_rc())
    }

    /// blocks the current thread until this future settles, requiring no async executor.
    pub fn block_on<R: FromValueOwned>(self) -> Result<R, Error> {
        let runtime = self.0.runtime_rc();
        let ctx = attach_future_block(self.as_raw_future())?;
        let raw = ctx.state().wait()?;
        let val = raw.into_value(runtime);
        decode_call_return(val)
    }

    /// blocks the current thread until this future settles or `timeout` elapses.
    pub fn block_on_timeout<R: FromValueOwned>(self, timeout: Duration) -> Result<R, Error> {
        let runtime = self.0.runtime_rc();
        let ctx = attach_future_block(self.as_raw_future())?;
        let raw = ctx.state().wait_timeout(timeout)?;
        let val = raw.into_value(runtime);
        decode_call_return(val)
    }

    /// attaches both resolve and reject callbacks, returning the chained [`Future`].
    pub fn await_with<R1, M1, R2, M2, F1, F2>(
        &self,
        on_resolve: F1,
        on_reject: F2,
    ) -> Result<Future, Error>
    where
        R1: IntoCallbackReturn<M1>,
        R2: IntoCallbackReturn<M2>,
        F1: FnOnce(ValueRef<'_>) -> R1 + Send + 'static,
        F2: FnOnce(ValueRef<'_>) -> R2 + Send + 'static,
    {
        let resolve: CallbackFn = Box::new(move |v| on_resolve(v).into_callback_raw());
        let reject: CallbackFn = Box::new(move |v| on_reject(v).into_callback_raw());
        attach_future_callbacks(
            self.as_raw_future(),
            Some(resolve),
            Some(reject),
            self.0.runtime_rc(),
        )
    }

    /// attaches a resolve callback, returning the chained [`Future`].
    pub fn then<R, M, F>(&self, on_resolve: F) -> Result<Future, Error>
    where
        R: IntoCallbackReturn<M>,
        F: FnOnce(ValueRef<'_>) -> R + Send + 'static,
    {
        let resolve: CallbackFn = Box::new(move |v| on_resolve(v).into_callback_raw());
        attach_future_callbacks(
            self.as_raw_future(),
            Some(resolve),
            None,
            self.0.runtime_rc(),
        )
    }

    /// attaches a reject callback, forwarding resolved values unchanged into the chained [`Future`].
    pub fn catch<R, M, F>(&self, on_reject: F) -> Result<Future, Error>
    where
        R: IntoCallbackReturn<M>,
        F: FnOnce(ValueRef<'_>) -> R + Send + 'static,
    {
        let reject: CallbackFn = Box::new(move |v| on_reject(v).into_callback_raw());
        attach_future_callbacks(
            self.as_raw_future(),
            None,
            Some(reject),
            self.0.runtime_rc(),
        )
    }
}

impl IntoFuture for Future {
    type Output = Result<Value, Error>;
    type IntoFuture = LocalFuture<Value>;

    fn into_future(self) -> Self::IntoFuture {
        let runtime = self.0.runtime_rc();
        match attach_future_local(self.as_raw_future(), runtime.clone()) {
            Ok(fut) => fut,
            Err(err) => LocalFuture {
                inner: LocalFutureInner::Immediate(Some(err)),
                runtime,
                _marker: PhantomData,
            },
        }
    }
}

impl Debug for Future {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("Future")
            .field("ptr", &self.as_raw_future())
            .finish()
    }
}

impl From<Future> for Value {
    fn from(fut: Future) -> Self {
        fut.into_value()
    }
}

// compile-time Send + Unpin assertions for `MetaCallFuture`.
const _: fn() = || {
    fn assert_send_unpin<T: Send + Unpin>() {}
    assert_send_unpin::<MetaCallFuture<i64>>();
    assert_send_unpin::<MetaCallFuture<String>>();
};
