//! MetaCall exception and throwable reflection wrappers.

use crate::{
    error::{ConversionError, ThrownError},
    ffi::cstr_opt,
    runtime::active_runtime_rc,
    value::{StrRef, Value, ValueRef, ValueView},
};
use metacall_sys::{
    metacall_error_exception, metacall_error_from_value, metacall_error_t,
    metacall_throwable_value, metacall_value_to_throwable,
};
use std::{
    ffi::CString,
    fmt::{self, Debug, Display, Formatter},
    ptr,
};

// ---------------------------------------------------------------------------
// ExceptionRef & Exception
// ---------------------------------------------------------------------------

/// zero-copy borrowed reference to a `METACALL_EXCEPTION` value.
#[derive(Clone, Copy)]
pub struct ExceptionRef<'a> {
    value: ValueRef<'a>,
}

impl<'a> ExceptionRef<'a> {
    pub(crate) fn from_checked_value(value: ValueRef<'a>) -> Self {
        Self { value }
    }

    pub fn as_value_ref(self) -> ValueRef<'a> {
        self.value
    }

    fn raw_fields(self) -> Option<metacall_error_t> {
        let mut err = metacall_error_t {
            message: ptr::null(),
            label: ptr::null(),
            code: 0,
            stacktrace: ptr::null(),
        };
        // SAFETY: `self.value` is a live `METACALL_EXCEPTION`, and `metacall_error_from_value`
        // borrows the strings owned by the exception for `'a`.
        let status = unsafe { metacall_error_from_value(self.value.as_raw(), &mut err) };
        if status == 0 {
            Some(err)
        } else {
            None
        }
    }

    /// borrows the exception message, or `None` if C left it `NULL`.
    pub fn message(self) -> Option<StrRef<'a>> {
        let fields = self.raw_fields()?;
        // SAFETY: field is either NULL or a valid NUL-terminated string owned by the exception.
        unsafe { cstr_opt(fields.message) }.map(|c| StrRef::from_bytes(c.to_bytes()))
    }

    /// borrows the exception label/type name, or `None` if C left it `NULL`.
    pub fn label(self) -> Option<StrRef<'a>> {
        let fields = self.raw_fields()?;
        unsafe { cstr_opt(fields.label) }.map(|c| StrRef::from_bytes(c.to_bytes()))
    }

    /// borrows the exception stacktrace, or `None` if C left it `NULL`.
    pub fn stacktrace(self) -> Option<StrRef<'a>> {
        let fields = self.raw_fields()?;
        unsafe { cstr_opt(fields.stacktrace) }.map(|c| StrRef::from_bytes(c.to_bytes()))
    }

    /// returns the numeric error code attached to the exception.
    pub fn code(self) -> i64 {
        self.raw_fields().map_or(0, |f| f.code)
    }

    /// copies exception fields into a `Send + Sync` [`ThrownError`] snapshot in a single FFI call.
    pub fn to_thrown_error(self) -> ThrownError {
        let Some(fields) = self.raw_fields() else {
            return ThrownError {
                message: String::new(),
                label: None,
                code: 0,
                stacktrace: None,
                display: "Exception (code 0): ".to_owned(),
            };
        };

        let to_opt_string = |ptr| {
            // SAFETY: pointers in `fields` are either NULL or NUL-terminated exception strings.
            unsafe { cstr_opt(ptr) }.map(|c| String::from_utf8_lossy(c.to_bytes()).into_owned())
        };
        let message = to_opt_string(fields.message).unwrap_or_default();
        let label = to_opt_string(fields.label);
        let stacktrace = to_opt_string(fields.stacktrace);
        let code = fields.code;
        let display = match &label {
            Some(l) if !l.is_empty() => format!("{l} (code {code}): {message}"),
            _ => format!("Exception (code {code}): {message}"),
        };
        ThrownError {
            message,
            label,
            code,
            stacktrace,
            display,
        }
    }

    pub fn to_owned(self) -> Result<Exception, ConversionError> {
        Ok(Exception::from_checked_value(self.value.to_owned()?))
    }
}

