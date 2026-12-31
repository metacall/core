//! registering Rust closures and functions into MetaCall scopes (`metacall_registerv_closure`
//! and `metacall_register_loaderv`).

use crate::{
    error::{Error, RegisterError},
    ffi::{panic_payload_message, probe_loader_exists, throw_metacall_error},
    handle::Tag,
    runtime::RuntimeInner,
    types::{
        Class, ClassRef, Exception, ExceptionRef, Function, FunctionRef, Future, FutureRef,
        IntoCallbackReturn, Object, ObjectRef, Pointer, Template, TemplateRef, Throwable,
        ThrowableRef, Type, TypeRef,
    },
    value::{ArrayRef, Bytes, BytesRef, FromValue, IntoValue, MapRef, StrRef, Value, ValueRef},
};
use metacall_sys::{
    metacall_handle_t, metacall_loader, metacall_register_loaderv, metacall_registerv_closure,
    metacall_value_id, metacall_value_t,
};
use std::{
    borrow::Cow,
    collections::{BTreeMap, HashMap},
    ffi::{c_char, c_void, CStr, CString},
    fmt::Display,
    marker::PhantomData,
    mem::MaybeUninit,
    panic::{catch_unwind, AssertUnwindSafe},
    ptr::{self, NonNull},
    rc::Rc,
};

// ---------------------------------------------------------------------------
// Compile-time MetaCall type mapping for registered function signatures
// ---------------------------------------------------------------------------

/// maps a Rust type to its declared `metacall_value_id` in registered function signatures.
///
/// dynamic/polymorphic types (`Value`, `Option<T>`, `Result<T, Throwable>`, and `Serde<T>`) map
/// to `METACALL_INVALID` so `metacallfv_s` leaves arguments uncast (preventing `METACALL_NULL`
/// from being coerced into `0`). `()` declares `METACALL_NULL` for return types but
/// `METACALL_INVALID` in parameter position so C's `value_type_cast(..., TYPE_NULL)` does not
/// silently discard non-null arguments before `FromValue for ()`'s strict null check runs.
pub trait MetaCallType {
    /// declared `metacall_value_id` in return position (and default for parameters).
    const TYPE_ID: metacall_value_id;
    /// declared `metacall_value_id` in parameter position.
    const PARAM_TYPE_ID: metacall_value_id = Self::TYPE_ID;
}

impl MetaCallType for () {
    const TYPE_ID: metacall_value_id = metacall_value_id::METACALL_NULL;
    const PARAM_TYPE_ID: metacall_value_id = metacall_value_id::METACALL_INVALID;
}

macro_rules! impl_metacall_type {
    ($($ty:ty => $id:ident),* $(,)?) => {
        $(
            impl MetaCallType for $ty {
                const TYPE_ID: metacall_value_id = metacall_value_id::$id;
            }
        )*
    };
}

impl_metacall_type!(
    bool => METACALL_BOOL,
    char => METACALL_CHAR,
    i8 => METACALL_CHAR,
    i16 => METACALL_SHORT,
    u8 => METACALL_SHORT,
    i32 => METACALL_INT,
    u16 => METACALL_INT,
    i64 => METACALL_LONG,
    isize => METACALL_LONG,
    u32 => METACALL_LONG,
    u64 => METACALL_LONG,
    usize => METACALL_LONG,
    f32 => METACALL_FLOAT,
    f64 => METACALL_DOUBLE,
    String => METACALL_STRING,
    &String => METACALL_STRING,
    &str => METACALL_STRING,
    Cow<'_, str> => METACALL_STRING,
    &CStr => METACALL_STRING,
    CString => METACALL_STRING,
    StrRef<'_> => METACALL_STRING,
    Bytes => METACALL_BUFFER,
    &Bytes => METACALL_BUFFER,
    BytesRef<'_> => METACALL_BUFFER,
    ArrayRef<'_> => METACALL_ARRAY,
    MapRef<'_> => METACALL_MAP,
    Pointer => METACALL_PTR,
    Future => METACALL_FUTURE,
    FutureRef<'_> => METACALL_FUTURE,
    Function => METACALL_FUNCTION,
    FunctionRef<'_> => METACALL_FUNCTION,
    Class => METACALL_CLASS,
    ClassRef<'_> => METACALL_CLASS,
    Object => METACALL_OBJECT,
    ObjectRef<'_> => METACALL_OBJECT,
    Exception => METACALL_EXCEPTION,
    ExceptionRef<'_> => METACALL_EXCEPTION,
    Throwable => METACALL_THROWABLE,
    ThrowableRef<'_> => METACALL_THROWABLE,
    Type => METACALL_TYPE,
    TypeRef<'_> => METACALL_TYPE,
    Template => METACALL_TEMPLATE,
    TemplateRef<'_> => METACALL_TEMPLATE,
    Value => METACALL_INVALID,
    &Value => METACALL_INVALID,
    ValueRef<'_> => METACALL_INVALID,
);

