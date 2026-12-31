use crate::{
    bindings::{
        metacall_await_future, metacall_error_throw, metacall_value_t, metacall_value_to_future,
    },
    convert::IntoValue,
    error::Result,
    value::{Value, ValueRef},
};
use std::{
    any::Any,
    ffi::{c_void, CString},
    fmt::{self, Debug, Formatter},
    panic::{self, AssertUnwindSafe},
};

#[derive(Clone)]
/// A future of any language (i.e: a promise in NodeJS). Cloning it shares the future
/// (reference counting).
///
/// ```
/// use metacall::{metacall, MetaCallFuture};
///
/// let future: MetaCallFuture = metacall!("async_function", 1).unwrap();
///
/// future
///     .then(|result| println!("Resolved: {:?}", result))
///     .catch(|error| println!("Rejected: {:?}", error))
///     .await_fut()
///     .unwrap();
/// ```
pub struct MetaCallFuture {
    value: Value,
}

handle_impl!(MetaCallFuture, Future);

/// Callback of a future, it receives the value borrowed for the duration of the call and returns
/// the value passed to the next callback.
type Callback = Box<dyn for<'a> FnOnce(ValueRef<'a>) -> Result<Value> + Send>;

/// Callbacks of a future that is being awaited, see [MetaCallFuture::then].
pub struct MetaCallAwait {
    future: MetaCallFuture,
    resolve: Option<Callback>,
    reject: Option<Callback>,
}

fn callback<F, T>(callback: F) -> Callback
where
    F: for<'a> FnOnce(ValueRef<'a>) -> T + Send + 'static,
    T: IntoValue,
{
    Box::new(move |value| callback(value).into_value())
}

impl MetaCallFuture {
    /// Sets the callback called when the future is resolved, it receives the result.
    pub fn then<F, T>(self, resolve: F) -> MetaCallAwait
    where
        F: for<'a> FnOnce(ValueRef<'a>) -> T + Send + 'static,
        T: IntoValue,
    {
        MetaCallAwait::new(self).then(resolve)
    }

    /// Sets the callback called when the future is rejected, it receives the error.
    pub fn catch<F, T>(self, reject: F) -> MetaCallAwait
    where
        F: for<'a> FnOnce(ValueRef<'a>) -> T + Send + 'static,
        T: IntoValue,
    {
        MetaCallAwait::new(self).catch(reject)
    }
}

impl MetaCallAwait {
    fn new(future: MetaCallFuture) -> Self {
        Self {
            future,
            resolve: None,
            reject: None,
        }
    }

    /// Sets the callback called when the future is resolved, it receives the result.
    pub fn then<F, T>(mut self, resolve: F) -> Self
    where
        F: for<'a> FnOnce(ValueRef<'a>) -> T + Send + 'static,
        T: IntoValue,
    {
        self.resolve = Some(callback(resolve));
        self
    }

    /// Sets the callback called when the future is rejected, it receives the error.
    pub fn catch<F, T>(mut self, reject: F) -> Self
    where
        F: for<'a> FnOnce(ValueRef<'a>) -> T + Send + 'static,
        T: IntoValue,
    {
        self.reject = Some(callback(reject));
        self
    }

    /// Awaits the future, the callbacks may be called later and from another thread. It returns
    /// the value returned by MetaCall for the awaited future (i.e: the new promise in NodeJS).
    pub fn await_fut(self) -> Result<Value> {
        let callbacks = Box::into_raw(Box::new(Callbacks {
            resolve: self.resolve,
            reject: self.reject,
        }));

        // Both callbacks are always passed: exactly one of them is called, and it frees the
        // callbacks. If the future is never settled, the callbacks are leaked, not freed twice
        let result = unsafe {
            metacall_await_future(
                metacall_value_to_future(self.future.value.as_raw()),
                Some(resolver),
                Some(rejecter),
                callbacks.cast(),
            )
        };

        Ok(unsafe { Value::from_raw(result) }.unwrap_or_else(Value::null))
    }
}

impl Debug for MetaCallAwait {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("MetaCallAwait")
            .field("future", &self.future)
            .field("resolve", &self.resolve.is_some())
            .field("reject", &self.reject.is_some())
            .finish()
    }
}

struct Callbacks {
    resolve: Option<Callback>,
    reject: Option<Callback>,
}

unsafe extern "C" fn resolver(
    value: *mut metacall_value_t,
    data: *mut c_void,
) -> *mut metacall_value_t {
    let callbacks = Box::from_raw(data.cast::<Callbacks>());

    settle(callbacks.resolve, value)
}

unsafe extern "C" fn rejecter(
    value: *mut metacall_value_t,
    data: *mut c_void,
) -> *mut metacall_value_t {
    let callbacks = Box::from_raw(data.cast::<Callbacks>());

    settle(callbacks.reject, value)
}

/// Calls the callback with the value, which is owned by MetaCall. The returned value is owned
/// by MetaCall too. Without callback the value is passed through.
unsafe fn settle(
    callback: Option<Callback>,
    value: *mut metacall_value_t,
) -> *mut metacall_value_t {
    let value = ValueRef::from_raw(value);
    let Some(callback) = callback else {
        return value.to_value().into_raw();
    };

    // A panic cannot unwind into MetaCall, so it is returned as a throwable
    match panic::catch_unwind(AssertUnwindSafe(|| callback(value))) {
        Ok(Ok(result)) => result.into_raw(),
        Ok(Err(error)) => throw("Rust Port Error", &error.to_string()),
        Err(panic) => throw("Rust Panic", &panic_message(panic.as_ref())),
    }
}

fn panic_message(panic: &(dyn Any + Send)) -> String {
    if let Some(message) = panic.downcast_ref::<&str>() {
        (*message).to_owned()
    } else if let Some(message) = panic.downcast_ref::<String>() {
        message.clone()
    } else {
        String::from("unknown panic")
    }
}

fn throw(label: &str, message: &str) -> *mut metacall_value_t {
    let label = CString::new(label).unwrap_or_default();
    let message = CString::new(message.replace('\0', " ")).unwrap_or_default();

    unsafe {
        metacall_error_throw(
            label.as_ptr(),
            0,
            c"".as_ptr(),
            c"%s".as_ptr(),
            message.as_ptr(),
        )
    }
}