impl Display for ExceptionRef<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let msg = self
            .message()
            .map(|s| s.to_string_lossy())
            .unwrap_or_default();
        match self.label().map(|s| s.to_string_lossy()) {
            Some(label) if !label.is_empty() => {
                write!(f, "{label} (code {}): {msg}", self.code())
            }
            _ => write!(f, "Exception (code {}): {msg}", self.code()),
        }
    }
}

impl Debug for ExceptionRef<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("ExceptionRef")
            .field("message", &self.message())
            .field("label", &self.label())
            .field("code", &self.code())
            .field("stacktrace", &self.stacktrace())
            .finish()
    }
}

/// owned RAII handle to a MetaCall exception (`METACALL_EXCEPTION`). `!Send` and `!Sync`.
#[derive(Clone)]
pub struct Exception(Value);

impl Exception {
    /// allocates a new MetaCall exception value (`metacall_error_exception`).
    ///
    /// passing `None` for `label` or `stacktrace` substitutes an empty string `""` rather than
    /// `NULL` so passing the exception into `node_loader` cannot hit `strlen(NULL)`.
    pub fn new(
        message: &str,
        label: Option<&str>,
        code: i64,
        stacktrace: Option<&str>,
    ) -> Result<Self, ConversionError> {
        let c_msg = CString::new(message).map_err(|_| ConversionError::NulByte)?;
        let c_label = match label {
            Some(s) => Some(CString::new(s).map_err(|_| ConversionError::NulByte)?),
            None => None,
        };
        let c_stack = match stacktrace {
            Some(s) => Some(CString::new(s).map_err(|_| ConversionError::NulByte)?),
            None => None,
        };

        // SAFETY: all pointers are valid NUL-terminated C strings copied by
        // `exception_create_const`; empty strings avoid `node_loader` NULL-deref bugs.
        let raw = unsafe {
            metacall_error_exception(
                c_msg.as_ptr(),
                c_label.as_ref().map_or(c"".as_ptr(), |s| s.as_ptr()),
                code,
                c_stack.as_ref().map_or(c"".as_ptr(), |s| s.as_ptr()),
            )
        };
        let val = Value::from_raw_with_runtime(raw, active_runtime_rc())
            .ok_or(ConversionError::AllocationFailed)?;
        Ok(Self(val))
    }

    pub(crate) fn from_checked_value(value: Value) -> Self {
        Self(value)
    }

    pub fn as_ref(&self) -> ExceptionRef<'_> {
        ExceptionRef::from_checked_value(self.0.as_ref())
    }

    pub fn as_value_ref(&self) -> ValueRef<'_> {
        self.0.as_ref()
    }

    pub fn into_value(self) -> Value {
        self.0
    }

    pub fn message(&self) -> Option<StrRef<'_>> {
        self.as_ref().message()
    }

    pub fn label(&self) -> Option<StrRef<'_>> {
        self.as_ref().label()
    }

    pub fn stacktrace(&self) -> Option<StrRef<'_>> {
        self.as_ref().stacktrace()
    }

    pub fn code(&self) -> i64 {
        self.as_ref().code()
    }

    /// copies exception fields into a `Send + Sync` [`ThrownError`] snapshot.
    pub fn to_thrown_error(&self) -> ThrownError {
        self.as_ref().to_thrown_error()
    }
}

impl From<Exception> for Value {
    fn from(ex: Exception) -> Self {
        ex.into_value()
    }
}

impl Display for Exception {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        Display::fmt(&self.as_ref(), f)
    }
}

impl Debug for Exception {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        Debug::fmt(&self.as_ref(), f)
    }
}

// ---------------------------------------------------------------------------
// ThrowableRef & Throwable
// ---------------------------------------------------------------------------

/// zero-copy borrowed reference to a `METACALL_THROWABLE` value.
#[derive(Clone, Copy)]
pub struct ThrowableRef<'a> {
    value: ValueRef<'a>,
}

