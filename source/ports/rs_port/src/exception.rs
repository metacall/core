use crate::{
    bindings::{
        metacall_error_exception, metacall_error_from_value, metacall_error_t,
        metacall_throwable_value, metacall_value_to_throwable,
    },
    convert::{created, FromValue},
    error::{lossy_string, MetaCallError, Result},
    value::{Value, ValueRef, ValueType},
};
use std::{
    ffi::CString,
    fmt::{self, Display, Formatter},
    ptr,
};

#[derive(Clone)]
/// An exception of any language, returned as a value (i.e: `return Error("...")` in
/// NodeJS). Cloning it shares the exception (reference counting).
pub struct MetaCallException {
    value: Value,
}

handle_impl!(MetaCallException, Exception);

impl MetaCallException {
    /// Creates an exception.
    pub fn new(
        message: impl AsRef<str>,
        label: impl AsRef<str>,
        code: i64,
        stacktrace: impl AsRef<str>,
    ) -> Result<Self> {
        let message = CString::new(message.as_ref())?;
        let label = CString::new(label.as_ref())?;
        let stacktrace = CString::new(stacktrace.as_ref())?;

        Ok(Self {
            value: created(unsafe {
                metacall_error_exception(
                    message.as_ptr(),
                    label.as_ptr(),
                    code,
                    stacktrace.as_ptr(),
                )
            })?,
        })
    }

    fn error(&self) -> metacall_error_t {
        let mut error = metacall_error_t {
            message: ptr::null(),
            label: ptr::null(),
            code: 0,
            stacktrace: ptr::null(),
        };

        // The strings are borrowed from the exception, which outlives this call
        if unsafe { metacall_error_from_value(self.value.as_raw(), &mut error) } != 0 {
            error.message = ptr::null();
            error.label = ptr::null();
            error.stacktrace = ptr::null();
        }

        error
    }

    pub fn message(&self) -> String {
        lossy_string(self.error().message)
    }

    pub fn label(&self) -> String {
        lossy_string(self.error().label)
    }

    pub fn code(&self) -> i64 {
        self.error().code
    }

    pub fn stacktrace(&self) -> String {
        lossy_string(self.error().stacktrace)
    }
}

impl Display for MetaCallException {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}: {} (code: {})",
            self.label(),
            self.message(),
            self.code()
        )
    }
}

#[derive(Clone)]
/// A value thrown by a function (i.e: `throw new Error("...")` or `throw "..."` in NodeJS).
/// It is returned only if it is requested as the result of a call, otherwise a call that
/// throws returns [MetaCallError::Thrown]. Cloning it copies the throwable and the thrown value.
pub struct MetaCallThrowable {
    value: Value,
}

handle_impl!(MetaCallThrowable, Throwable, accepts_throwable);

impl MetaCallThrowable {
    /// Borrows the thrown value, which is owned by the throwable.
    pub fn value(&self) -> ValueRef<'_> {
        unsafe {
            ValueRef::from_raw(metacall_throwable_value(metacall_value_to_throwable(
                self.value.as_raw(),
            )))
        }
    }

    /// The thrown value if it is an exception.
    pub fn exception(&self) -> Option<MetaCallException> {
        let value = self.value();

        if value.ty() != ValueType::Exception {
            return None;
        }

        MetaCallException::from_value(value).ok()
    }

    /// The throwable as an error.
    pub fn to_error(&self) -> MetaCallError {
        MetaCallError::thrown(self.value.view())
    }
}

impl Display for MetaCallThrowable {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        self.to_error().fmt(f)
    }
}
