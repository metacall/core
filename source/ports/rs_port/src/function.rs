use crate::{
    bindings::{
        metacall_function, metacall_value_create_function, metacall_value_to_function, metacallfv_s,
    },
    call::{call_raw, call_result, Args},
    convert::{created, FromValue},
    error::{MetaCallError, Result},
    value::Value,
};
use std::ffi::CString;

#[derive(Clone)]
/// A function of any language. Cloning it shares the function (reference counting).
pub struct MetaCallFunction {
    value: Value,
}

handle_impl!(MetaCallFunction, Function);

impl MetaCallFunction {
    /// Gets a loaded function by its name.
    pub fn from_name(name: impl AsRef<str>) -> Result<Self> {
        let name = name.as_ref();
        let c_name = CString::new(name)?;
        let function = unsafe { metacall_function(c_name.as_ptr()) };

        if function.is_null() {
            return Err(MetaCallError::FunctionNotFound(name.to_owned()));
        }

        // The value holds its own reference to the function
        Ok(Self {
            value: created(unsafe { metacall_value_create_function(function) })?,
        })
    }

    /// Calls the function. The generic parameter is the type of the result. For example:
    /// ```
    /// use metacall::{hlist, MetaCallFunction};
    ///
    /// let concat = MetaCallFunction::from_name("concat").unwrap();
    /// let result = concat.call::<String>(hlist!["a", "b"]).unwrap();
    /// ```
    pub fn call<R: FromValue>(&self, args: impl Args) -> Result<R> {
        let function = unsafe { metacall_value_to_function(self.value.as_raw()) };

        call_result(call_raw(args, |args, size| unsafe {
            metacallfv_s(function, args, size)
        })?)
    }
}