impl<'a> ThrowableRef<'a> {
    pub(crate) fn from_checked_value(value: ValueRef<'a>) -> Self {
        Self { value }
    }

    pub fn as_value_ref(self) -> ValueRef<'a> {
        self.value
    }

    /// borrows the inner thrown value without copying or transferring ownership.
    ///
    /// in MetaCall C, `throwable_destroy` frees the inner value, so the returned [`ValueRef`] is
    /// tied to `'a`.
    pub fn value(self) -> Option<ValueRef<'a>> {
        // SAFETY: `self.value` is a live `METACALL_THROWABLE`; `metacall_throwable_value`
        // returns a pointer borrowed from the throwable.
        let inner = unsafe {
            let th = metacall_value_to_throwable(self.value.as_raw());
            metacall_throwable_value(th)
        };
        unsafe { ValueRef::from_raw(inner) }
    }

    /// borrows the inner [`ExceptionRef`] when the thrown value is a `METACALL_EXCEPTION`.
    pub fn as_exception(self) -> Option<ExceptionRef<'a>> {
        match self.value()?.view() {
            ValueView::Exception(ex) => Some(ex),
            _ => None,
        }
    }

    /// extracts an owned `Send + Sync` [`ThrownError`] snapshot.
    pub fn to_thrown_error(self) -> ThrownError {
        if let Some(ex) = self.as_exception() {
            return ex.to_thrown_error();
        }
        let message = match self.value() {
            Some(v) => match v.view() {
                ValueView::String(s) => s.to_string_lossy().into_owned(),
                other => format!("{other:?}"),
            },
            None => "null throwable".to_owned(),
        };
        ThrownError {
            display: message.clone(),
            message,
            label: None,
            code: 0,
            stacktrace: None,
        }
    }

    pub fn to_owned(self) -> Result<Throwable, ConversionError> {
        Ok(Throwable::from_checked_value(self.value.to_owned()?))
    }
}

impl Display for ThrowableRef<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        if let Some(ex) = self.as_exception() {
            return Display::fmt(&ex, f);
        }
        match self.value() {
            Some(v) => write!(f, "Throwable({v:?})"),
            None => f.write_str("Throwable(null)"),
        }
    }
}

impl Debug for ThrowableRef<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("ThrowableRef")
            .field("value", &self.value())
            .finish()
    }
}

/// owned RAII handle to a MetaCall throwable (`METACALL_THROWABLE`). `!Send` and `!Sync`.
///
/// to capture a live foreign `Throwable` from a call without converting it into [`ThrownError`],
/// use `Result<T, Throwable>` as the return type of [`MetaCall::call`](crate::MetaCall::call).
#[derive(Clone)]
pub struct Throwable(Value);

impl Throwable {
    pub(crate) fn from_checked_value(value: Value) -> Self {
        Self(value)
    }

    pub fn as_ref(&self) -> ThrowableRef<'_> {
        ThrowableRef::from_checked_value(self.0.as_ref())
    }

    pub fn as_value_ref(&self) -> ValueRef<'_> {
        self.0.as_ref()
    }

    pub fn into_value(self) -> Value {
        self.0
    }

    /// borrows the inner thrown value without copying.
    pub fn value(&self) -> Option<ValueRef<'_>> {
        self.as_ref().value()
    }

    /// borrows the inner [`ExceptionRef`] when the thrown value is an exception.
    pub fn as_exception(&self) -> Option<ExceptionRef<'_>> {
        self.as_ref().as_exception()
    }

    /// extracts a `Send + Sync` [`ThrownError`] snapshot.
    pub fn to_thrown_error(&self) -> ThrownError {
        self.as_ref().to_thrown_error()
    }
}

impl From<Throwable> for Value {
    fn from(th: Throwable) -> Self {
        th.into_value()
    }
}

impl Display for Throwable {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        Display::fmt(&self.as_ref(), f)
    }
}

impl Debug for Throwable {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        Debug::fmt(&self.as_ref(), f)
    }
}