impl<T> MetaCallType for Vec<T> {
    const TYPE_ID: metacall_value_id = metacall_value_id::METACALL_ARRAY;
}

impl<T> MetaCallType for &Vec<T> {
    const TYPE_ID: metacall_value_id = metacall_value_id::METACALL_ARRAY;
}

impl<T> MetaCallType for &[T] {
    const TYPE_ID: metacall_value_id = metacall_value_id::METACALL_ARRAY;
}

impl<T, const N: usize> MetaCallType for [T; N] {
    const TYPE_ID: metacall_value_id = metacall_value_id::METACALL_ARRAY;
}

impl<K, V, S> MetaCallType for HashMap<K, V, S> {
    const TYPE_ID: metacall_value_id = metacall_value_id::METACALL_MAP;
}

impl<K, V, S> MetaCallType for &HashMap<K, V, S> {
    const TYPE_ID: metacall_value_id = metacall_value_id::METACALL_MAP;
}

impl<K, V> MetaCallType for BTreeMap<K, V> {
    const TYPE_ID: metacall_value_id = metacall_value_id::METACALL_MAP;
}

impl<K, V> MetaCallType for &BTreeMap<K, V> {
    const TYPE_ID: metacall_value_id = metacall_value_id::METACALL_MAP;
}

impl<T> MetaCallType for Option<T> {
    const TYPE_ID: metacall_value_id = metacall_value_id::METACALL_INVALID;
}

impl<T> MetaCallType for Result<T, Throwable> {
    const TYPE_ID: metacall_value_id = metacall_value_id::METACALL_INVALID;
}

// ---------------------------------------------------------------------------
// Erased closure storage owned by `RuntimeInner` until after `metacall_destroy`
// ---------------------------------------------------------------------------

trait ErasedClosure: Send + Sync {
    fn invoke(&self, argc: usize, args: *mut *mut metacall_value_t) -> *mut metacall_value_t;
}

/// owns a registered closure and its non-copied scope key `CString` until `RuntimeInner` drops
/// after `metacall_destroy()`.
///
/// stores raw pointers produced by `CString::into_raw` and `Box::into_raw` (reclaimed in `Drop`)
/// rather than live `CString`/`Box` fields so moving `RegisteredClosure` into `Vec` (or
/// reallocating `Vec`) never retags the pointed-to heap allocations under Stacked Borrows while
/// C holds raw copies of those pointers.
///
/// in MetaCall C:
/// - `function_host_singleton` has `destroy = NULL`, so C never frees `void *data`.
/// - `loader_host_register` passes the caller's `name` pointer to `scope_define` -> `bucket_insert`,
///   which stores `p->key = key` without copying.
pub(crate) struct RegisteredClosure {
    name_ptr: Option<NonNull<c_char>>,
    data_ptr: NonNull<Box<dyn ErasedClosure>>,
}

impl RegisteredClosure {
    fn new(name: Option<CString>, closure: Box<dyn ErasedClosure>) -> (Self, *mut c_void) {
        let name_ptr = name.map(|c| {
            // SAFETY: `CString::into_raw` always returns a non-null pointer.
            unsafe { NonNull::new_unchecked(c.into_raw()) }
        });
        let raw_data = Box::into_raw(Box::new(closure));
        // SAFETY: `Box::into_raw` always returns a non-null pointer.
        let data_ptr = unsafe { NonNull::new_unchecked(raw_data) };
        let entry = Self { name_ptr, data_ptr };
        (entry, raw_data.cast::<c_void>())
    }

