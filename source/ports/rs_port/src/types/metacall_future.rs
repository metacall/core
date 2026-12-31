use self::cast::metacallobj_untyped_to_raw;
use crate::metacall_value_t;

use super::{MetaCallNull, MetaCallValue};
use crate::{
    bindings::{
        metacall_await_future, metacall_value_copy, metacall_value_create_null,
        metacall_value_destroy, metacall_value_to_future,
    },
    cast,
};
use std::{
    any::Any,
    ffi::c_void,
    fmt::{self, Debug, Formatter},
    ptr::null_mut,
};

/// Function pointer type used for resolving/rejecting MetaCall futures. The first argument is the result
/// and the second argument is the data that you may want to access when the function gets called.
/// Checkout [MetaCallFuture resolve](MetaCallFuture#method.then) or
/// [MetaCallFuture reject](MetaCallFuture#method.catch) for usage.
pub type MetaCallFutureHandler =
    fn(Box<dyn MetaCallValue>, Option<Box<dyn Any>>) -> Box<dyn MetaCallValue>;

/// Represents MetaCallFuture. Keep in mind that it's not supported to pass a future as an argument.
///
/// ## **Usage example:**
///
/// **Javascript Code:**
/// ```javascript
/// function doubleValueAfterTime(value, delay) {
///     return new Promise((resolve, reject) => {
///         setTimeout(() => {
///             if (typeof value === 'number') {
///                 resolve(value * 2); // Resolves if the value is a number
///             } else {
///                 reject('Error: The provided value is not a number.'); // Rejects if the value is not a number
///             }
///         }, delay);
///     });
/// }
/// ```
///
/// **Calling Example:**
/// ```rust
/// use metacall::{MetaCallValue, MetaCallFuture, metacall};
/// fn runner(x: i32) {
///
///     fn resolve(result: impl MetaCallValue, data: impl MetaCallValue) {
///         println!("Resolve:: result: {:#?}, data: {:#?}", result, data); //
///     }
///
///     fn reject(error: impl MetaCallValue, data: impl MetaCallValue) {
///         println!("Reject:: error: {:#?}, data: {:#?}", error, data);
///     }
///
///     let future = metacall::<MetaCallFuture>("doubleValueAfterTime", [1, 2000]).unwrap();
///     future.then(resolve).catch(reject).await_fut();
/// }
/// ```
pub struct MetaCallFuture {
    data: Option<Box<dyn Any>>,
    leak: bool,
    reject: Option<MetaCallFutureHandler>,
    resolve: Option<MetaCallFutureHandler>,
    value: *mut metacall_value_t,
}
unsafe impl Send for MetaCallFuture {}
unsafe impl Sync for MetaCallFuture {}
impl Clone for MetaCallFuture {
    fn clone(&self) -> Self {
        // user data is a non-Clone Box<dyn Any>, drop it on clone instead of aliasing a raw pointer.
        // increment the C future refcount via metacall_value_copy so each clone owns its handle.
        let (value, leak) = if self.value.is_null() {
            (null_mut(), true)
        } else {
            let copied = unsafe { metacall_value_copy(self.value) };
            if copied.is_null() {
                (self.value, true)
            } else {
                (copied, false)
            }
        };

        Self {
            data: None,
            leak,
            reject: self.reject,
            resolve: self.resolve,
            value,
        }
    }
}
impl Debug for MetaCallFuture {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let data = self.data.as_deref().and_then(|boxed| {
            if boxed.is::<MetaCallNull>() {
                None
            } else {
                Some(format!("{boxed:#?}"))
            }
        });

        let resolve = if self.resolve.is_none() {
            "None"
        } else {
            "Some"
        };
        let reject = if self.reject.is_none() {
            "None"
        } else {
            "Some"
        };

        f.debug_struct("MetaCallFuture")
            .field("data", &data)
            .field("resolve", &resolve)
            .field("reject", &reject)
            .finish()
    }
}

type MetaCallFutureFFIData = (
    Option<MetaCallFutureHandler>,
    Option<MetaCallFutureHandler>,
    Option<Box<dyn Any>>,
);

unsafe extern "C" fn resolver(
    resolve_data: *mut metacall_value_t,
    upper_data: *mut c_void,
) -> *mut metacall_value_t {
    let (resolve, _, user_data) = *Box::from_raw(upper_data as *mut MetaCallFutureFFIData);

    let result = (resolve.unwrap())(
        cast::raw_to_metacallobj_untyped_leak(resolve_data),
        user_data,
    );

    if let Some(ret) = metacallobj_untyped_to_raw(result) {
        return ret;
    }

    unsafe { metacall_value_create_null() }
}
unsafe extern "C" fn rejecter(
    reject_data: *mut metacall_value_t,
    upper_data: *mut c_void,
) -> *mut metacall_value_t {
    let (_, reject, user_data) = *Box::from_raw(upper_data as *mut MetaCallFutureFFIData);

    let result = (reject.unwrap())(
        cast::raw_to_metacallobj_untyped_leak(reject_data),
        user_data,
    );

    if let Some(ret) = metacallobj_untyped_to_raw(result) {
        return ret;
    }

    unsafe { metacall_value_create_null() }
}

impl MetaCallFuture {
    #[doc(hidden)]
    pub fn new_raw(value: *mut metacall_value_t) -> Self {
        Self {
            data: None,
            leak: false,
            reject: None,
            resolve: None,
            value,
        }
    }

