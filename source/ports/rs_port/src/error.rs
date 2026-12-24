use crate::{
    bindings::{
        metacall_error_from_value, metacall_error_t, metacall_throwable_value,
        metacall_value_to_throwable,
    },
    value::{ValueRef, ValueType},
};
use std::{
    error,
    ffi::{c_char, c_int, CStr, NulError},
    fmt,
    path::PathBuf,
    ptr,
};

/// Result of the operations of MetaCall.
pub type Result<T, E = MetaCallError> = std::result::Result<T, E>;

#[derive(Debug, Clone, PartialEq)]
/// Error of a call, a conversion or an access to a class or object.
pub enum MetaCallError {
    /// The function does not exist.
    FunctionNotFound(String),
    /// The class does not exist.
    ClassNotFound(String),
    /// The attribute does not exist or it cannot be read.
    AttributeNotFound(String),
    /// The attribute cannot be set.
    SetAttributeFailure(String),
    /// The object cannot be created with the constructor arguments.
    ObjectCreationFailure(String),
    /// A string passed to MetaCall contains a null character.
    InvalidString(NulError),
    /// The value has a type that cannot be converted to the type requested.
    TypeMismatch {
        expected: &'static str,
        found: ValueType,
    },
    /// The value has the right type but it does not fit in the type requested
    /// (i.e: a number out of range or a string that is not UTF-8).
    Conversion(String),
    /// The call threw an exception or another value.
    Thrown {
        label: String,
        message: String,
        code: i64,
        stacktrace: String,
    },
    /// The value cannot be serialized.
    SerializationFailure,
    /// The string cannot be deserialized.
    DeserializationFailure,
    /// The allocator for the serialized string cannot be created.
    AllocatorFailure,
}

impl MetaCallError {
    pub(crate) fn type_mismatch(expected: &'static str, found: ValueRef<'_>) -> Self {
        Self::TypeMismatch {
            expected,
            found: found.ty(),
        }
    }

    /// Error of a throwable returned by a call, the throwable is borrowed.
    pub(crate) fn thrown(throwable: ValueRef<'_>) -> Self {
        let mut error = metacall_error_t {
            message: ptr::null(),
            label: ptr::null(),
            code: 0,
            stacktrace: ptr::null(),
        };

        // The exception may be the throwable itself or the value it holds
        if unsafe { metacall_error_from_value(throwable.as_raw(), &mut error) } == 0 {
            return Self::Thrown {
                label: lossy_string(error.label),
                message: lossy_string(error.message),
                code: error.code,
                stacktrace: lossy_string(error.stacktrace),
            };
        }

        // The throwable holds another type of value (i.e: throw "message" in NodeJS)
        let inner = unsafe {
            ValueRef::from_raw(metacall_throwable_value(metacall_value_to_throwable(
                throwable.as_raw(),
            )))
        };
        let message = match inner.as_str() {
            Some(message) => message.to_owned(),
            None => format!("{:?}", inner),
        };

        Self::Thrown {
            label: String::new(),
            message,
            code: 0,
            stacktrace: String::new(),
        }
    }
}

/// Copies a string owned by MetaCall, a null pointer is an empty string.
pub(crate) fn lossy_string(string: *const c_char) -> String {
    if string.is_null() {
        return String::new();
    }

    unsafe { CStr::from_ptr(string) }
        .to_string_lossy()
        .into_owned()
}

impl From<NulError> for MetaCallError {
    fn from(error: NulError) -> Self {
        Self::InvalidString(error)
    }
}

impl fmt::Display for MetaCallError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::FunctionNotFound(name) => write!(f, "Function '{}' not found", name),
            Self::ClassNotFound(name) => write!(f, "Class '{}' not found", name),
            Self::AttributeNotFound(name) => write!(f, "Attribute '{}' not found", name),
            Self::SetAttributeFailure(name) => write!(f, "Failed to set the attribute '{}'", name),
            Self::ObjectCreationFailure(name) => {
                write!(f, "Failed to create the object '{}'", name)
            }
            Self::InvalidString(error) => write!(f, "Invalid string: {}", error),
            Self::TypeMismatch { expected, found } => {
                write!(
                    f,
                    "Expected a value of type {} but received {:?}",
                    expected, found
                )
            }
            Self::Conversion(message) => write!(f, "Invalid conversion: {}", message),
            Self::Thrown {
                label,
                message,
                code,
                ..
            } => {
                if label.is_empty() {
                    write!(f, "{}", message)
                } else {
                    write!(f, "{}: {} (code: {})", label, message, code)
                }
            }
            Self::SerializationFailure => write!(f, "Failed to serialize the value"),
            Self::DeserializationFailure => write!(f, "Failed to deserialize the string"),
            Self::AllocatorFailure => write!(f, "Failed to create the allocator"),
        }
    }
}

impl error::Error for MetaCallError {}

#[derive(Debug, Clone)]
/// This error happens when it's not possible to initialize the MetaCall core. You can check
/// your logs for more information.
pub struct MetaCallInitError(c_int);

impl MetaCallInitError {
    pub(crate) fn new(code: c_int) -> Self {
        Self(code)
    }
}

impl fmt::Display for MetaCallInitError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "Failed to initialize MetaCall with code: {}", self.0)
    }
}

impl error::Error for MetaCallInitError {}

#[derive(Debug, Clone)]
/// This error may happen when loading a code. Check your logs for more information if you
/// get `FromFileFailure` or `FromMemoryFailure` error variant.
pub enum MetaCallLoaderError {
    /// File not found.
    FileNotFound(PathBuf),
    /// Failed to load from file.
    FromFileFailure,
    /// Failed to load from memory.
    FromMemoryFailure,
    /// Failed to set execution path.
    ExecutionPathFailure,
    /// Not a file or permission denied.
    NotAFileOrPermissionDenied(PathBuf),
    /// The path is not valid UTF-8.
    InvalidPath(PathBuf),
    /// Null character detected.
    InvalidString(NulError),
}

impl From<NulError> for MetaCallLoaderError {
    fn from(error: NulError) -> Self {
        Self::InvalidString(error)
    }
}

impl fmt::Display for MetaCallLoaderError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::FileNotFound(path) => write!(f, "File {} not found", path.display()),
            Self::FromFileFailure => write!(f, "Failed to load from file"),
            Self::FromMemoryFailure => write!(f, "Failed to load from memory"),
            Self::ExecutionPathFailure => write!(f, "Failed to set the execution path"),
            Self::NotAFileOrPermissionDenied(path) => {
                write!(f, "{} is not a file or permission denied", path.display())
            }
            Self::InvalidPath(path) => write!(f, "{} is not valid UTF-8", path.display()),
            Self::InvalidString(error) => write!(f, "Invalid string: {}", error),
        }
    }
}

impl error::Error for MetaCallLoaderError {}