    fn name_ptr(&self) -> *const c_char {
        self.name_ptr
            .map_or(ptr::null(), |p| p.as_ptr().cast_const())
    }
}

impl Drop for RegisteredClosure {
    fn drop(&mut self) {
        // SAFETY: `RuntimeInner::drop` runs `metacall_destroy()` before dropping `registered`, so
        // C no longer references `data_ptr` or `name_ptr`.
        unsafe {
            drop(Box::from_raw(self.data_ptr.as_ptr()));
            if let Some(name) = self.name_ptr {
                drop(CString::from_raw(name.as_ptr()));
            }
        }
    }
}

/// single shared `extern "C"` trampoline for all registered Rust closures.
unsafe extern "C" fn rust_closure_trampoline(
    argc: usize,
    args: *mut *mut metacall_value_t,
    data: *mut c_void,
) -> *mut metacall_value_t {
    if data.is_null() {
        return throw_metacall_error(c"RustError", "registered closure context was null");
    }

    let outcome = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: `data` points to the heap-allocated `Box<dyn ErasedClosure>` owned by
        // `RuntimeInner` for the entire lifetime of the MetaCall runtime.
        let closure = unsafe { &*data.cast::<Box<dyn ErasedClosure>>() };
        closure.invoke(argc, args)
    }));

    match outcome {
        Ok(ptr) => ptr,
        Err(payload) => {
            let msg = panic_payload_message(payload);
            throw_metacall_error(c"RustPanic", &msg)
        }
    }
}

// ---------------------------------------------------------------------------
// Typed `RegisterFn` trait (0..=16 args, infallible and fallible `Result<R, E>`)
// ---------------------------------------------------------------------------

mod sealed {
    pub struct InfallibleFn;
    pub struct FallibleFn;
}

/// Rust function or closure that can be registered into MetaCall (`0..=16` typed arguments).
///
/// implemented for `Fn(T0, ...) -> R + Send + Sync + 'static` (infallible) and
/// `Fn(T0, ...) -> Result<R, E> + Send + Sync + 'static` (fallible, where `E: Display` turns into
/// a foreign `METACALL_THROWABLE` exception).
///
/// `Send + Sync + 'static` is required because foreign runtimes such as NodeJS invoke registered
/// host callbacks from their own threads and may call them concurrently.
///
/// # Parameter Constraints & C Casting
///
/// - typed parameters must be `'static` (`String`, `i64`, `Vec<T>`, `Value`, `Serde<T>`, ...);
///   borrowed parameters like `&str` or `ValueRef<'_>` cannot satisfy `for<'a> FromValue<'a> + 'static`,
///   so use [`MetaCall::register_raw`](crate::MetaCall::register_raw) when you want zero-copy
///   borrowed arguments.
/// - global host registrations declare concrete MetaCall parameter types via [`MetaCallType`]
///   so `metacall_inspect()` reports real signatures and `metacallfv_s` applies MetaCall's standard
///   C-side `value_type_cast` before invoking the closure (for example, C casts `3.7` to `3` for an
///   `i32` parameter before Rust's stricter `FromValue` check runs). dynamic types (`()` in param
///   position, `Option<T>`, `Result<T, Throwable>`, `Value`, `&Value`, `ValueRef<'_>`, `Serde<T>`,
///   `&Serde<T>`) declare `METACALL_INVALID` and bypass C casting.
/// - handle-scoped registrations via [`Handle::register`](crate::Handle::register) depend on the
///   target loader's type registry and may remain untyped.
pub trait RegisterFn<Args, Marker>: Send + Sync + 'static {
    const RETURN_TYPE: metacall_value_id;
    const PARAM_TYPES: &'static [metacall_value_id];

    /// invokes this closure with raw C arguments.
    ///
    /// # Safety
    /// if `argc > 0`, `args` must point to `argc` valid `metacall_value_t*` slots live for this call.
    #[doc(hidden)]
    unsafe fn invoke_typed(
        &self,
        argc: usize,
        args: *mut *mut metacall_value_t,
    ) -> *mut metacall_value_t;
}

