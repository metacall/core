use super::{MetaCallStringConversionError, MetaCallValue};
use crate::metacall_value_t;
use crate::{
    bindings::{
        metacall_error_exception, metacall_error_from_value, metacall_error_t,
        metacall_throwable_value, metacall_value_create_exception, metacall_value_destroy,
        metacall_value_to_throwable,
    },
    cast, cstring,
};
use std::{
    ffi::{c_char, CStr},
    fmt::{self, Debug, Formatter},
    ptr,
};

/// Represents MetaCall exception. You can create an exception with [new](#method.new).
pub struct MetaCallException {
    leak: bool,
    value: *mut metacall_value_t,
}

unsafe impl Send for MetaCallException {}
unsafe impl Sync for MetaCallException {}

impl Clone for MetaCallException {
    fn clone(&self) -> Self {
        Self {
            leak: true,
            value: self.value,
        }
    }
}
impl Debug for MetaCallException {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "MetaCallException: {}", self)
    }
}

impl MetaCallException {
    /// Creates a new exception.
    pub fn new(
        message: impl ToString,
        label: impl ToString,
        stacktrace: impl ToString,
        code: i64,
    ) -> Result<Self, MetaCallStringConversionError> {
        let message = cstring!(message)?;
        let label = cstring!(label)?;
        let stacktrace = cstring!(stacktrace)?;
        let value = unsafe {
            metacall_value_create_exception(metacall_error_exception(
                message.as_ptr(),
                label.as_ptr(),
                code,
                stacktrace.as_ptr(),
            ))
        };

        Ok(Self { leak: false, value })
    }

    #[doc(hidden)]
    pub fn new_raw(value: *mut metacall_value_t) -> Self {
        Self { leak: false, value }
    }

    #[doc(hidden)]
    pub fn new_raw_leak(value: *mut metacall_value_t) -> Self {
        Self { leak: true, value }
    }

    /// The fields point to the strings of the exception value
    fn error(&self) -> metacall_error_t {
        let mut error = metacall_error_t {
            message: ptr::null(),
            label: ptr::null(),
            code: 0,
            stacktrace: ptr::null(),
        };

        unsafe { metacall_error_from_value(self.value, &mut error) };

        error
    }

    fn string_convertor(string: *const c_char) -> String {
        String::from(unsafe { CStr::from_ptr(string) }.to_str().unwrap())
    }

    /// Gets the exception message.
    pub fn get_message(&self) -> String {
        Self::string_convertor(self.error().message)
    }
    /// Gets the exception label.
    pub fn get_label(&self) -> String {
        Self::string_convertor(self.error().label)
    }
    /// Gets the exception stacktrace.
    pub fn get_stacktrace(&self) -> String {
        Self::string_convertor(self.error().stacktrace)
    }
    /// Gets the exception code.
    pub fn get_code(&self) -> i64 {
        self.error().code
    }

    #[doc(hidden)]
    pub fn into_raw(mut self) -> *mut metacall_value_t {
        self.leak = true;

        self.value
    }
}

#[derive(Debug, Clone)]
/// Different types of Throwable value.
pub enum MetaCallThrowableValue<T: MetaCallValue> {
    /// Exception.
    Exception(MetaCallException),
    /// Other types.
    Other(Box<dyn MetaCallValue>),
    /// Specified.
    Specified(T),
}

/// Represents MetaCall throwable. Keep in mind that it's not supported to pass a throwable as an argument.
pub struct MetaCallThrowable {
    leak: bool,
    value_ptr: *mut metacall_value_t,
    value: *mut metacall_value_t,
}
unsafe impl Send for MetaCallThrowable {}
unsafe impl Sync for MetaCallThrowable {}
impl Clone for MetaCallThrowable {
    fn clone(&self) -> Self {
        Self {
            leak: true,
            value: self.value,
            value_ptr: self.value_ptr,
        }
    }
}
impl Debug for MetaCallThrowable {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "MetaCallThrowable: {}", self)
    }
}

impl MetaCallThrowable {
    #[doc(hidden)]
    pub fn new_raw(value_ptr: *mut metacall_value_t) -> Self {
        let throwable_value =
            unsafe { metacall_throwable_value(metacall_value_to_throwable(value_ptr)) };
        Self {
            leak: false,
            value: throwable_value,
            value_ptr,
        }
    }

    #[doc(hidden)]
    pub fn new_raw_leak(value_ptr: *mut metacall_value_t) -> Self {
        let throwable_value =
            unsafe { metacall_throwable_value(metacall_value_to_throwable(value_ptr)) };
        Self {
            leak: true,
            value: throwable_value,
            value_ptr,
        }
    }

    /// Gets the throwable value without type casting([MetaCallValue](MetaCallValue)).
    pub fn get_value_untyped(&self) -> Box<dyn MetaCallValue> {
        match cast::raw_to_metacallobj::<MetaCallException>(self.value) {
            Ok(mut value) => {
                value.leak = true;

                cast::metacall_box(value)
            }
            Err(original) => original,
        }
    }
    /// Gets the throwable value.
    pub fn get_value<T: MetaCallValue>(&self) -> Result<T, Box<dyn MetaCallValue>> {
        match self.get_value_untyped().downcast::<T>() {
            Ok(value) => Ok(value),
            Err(original) => Err(original),
        }
    }

    #[doc(hidden)]
    pub fn into_raw(self) -> *mut metacall_value_t {
        // It's not implemented in any loader as the time of writing this block of code.
        // Feel free to implement as any loader adopted accepting Throwable as an argument.

        panic!("Passing MetaCallThrowable as an argument is not supported!");
    }
}

impl fmt::Display for MetaCallException {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(
            f,
            "[Exception(code: `{}`)]: {}",
            self.get_code(),
            self.get_message()
        )
    }
}

impl fmt::Display for MetaCallThrowable {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let throwable_value = self.get_value_untyped();
        write!(f, "[Throwable]: {:#?}", throwable_value)
    }
}

impl Drop for MetaCallException {
    fn drop(&mut self) {
        if !self.leak {
            unsafe { metacall_value_destroy(self.value) }
        }
    }
}
impl Drop for MetaCallThrowable {
    fn drop(&mut self) {
        unsafe {
            if !self.leak {
                metacall_value_destroy(self.value_ptr);
            }
        }
    }
}