    #[doc(hidden)]
    pub fn new_raw_leak(value: *mut metacall_value_t) -> Self {
        Self {
            data: None,
            leak: true,
            reject: None,
            resolve: None,
            value,
        }
    }

    /// Adds a resolve callback.
    ///
    /// ## **Usage example:**
    ///
    ///
    /// ```javascript
    /// // Javascript script
    ///
    /// function func_always_rejects(value, delay) {
    ///     return new Promise((resolve) => {
    ///         resolve('Resolve message.');
    ///     });
    /// }
    /// ```
    /// **Calling Example:**
    ///
    /// ```rust
    /// use metacall::{MetaCallValue, MetaCallFuture, metacall_no_args};
    /// fn calling() {
    ///     fn reject(result: impl MetaCallValue, _: impl MetaCallValue) {
    ///         println!("Resolve:: {:#?}", result); // Resolve:: "Resolve message"
    ///     }
    ///
    ///     let future = metacall_no_args::<MetaCallFuture>("func_always_resolve").unwrap();
    ///     future.then(resolve).catch(reject).await_fut();
    /// }
    /// ```
    pub fn then(mut self, resolve: MetaCallFutureHandler) -> Self {
        self.resolve = Some(resolve);

        self
    }

    /// Adds a reject callback.
    ///
    /// ## **Usage example:**
    ///
    /// ```javascript
    /// // Javascript script
    /// function func_always_rejects(value, delay) {
    ///     return new Promise((_, reject) => {
    ///         reject('Error: Reject message.');
    ///     });
    /// }
    /// ```
    /// **Calling Example:**
    /// ```rust
    /// use metacall::{MetaCallValue, MetaCallFuture, metacall_no_args};
    /// fn calling() {
    ///     fn reject(error: impl MetaCallValue, _: impl MetaCallValue) {
    ///         println!("Reject:: error: {:#?}", error); // Reject:: error: "Error: Reject message"
    ///     }
    ///
    ///     let future = metacall_no_args::<MetaCallFuture>("func_always_rejects").unwrap();
    ///     future.then(resolve).catch(reject).await_fut();
    /// }
    /// ```
    pub fn catch(mut self, reject: MetaCallFutureHandler) -> Self {
        self.reject = Some(reject);

        self
    }

    /// Adds data to use it inside the `resolver` and `reject`.
    ///
    /// Example:
    /// ```rust
    /// use metacall::{MetaCallValue, MetaCallFuture, metacall};
    ///
    /// fn run() {
    ///   let x = 10;
    ///   fn resolve(result: impl MetaCallValue, data: impl MetaCallValue) {
    ///       println!("X = {data}");
    ///   }
    ///    
    ///   fn reject(result: impl MetaCallValue, data: impl MetaCallValue) {
    ///       println!("X = {data}");
    ///   }
    ///     
    ///   let future = metacall::<MetaCallFuture>("async_function", [1]).unwrap();
    ///   future.then(resolve).catch(reject),data(x).await_fut();
    /// }
    /// ```
    pub fn data<T: 'static>(mut self, data: T) -> Self {
        self.data = Some(Box::new(data));

        self
    }

    /// Awaits the future.
    pub fn await_fut(mut self) {
        if self.value.is_null() {
            return;
        }

        let resolve_is_some = self.resolve.is_some();
        let reject_is_some = self.reject.is_some();
        let user_data = self.data.take();

        // skip allocating callback state when neither handler is registered
        let ffi_data = if resolve_is_some || reject_is_some {
            Box::into_raw(Box::new((self.resolve, self.reject, user_data))) as *mut c_void
        } else {
            null_mut()
        };

        unsafe {
            metacall_value_destroy(metacall_await_future(
                metacall_value_to_future(self.value),
                if resolve_is_some {
                    Some(resolver)
                } else {
                    None
                },
                if reject_is_some { Some(rejecter) } else { None },
                ffi_data,
            ))
        };
    }

    #[doc(hidden)]
    pub fn into_raw(self) -> *mut metacall_value_t {
        // TODO:
        // It's not implemented in any loader as the time of writing this block of code.
        // Feel free to implement as any loader adopted accepting Future as an argument.

        panic!("Passing MetaCallFuture as an argument is not supported!");
    }
}

impl Drop for MetaCallFuture {
    fn drop(&mut self) {
        if !self.leak && !self.value.is_null() {
            unsafe { metacall_value_destroy(self.value) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::MetaCallFuture;
    use std::ptr::null_mut;

    // raw futures start with null data, Debug must not treat it as an owned Box.
    #[test]
    fn debug_null_raw_future_does_not_take_ownership() {
        let future = MetaCallFuture::new_raw(null_mut());
        let output = format!("{future:?}");

        assert!(output.contains("MetaCallFuture"));
    }

    // attaching user data must survive repeated Debug formatting and drop cleanly without await_fut.
    #[test]
    fn debug_and_clone_future_with_data_is_sound() {
        let future = MetaCallFuture::new_raw(null_mut()).data(String::from("ctx"));
        let cloned = future.clone();

        let first = format!("{future:?}");
        let second = format!("{future:?}");
        let cloned_dbg = format!("{cloned:?}");

        assert!(first.contains("Some("));
        assert_eq!(first, second);
        assert!(cloned_dbg.contains("data: None"));
    }

    // awaiting a null raw future must not dereference null.
    #[test]
    fn await_null_raw_future_is_noop() {
        let future = MetaCallFuture::new_raw(null_mut()).data(String::from("ctx"));
        future.await_fut();
    }
}