struct TypedClosure<F, Args, Marker> {
    func: F,
    _marker: PhantomData<fn(Args, Marker)>,
}

impl<F, Args, Marker> ErasedClosure for TypedClosure<F, Args, Marker>
where
    F: RegisterFn<Args, Marker>,
    Args: 'static,
    Marker: 'static,
{
    fn invoke(&self, argc: usize, args: *mut *mut metacall_value_t) -> *mut metacall_value_t {
        // SAFETY: `rust_closure_trampoline` receives valid C `args[..argc]` from MetaCall.
        unsafe { self.func.invoke_typed(argc, args) }
    }
}

fn check_arity(expected: usize, actual: usize) -> Result<(), *mut metacall_value_t> {
    if actual == expected {
        Ok(())
    } else {
        Err(throw_metacall_error(
            c"RustArityError",
            &format!("expected {expected} argument(s), got {actual}"),
        ))
    }
}

unsafe fn extract_arg<T>(
    args: *mut *mut metacall_value_t,
    index: usize,
) -> Result<T, *mut metacall_value_t>
where
    T: for<'a> FromValue<'a>,
{
    if args.is_null() {
        return Err(throw_metacall_error(
            c"RustTypeError",
            &format!("argument array was null at index {index}"),
        ));
    }
    // SAFETY: caller verified `index < argc` and `args` points to `argc` elements.
    let raw = unsafe { *args.add(index) };
    // SAFETY: `raw` is valid for the duration of `invoke`.
    let Some(vref) = (unsafe { ValueRef::from_raw(raw) }) else {
        return Err(throw_metacall_error(
            c"RustTypeError",
            &format!("argument {index} was a null pointer"),
        ));
    };
    T::from_value(vref).map_err(|err| {
        throw_metacall_error(
            c"RustTypeError",
            &format!("argument {index} conversion failed: {err}"),
        )
    })
}

fn finish_infallible<R: IntoValue>(res: R) -> *mut metacall_value_t {
    match res.into_raw_value() {
        Ok(ptr) => ptr,
        Err(err) => throw_metacall_error(c"RustConversionError", &err.to_string()),
    }
}

fn finish_fallible<R: IntoValue, E: Display>(res: Result<R, E>) -> *mut metacall_value_t {
    match res {
        Ok(val) => finish_infallible(val),
        Err(err) => throw_metacall_error(c"RustError", &err.to_string()),
    }
}

// 0-argument impls
impl<F, R> RegisterFn<(), sealed::InfallibleFn> for F
where
    F: Fn() -> R + Send + Sync + 'static,
    R: IntoValue + MetaCallType,
{
    const RETURN_TYPE: metacall_value_id = R::TYPE_ID;
    const PARAM_TYPES: &'static [metacall_value_id] = &[];

    unsafe fn invoke_typed(
        &self,
        argc: usize,
        _args: *mut *mut metacall_value_t,
    ) -> *mut metacall_value_t {
        if let Err(err) = check_arity(0, argc) {
            return err;
        }
        finish_infallible((self)())
    }
}

impl<F, R, E> RegisterFn<(), sealed::FallibleFn> for F
where
    F: Fn() -> Result<R, E> + Send + Sync + 'static,
    R: IntoValue + MetaCallType,
    E: Display,
{
    const RETURN_TYPE: metacall_value_id = R::TYPE_ID;
    const PARAM_TYPES: &'static [metacall_value_id] = &[];

    unsafe fn invoke_typed(
        &self,
        argc: usize,
        _args: *mut *mut metacall_value_t,
    ) -> *mut metacall_value_t {
        if let Err(err) = check_arity(0, argc) {
            return err;
        }
        finish_fallible((self)())
    }
}

macro_rules! impl_register_fn {
    ($count:expr => $(($idx:expr, $var:ident, $ty:ident)),+ $(,)?) => {
        impl<F, R, $($ty),+> RegisterFn<($($ty,)+), sealed::InfallibleFn> for F
        where
            F: Fn($($ty),+) -> R + Send + Sync + 'static,
            R: IntoValue + MetaCallType,
            $($ty: for<'a> FromValue<'a> + MetaCallType + 'static),+
        {
            const RETURN_TYPE: metacall_value_id = R::TYPE_ID;
            const PARAM_TYPES: &'static [metacall_value_id] = &[$($ty::PARAM_TYPE_ID),+];

            unsafe fn invoke_typed(
                &self,
                argc: usize,
                args: *mut *mut metacall_value_t,
            ) -> *mut metacall_value_t {
                if let Err(err) = check_arity($count, argc) {
                    return err;
                }
                $(
                    let $var = match unsafe { extract_arg::<$ty>(args, $idx) } {
                        Ok(v) => v,
                        Err(err) => return err,
                    };
                )+
                finish_infallible((self)($($var),+))
            }
        }

        impl<F, R, E, $($ty),+> RegisterFn<($($ty,)+), sealed::FallibleFn> for F
        where
            F: Fn($($ty),+) -> Result<R, E> + Send + Sync + 'static,
            R: IntoValue + MetaCallType,
            E: Display,
            $($ty: for<'a> FromValue<'a> + MetaCallType + 'static),+
        {
            const RETURN_TYPE: metacall_value_id = R::TYPE_ID;
            const PARAM_TYPES: &'static [metacall_value_id] = &[$($ty::PARAM_TYPE_ID),+];

            unsafe fn invoke_typed(
                &self,
                argc: usize,
                args: *mut *mut metacall_value_t,
            ) -> *mut metacall_value_t {
                if let Err(err) = check_arity($count, argc) {
                    return err;
                }
                $(
                    let $var = match unsafe { extract_arg::<$ty>(args, $idx) } {
                        Ok(v) => v,
                        Err(err) => return err,
                    };
                )+
                finish_fallible((self)($($var),+))
            }
        }
    };
}

impl_register_fn!(1 => (0, a0, T0));
impl_register_fn!(2 => (0, a0, T0), (1, a1, T1));
impl_register_fn!(3 => (0, a0, T0), (1, a1, T1), (2, a2, T2));
impl_register_fn!(4 => (0, a0, T0), (1, a1, T1), (2, a2, T2), (3, a3, T3));
impl_register_fn!(5 => (0, a0, T0), (1, a1, T1), (2, a2, T2), (3, a3, T3), (4, a4, T4));
impl_register_fn!(6 => (0, a0, T0), (1, a1, T1), (2, a2, T2), (3, a3, T3), (4, a4, T4), (5, a5, T5));
impl_register_fn!(7 => (0, a0, T0), (1, a1, T1), (2, a2, T2), (3, a3, T3), (4, a4, T4), (5, a5, T5), (6, a6, T6));
impl_register_fn!(8 => (0, a0, T0), (1, a1, T1), (2, a2, T2), (3, a3, T3), (4, a4, T4), (5, a5, T5), (6, a6, T6), (7, a7, T7));
impl_register_fn!(9 => (0, a0, T0), (1, a1, T1), (2, a2, T2), (3, a3, T3), (4, a4, T4), (5, a5, T5), (6, a6, T6), (7, a7, T7), (8, a8, T8));
impl_register_fn!(10 => (0, a0, T0), (1, a1, T1), (2, a2, T2), (3, a3, T3), (4, a4, T4), (5, a5, T5), (6, a6, T6), (7, a7, T7), (8, a8, T8), (9, a9, T9));
impl_register_fn!(11 => (0, a0, T0), (1, a1, T1), (2, a2, T2), (3, a3, T3), (4, a4, T4), (5, a5, T5), (6, a6, T6), (7, a7, T7), (8, a8, T8), (9, a9, T9), (10, a10, T10));
impl_register_fn!(12 => (0, a0, T0), (1, a1, T1), (2, a2, T2), (3, a3, T3), (4, a4, T4), (5, a5, T5), (6, a6, T6), (7, a7, T7), (8, a8, T8), (9, a9, T9), (10, a10, T10), (11, a11, T11));
impl_register_fn!(13 => (0, a0, T0), (1, a1, T1), (2, a2, T2), (3, a3, T3), (4, a4, T4), (5, a5, T5), (6, a6, T6), (7, a7, T7), (8, a8, T8), (9, a9, T9), (10, a10, T10), (11, a11, T11), (12, a12, T12));
impl_register_fn!(14 => (0, a0, T0), (1, a1, T1), (2, a2, T2), (3, a3, T3), (4, a4, T4), (5, a5, T5), (6, a6, T6), (7, a7, T7), (8, a8, T8), (9, a9, T9), (10, a10, T10), (11, a11, T11), (12, a12, T12), (13, a13, T13));
impl_register_fn!(15 => (0, a0, T0), (1, a1, T1), (2, a2, T2), (3, a3, T3), (4, a4, T4), (5, a5, T5), (6, a6, T6), (7, a7, T7), (8, a8, T8), (9, a9, T9), (10, a10, T10), (11, a11, T11), (12, a12, T12), (13, a13, T13), (14, a14, T14));
impl_register_fn!(16 => (0, a0, T0), (1, a1, T1), (2, a2, T2), (3, a3, T3), (4, a4, T4), (5, a5, T5), (6, a6, T6), (7, a7, T7), (8, a8, T8), (9, a9, T9), (10, a10, T10), (11, a11, T11), (12, a12, T12), (13, a13, T13), (14, a14, T14), (15, a15, T15));

// ---------------------------------------------------------------------------
// Dynamic / variadic raw closure wrapper (`&[ValueRef<'_>]`)
// ---------------------------------------------------------------------------

const RAW_STACK_ARGS: usize = 16;

struct RawClosure<F, R, M> {
    func: F,
    _marker: PhantomData<fn() -> (R, M)>,
}

impl<F, R, M> ErasedClosure for RawClosure<F, R, M>
where
    F: Fn(&[ValueRef<'_>]) -> R + Send + Sync + 'static,
    R: IntoCallbackReturn<M>,
    M: 'static,
{
    fn invoke(&self, argc: usize, args: *mut *mut metacall_value_t) -> *mut metacall_value_t {
        if argc == 0 {
            return (self.func)(&[]).into_callback_raw();
        }
        if args.is_null() {
            return throw_metacall_error(c"RustTypeError", "argument array was null");
        }

        if argc <= RAW_STACK_ARGS {
            let mut stack = [MaybeUninit::<ValueRef<'_>>::uninit(); RAW_STACK_ARGS];
            for (i, slot) in stack.iter_mut().take(argc).enumerate() {
                // SAFETY: `i < argc` and `args` is non-null.
                let raw = unsafe { *args.add(i) };
                let Some(vref) = (unsafe { ValueRef::from_raw(raw) }) else {
                    return throw_metacall_error(
                        c"RustTypeError",
                        &format!("argument {i} was a null pointer"),
                    );
                };
                slot.write(vref);
            }
            // SAFETY: `stack[..argc]` was initialized above and `ValueRef` is `Copy`.
            let slice =
                unsafe { std::slice::from_raw_parts(stack.as_ptr().cast::<ValueRef<'_>>(), argc) };
            (self.func)(slice).into_callback_raw()
        } else {
            let mut heap = Vec::with_capacity(argc);
            for i in 0..argc {
                let raw = unsafe { *args.add(i) };
                let Some(vref) = (unsafe { ValueRef::from_raw(raw) }) else {
                    return throw_metacall_error(
                        c"RustTypeError",
                        &format!("argument {i} was a null pointer"),
                    );
                };
                heap.push(vref);
            }
            (self.func)(&heap).into_callback_raw()
        }
    }
}

// ---------------------------------------------------------------------------
// Internal registration helpers called by `MetaCall`, `Handle`, and ambient fns
// ---------------------------------------------------------------------------

fn register_global_erased(
    runtime: &Rc<RuntimeInner>,
    name: &str,
    return_type: metacall_value_id,
    param_types: &[metacall_value_id],
    erased: Box<dyn ErasedClosure>,
) -> Result<(), Error> {
    let c_name = CString::new(name).map_err(|_| RegisterError::InvalidName)?;
    let (entry, data_ptr) = RegisteredClosure::new(Some(c_name), erased);

    let mut types_buf = param_types.to_vec();
    let types_ptr = if types_buf.is_empty() {
        ptr::null_mut()
    } else {
        types_buf.as_mut_ptr()
    };

    // SAFETY: `entry` owns both `name` and `data_ptr`, kept alive on `RuntimeInner` on success.
    // passing `func = NULL` lets `scope_define` take sole ownership of the created function value.
    let status = unsafe {
        metacall_registerv_closure(
            entry.name_ptr(),
            Some(rust_closure_trampoline),
            ptr::null_mut(),
            return_type,
            types_buf.len(),
            types_ptr,
            data_ptr,
        )
    };

    if status == 0 {
        runtime.push_registered(entry);
        Ok(())
    } else {
        // C failed (for example duplicate symbol); drop `entry` immediately without storing it.
        drop(entry);
        Err(RegisterError::AlreadyExistsOrFailed {
            name: Some(name.to_owned()),
        }
        .into())
    }
}

fn register_anonymous_erased(
    runtime: &Rc<RuntimeInner>,
    return_type: metacall_value_id,
    param_types: &[metacall_value_id],
    erased: Box<dyn ErasedClosure>,
) -> Result<Function, Error> {
    let (entry, data_ptr) = RegisteredClosure::new(None, erased);

    let mut types_buf = param_types.to_vec();
    let types_ptr = if types_buf.is_empty() {
        ptr::null_mut()
    } else {
        types_buf.as_mut_ptr()
    };
    let mut raw_func: *mut metacall_value_t = ptr::null_mut();

    // SAFETY: `name == NULL` + non-null `func` transfers ownership of the new anonymous
    // `METACALL_FUNCTION` value to `raw_func`.
    let status = unsafe {
        metacall_registerv_closure(
            ptr::null(),
            Some(rust_closure_trampoline),
            &mut raw_func,
            return_type,
            types_buf.len(),
            types_ptr,
            data_ptr,
        )
    };

    if status != 0 {
        drop(entry);
        return Err(RegisterError::AlreadyExistsOrFailed { name: None }.into());
    }

    let Some(val) = Value::from_raw_with_runtime(raw_func, Some(Rc::clone(runtime))) else {
        drop(entry);
        return Err(RegisterError::NullFunction.into());
    };

    runtime.push_registered(entry);
    Ok(Function::from_checked_value(val))
}

fn register_handle_erased(
    runtime: &Rc<RuntimeInner>,
    tag: &Tag,
    handle: *mut metacall_handle_t,
    name: &str,
    return_type: metacall_value_id,
    param_types: &[metacall_value_id],
    erased: Box<dyn ErasedClosure>,
) -> Result<(), Error> {
    let c_tag = tag.as_cstr().map_err(|_| RegisterError::InvalidName)?;
    if !probe_loader_exists(&c_tag) {
        return Err(RegisterError::LoaderNotFound {
            tag: tag.to_string(),
        }
        .into());
    }
    // SAFETY: `c_tag` is NUL-terminated and verified to exist by `probe_loader_exists`.
    let loader = unsafe { metacall_loader(c_tag.as_ptr()) };
    if loader.is_null() {
        return Err(RegisterError::LoaderNotFound {
            tag: tag.to_string(),
        }
        .into());
    }

    let c_name = CString::new(name).map_err(|_| RegisterError::InvalidName)?;
    let (entry, data_ptr) = RegisteredClosure::new(Some(c_name), erased);

    let mut types_buf = param_types.to_vec();
    let types_ptr = if types_buf.is_empty() {
        ptr::null_mut()
    } else {
        types_buf.as_mut_ptr()
    };

    // SAFETY: `loader` and `handle` are guaranteed non-null (avoiding `loader_impl_handle_context`
    // NULL dereference in C core); `entry` outlives `handle` until after `metacall_destroy()`.
    let status = unsafe {
        metacall_register_loaderv(
            loader,
            handle,
            entry.name_ptr(),
            Some(rust_closure_trampoline),
            return_type,
            types_buf.len(),
            types_ptr,
            data_ptr,
        )
    };

    if status == 0 {
        runtime.push_registered(entry);
        Ok(())
    } else {
        drop(entry);
        Err(RegisterError::AlreadyExistsOrFailed {
            name: Some(name.to_owned()),
        }
        .into())
    }
}

pub(crate) fn register_global<F, Args, Marker>(
    runtime: &Rc<RuntimeInner>,
    name: &str,
    func: F,
) -> Result<(), Error>
where
    F: RegisterFn<Args, Marker>,
    Args: 'static,
    Marker: 'static,
{
    let erased = Box::new(TypedClosure::<F, Args, Marker> {
        func,
        _marker: PhantomData,
    });
    register_global_erased(runtime, name, F::RETURN_TYPE, F::PARAM_TYPES, erased)
}

pub(crate) fn register_global_raw<F, R, M>(
    runtime: &Rc<RuntimeInner>,
    name: &str,
    func: F,
) -> Result<(), Error>
where
    F: Fn(&[ValueRef<'_>]) -> R + Send + Sync + 'static,
    R: IntoCallbackReturn<M> + 'static,
    M: 'static,
{
    let erased = Box::new(RawClosure::<F, R, M> {
        func,
        _marker: PhantomData,
    });
    register_global_erased(
        runtime,
        name,
        metacall_value_id::METACALL_INVALID,
        &[],
        erased,
    )
}

pub(crate) fn create_closure<F, Args, Marker>(
    runtime: &Rc<RuntimeInner>,
    func: F,
) -> Result<Function, Error>
where
    F: RegisterFn<Args, Marker>,
    Args: 'static,
    Marker: 'static,
{
    let erased = Box::new(TypedClosure::<F, Args, Marker> {
        func,
        _marker: PhantomData,
    });
    register_anonymous_erased(runtime, F::RETURN_TYPE, F::PARAM_TYPES, erased)
}

pub(crate) fn create_closure_raw<F, R, M>(
    runtime: &Rc<RuntimeInner>,
    func: F,
) -> Result<Function, Error>
where
    F: Fn(&[ValueRef<'_>]) -> R + Send + Sync + 'static,
    R: IntoCallbackReturn<M> + 'static,
    M: 'static,
{
    let erased = Box::new(RawClosure::<F, R, M> {
        func,
        _marker: PhantomData,
    });
    register_anonymous_erased(runtime, metacall_value_id::METACALL_INVALID, &[], erased)
}

pub(crate) fn register_in_handle<F, Args, Marker>(
    runtime: &Rc<RuntimeInner>,
    tag: &Tag,
    handle: *mut metacall_handle_t,
    name: &str,
    func: F,
) -> Result<(), Error>
where
    F: RegisterFn<Args, Marker>,
    Args: 'static,
    Marker: 'static,
{
    let erased = Box::new(TypedClosure::<F, Args, Marker> {
        func,
        _marker: PhantomData,
    });
    register_handle_erased(
        runtime,
        tag,
        handle,
        name,
        F::RETURN_TYPE,
        F::PARAM_TYPES,
        erased,
    )
}

pub(crate) fn register_in_handle_raw<F, R, M>(
    runtime: &Rc<RuntimeInner>,
    tag: &Tag,
    handle: *mut metacall_handle_t,
    name: &str,
    func: F,
) -> Result<(), Error>
where
    F: Fn(&[ValueRef<'_>]) -> R + Send + Sync + 'static,
    R: IntoCallbackReturn<M> + 'static,
    M: 'static,
{
    let erased = Box::new(RawClosure::<F, R, M> {
        func,
        _marker: PhantomData,
    });
    register_handle_erased(
        runtime,
        tag,
        handle,
        name,
        metacall_value_id::METACALL_INVALID,
        &[],
        erased,
    )
}
