//! error types for MetaCall runtime, loading, conversion, calling, and serialization.
//!
//! every error type is `Send + Sync + 'static` so `?` composes with `anyhow` and
//! `Box<dyn std::error::Error + Send + Sync>`. when a foreign call throws, [`CallError::Thrown`]
//! boxes a [`ThrownError`] snapshot on the cold error path so the success path pays zero extra
//! stack size or allocations. callers that want the live foreign [`Throwable`](crate::Throwable)
//! value without copying can call with `Result<T, Throwable>` as the return type.

use crate::value::ValueType;
use std::{
    ffi::c_int,
    fmt::{self, Display, Formatter},
    path::PathBuf,
    str::Utf8Error,
};

/// top-level error returned by MetaCall operations.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum Error {
    /// runtime initialization failure.
    Init(InitError),
    /// deterministic runtime shutdown failure.
    Destroy(DestroyError),
    /// script, package, configuration, or handle loading failure.
    Load(LoadError),
    /// value conversion or type mismatch failure.
    Conversion(ConversionError),
    /// foreign function, method, or attribute invocation failure.
    Call(CallError),
    /// async future settlement, await, or timeout failure.
    Async(AsyncError),
    /// Rust closure or function registration failure.
    Register(RegisterError),
    /// value serialization or deserialization failure.
    Serial(SerialError),
}

impl Error {
    /// returns `true` if a requested symbol or attribute was not found.
    pub fn is_not_found(&self) -> bool {
        matches!(
            self,
            Self::Call(CallError::NotFound { .. } | CallError::AttributeNotFound { .. })
        )
    }

    /// returns `true` if the operation failed because MetaCall is not initialized.
    pub fn is_not_initialized(&self) -> bool {
        matches!(
            self,
            Self::Load(LoadError::NotInitialized)
                | Self::Call(CallError::NotInitialized)
                | Self::Register(RegisterError::NotInitialized)
                | Self::Serial(SerialError::NotInitialized)
        )
    }

    /// returns `true` if foreign code threw an exception or rejected a future.
    pub fn is_thrown(&self) -> bool {
        self.as_thrown().is_some()
    }

    /// returns the captured [`ThrownError`] snapshot if foreign code threw or rejected a future.
    pub fn as_thrown(&self) -> Option<&ThrownError> {
        match self {
            Self::Call(CallError::Thrown(thrown)) | Self::Async(AsyncError::Rejected(thrown)) => {
                Some(thrown)
            }
            _ => None,
        }
    }
}

impl Display for Error {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Init(err) => Display::fmt(err, f),
            Self::Destroy(err) => Display::fmt(err, f),
            Self::Load(err) => Display::fmt(err, f),
            Self::Conversion(err) => Display::fmt(err, f),
            Self::Call(err) => Display::fmt(err, f),
            Self::Async(err) => Display::fmt(err, f),
            Self::Register(err) => Display::fmt(err, f),
            Self::Serial(err) => Display::fmt(err, f),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Init(err) => Some(err),
            Self::Destroy(err) => Some(err),
            Self::Load(err) => Some(err),
            Self::Conversion(err) => Some(err),
            Self::Call(err) => Some(err),
            Self::Async(err) => Some(err),
            Self::Register(err) => Some(err),
            Self::Serial(err) => Some(err),
        }
    }
}

impl From<InitError> for Error {
    fn from(err: InitError) -> Self {
        Self::Init(err)
    }
}

impl From<DestroyError> for Error {
    fn from(err: DestroyError) -> Self {
        Self::Destroy(err)
    }
}

impl From<LoadError> for Error {
    fn from(err: LoadError) -> Self {
        Self::Load(err)
    }
}

impl From<ConversionError> for Error {
    fn from(err: ConversionError) -> Self {
        Self::Conversion(err)
    }
}

impl From<CallError> for Error {
    fn from(err: CallError) -> Self {
        Self::Call(err)
    }
}

impl From<AsyncError> for Error {
    fn from(err: AsyncError) -> Self {
        Self::Async(err)
    }
}

impl From<RegisterError> for Error {
    fn from(err: RegisterError) -> Self {
        Self::Register(err)
    }
}

impl From<SerialError> for Error {
    fn from(err: SerialError) -> Self {
        Self::Serial(err)
    }
}

/// errors returned by [`MetaCall::init`](crate::MetaCall::init) and [`MetaCallBuilder::init`](crate::MetaCallBuilder::init).
#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum InitError {
    /// runtime is already active in this process.
    AlreadyInitialized,
    /// another thread is currently initializing the runtime.
    InProgress,
    /// runtime is currently shutting down.
    Destroying,
    /// linked `libmetacall` is older than the minimum ABI version required by this crate.
    UnsupportedCoreVersion { found: u32, minimum: u32 },
    /// `metacall_initialize` returned a non-zero error code.
    CoreInitFailed(c_int),
    /// applying loader options via `metacall_initialize_ex` failed for `tag`.
    LoaderOptionsFailed { tag: String },
    /// a runtime argument or loader option could not be converted for C.
    InvalidArg(ConversionError),
}

impl Display for InitError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::AlreadyInitialized => write!(f, "metacall runtime is already initialized"),
            Self::InProgress => write!(f, "metacall runtime initialization is already in progress"),
            Self::Destroying => write!(f, "metacall runtime is currently shutting down"),
            Self::UnsupportedCoreVersion { found, minimum } => write!(
                f,
                "linked libmetacall version 0x{found:08x} is older than minimum supported 0x{minimum:08x}"
            ),
            Self::CoreInitFailed(code) => {
                write!(f, "metacall_initialize failed with status {code}")
            }
            Self::LoaderOptionsFailed { tag } => {
                write!(f, "failed to configure loader options for '{tag}'")
            }
            Self::InvalidArg(err) => write!(f, "invalid initialization argument: {err}"),
        }
    }
}

impl std::error::Error for InitError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::InvalidArg(err) => Some(err),
            _ => None,
        }
    }
}

impl From<ConversionError> for InitError {
    fn from(err: ConversionError) -> Self {
        Self::InvalidArg(err)
    }
}

/// errors returned by [`MetaCall::try_destroy`](crate::MetaCall::try_destroy).
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum DestroyError {
    /// one or more `Value` or `Handle` instances still keep the runtime alive.
    ActiveReferences { count: usize },
}

impl Display for DestroyError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::ActiveReferences { count } => write!(
                f,
                "cannot destroy metacall runtime while {count} handle, value, or future reference(s) remain alive"
            ),
        }
    }
}

impl std::error::Error for DestroyError {}

/// errors returned when loading scripts, packages, configurations, or managing handles.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum LoadError {
    /// MetaCall has not been initialized on this process.
    NotInitialized,
    /// `files` was called with an empty path iterator.
    EmptyPaths,
    /// a filesystem path was not valid UTF-8.
    InvalidPath(PathBuf),
    /// a tag, path, or source buffer contained an interior NUL byte.
    NulByte,
    /// failed to convert loader options data.
    InvalidOptions(ConversionError),
    /// `metacall_load_from_file` or `_ex` returned non-zero.
    FromFile { tag: String, paths: Vec<PathBuf> },
    /// `metacall_load_from_memory` or `_ex` returned non-zero.
    FromMemory { tag: String },
    /// `metacall_load_from_package` or `_ex` returned non-zero.
    FromPackage { tag: String, path: PathBuf },
    /// `metacall_load_from_configuration` returned non-zero.
    FromConfiguration { path: PathBuf },
    /// `metacall_execution_path` returned non-zero.
    ExecutionPath { tag: String, path: PathBuf },
    /// `metacall_handle_populate` returned non-zero.
    HandlePopulate,
    /// `metacall_clear` returned non-zero.
    HandleClear,
    /// `Handle::clear` was called while another handle populated into it or an extracted
    /// `Function`/`Class`/`Object`/`Template` handle is still alive.
    HandleInUse,
    /// `metacall_handle_export` returned null.
    HandleExport,
    /// C allocator creation failed while loading configuration.
    AllocatorFailed,
    /// scoped load returned success with a null handle pointer.
    NullHandle,
}

impl Display for LoadError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotInitialized => write!(f, "metacall runtime is not initialized"),
            Self::EmptyPaths => write!(f, "load from files requires at least one path"),
            Self::InvalidPath(path) => {
                write!(f, "path '{}' is not valid UTF-8", path.display())
            }
            Self::NulByte => write!(f, "input string contained an interior NUL byte"),
            Self::InvalidOptions(err) => write!(f, "invalid loader options: {err}"),
            Self::FromFile { tag, paths } => {
                write!(f, "failed to load file(s) {paths:?} with loader '{tag}'")
            }
            Self::FromMemory { tag } => {
                write!(f, "failed to load memory buffer with loader '{tag}'")
            }
            Self::FromPackage { tag, path } => write!(
                f,
                "failed to load package '{}' with loader '{tag}'",
                path.display()
            ),
            Self::FromConfiguration { path } => {
                write!(f, "failed to load configuration '{}'", path.display())
            }
            Self::ExecutionPath { tag, path } => write!(
                f,
                "failed to set execution path '{}' for loader '{tag}'",
                path.display()
            ),
            Self::HandlePopulate => write!(f, "failed to populate destination handle"),
            Self::HandleClear => write!(f, "failed to clear handle"),
            Self::HandleInUse => write!(
                f,
                "cannot clear handle while a handle populated into it is still alive"
            ),
            Self::HandleExport => write!(f, "failed to export handle scope"),
            Self::AllocatorFailed => write!(f, "failed to create metacall allocator"),
            Self::NullHandle => write!(f, "scoped load succeeded but produced a null handle"),
        }
    }
}

impl std::error::Error for LoadError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::InvalidOptions(err) => Some(err),
            _ => None,
        }
    }
}

/// errors returned when converting between Rust types and MetaCall values.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum ConversionError {
    /// MetaCall value had a different type than requested.
    TypeMismatch {
        expected: &'static str,
        actual: Option<ValueType>,
    },
    /// integer value did not fit the target Rust or C integer type.
    IntOverflow { target: &'static str, value: String },
    /// float value was non-finite or had a fractional part when converting to an integer.
    NotAnInteger { target: &'static str, value: f64 },
    /// MetaCall string bytes were not valid UTF-8.
    InvalidUtf8(Utf8Error),
    /// Rust `char` was outside 7-bit ASCII and cannot fit in MetaCall's 1-byte `METACALL_CHAR`.
    InvalidChar(char),
    /// string passed to C contained an interior NUL byte.
    NulByte,
    /// map entry was not a 2-element `[key, value]` array.
    MalformedMapEntry,
    /// `metacall_value_create_*` or `metacall_value_copy` returned null.
    AllocationFailed,
    /// value had `METACALL_INVALID` or an unrecognized type id.
    InvalidValue,
    /// direct `serde` serialization or deserialization failure.
    #[cfg(feature = "serde")]
    Serde(String),
}

impl Display for ConversionError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::TypeMismatch { expected, actual } => match actual {
                Some(actual) => write!(f, "type mismatch: expected {expected}, got {actual:?}"),
                None => write!(f, "type mismatch: expected {expected}, got invalid value"),
            },
            Self::IntOverflow { target, value } => {
                write!(f, "integer value {value} overflows target type {target}")
            }
            Self::NotAnInteger { target, value } => {
                write!(
                    f,
                    "float value {value} cannot be converted to integer type {target}"
                )
            }
            Self::InvalidUtf8(err) => write!(f, "metacall string is not valid UTF-8: {err}"),
            Self::InvalidChar(ch) => write!(
                f,
                "char '{ch}' (U+{:04X}) is non-ASCII and does not fit in METACALL_CHAR",
                *ch as u32
            ),
            Self::NulByte => write!(f, "string contained an interior NUL byte"),
            Self::MalformedMapEntry => write!(f, "map entry is not a 2-element [key, value] pair"),
            Self::AllocationFailed => write!(f, "metacall value allocation returned null"),
            Self::InvalidValue => write!(f, "metacall value has invalid type id"),
            #[cfg(feature = "serde")]
            Self::Serde(msg) => f.write_str(msg),
        }
    }
}

impl std::error::Error for ConversionError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::InvalidUtf8(err) => Some(err),
            _ => None,
        }
    }
}

impl From<Utf8Error> for ConversionError {
    fn from(err: Utf8Error) -> Self {
        Self::InvalidUtf8(err)
    }
}

/// owned `Send + Sync` snapshot of a foreign thrown value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThrownError {
    pub message: String,
    pub label: Option<String>,
    pub code: i64,
    pub stacktrace: Option<String>,
    pub display: String,
}

impl Display for ThrownError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        if !self.display.is_empty() {
            return f.write_str(&self.display);
        }
        match &self.label {
            Some(label) if !label.is_empty() => {
                write!(f, "{label} (code {}): {}", self.code, self.message)
            }
            _ => write!(f, "exception (code {}): {}", self.code, self.message),
        }
    }
}

impl std::error::Error for ThrownError {}

/// errors returned by foreign function, method, constructor, or attribute operations.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum CallError {
    /// MetaCall has not been initialized on this process.
    NotInitialized,
    /// named function or class was not found in the requested scope.
    NotFound { name: String },
    /// C call returned `NULL`, indicating an error (missing method, overload ambiguity, invalid arg, or OOM).
    NullReturn { name: String },
    /// class or object attribute lookup returned `NULL`.
    AttributeNotFound { key: String },
    /// class or object attribute assignment returned non-zero.
    AttributeSetFailed { key: String },
    /// foreign code threw an exception or arbitrary throwable value.
    Thrown(Box<ThrownError>),
}

impl Display for CallError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotInitialized => write!(f, "metacall runtime is not initialized"),
            Self::NotFound { name } => write!(f, "symbol '{name}' was not found"),
            Self::NullReturn { name } => {
                write!(f, "call to '{name}' returned null (runtime error)")
            }
            Self::AttributeNotFound { key } => write!(f, "attribute '{key}' was not found"),
            Self::AttributeSetFailed { key } => write!(f, "failed to set attribute '{key}'"),
            Self::Thrown(thrown) => Display::fmt(thrown, f),
        }
    }
}

impl std::error::Error for CallError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Thrown(thrown) => Some(thrown),
            _ => None,
        }
    }
}

/// errors returned by asynchronous future attachment, polling, or blocking wait.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum AsyncError {
    /// attaching callbacks via `metacall_await_future` or `metacallfv_await_s` returned `NULL`.
    AwaitFailed,
    /// foreign future or promise rejected with a value or exception.
    Rejected(Box<ThrownError>),
    /// Rust callback or decoder panicked while settling the future.
    CallbackPanicked(String),
    /// `Future::block_on_timeout` elapsed before the foreign future settled.
    Timeout,
}

impl Display for AsyncError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::AwaitFailed => write!(f, "metacall async await returned null"),
            Self::Rejected(thrown) => write!(f, "future rejected: {thrown}"),
            Self::CallbackPanicked(msg) => write!(f, "async callback panicked: {msg}"),
            Self::Timeout => write!(f, "timed out waiting for metacall future"),
        }
    }
}

impl std::error::Error for AsyncError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Rejected(thrown) => Some(thrown),
            _ => None,
        }
    }
}

/// errors returned when registering Rust closures or functions into MetaCall.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum RegisterError {
    /// MetaCall has not been initialized on this process.
    NotInitialized,
    /// target loader tag could not be resolved or loaded.
    LoaderNotFound { tag: String },
    /// `Handle::register` was called with a loader tag that does not match the handle's owning loader.
    LoaderMismatch { expected: String, got: String },
    /// `metacall_registerv_closure` or `metacall_register_loaderv` returned non-zero (for example,
    /// duplicate symbol name in the target scope).
    AlreadyExistsOrFailed { name: Option<String> },
    /// symbol name or loader tag contained an interior NUL byte.
    InvalidName,
    /// anonymous closure registration succeeded with a null function value pointer.
    NullFunction,
}

impl Display for RegisterError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotInitialized => write!(f, "metacall runtime is not initialized"),
            Self::LoaderNotFound { tag } => write!(f, "metacall loader '{tag}' was not found"),
            Self::LoaderMismatch { expected, got } => write!(
                f,
                "cannot register into handle owned by loader '{expected}' using mismatched tag '{got}'"
            ),
            Self::AlreadyExistsOrFailed { name: Some(name) } => {
                write!(
                    f,
                    "failed to register function '{name}' (already defined or invalid)"
                )
            }
            Self::AlreadyExistsOrFailed { name: None } => {
                write!(f, "failed to register anonymous closure")
            }
            Self::InvalidName => write!(f, "registration name or tag contained an interior NUL"),
            Self::NullFunction => {
                write!(f, "anonymous closure registration returned a null function")
            }
        }
    }
}

impl std::error::Error for RegisterError {}

/// errors returned by serialization, deserialization, and runtime introspection.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum SerialError {
    /// serialization or introspection was called before MetaCall was initialized.
    NotInitialized,
    /// creating the internal MetaCall allocator failed.
    AllocatorFailed,
    /// `metacall_serialize` or `metacall_inspect` returned null.
    SerializeFailed,
    /// `metacall_deserialize` returned null.
    DeserializeFailed,
    /// serialized output from C was not valid UTF-8.
    InvalidUtf8(Utf8Error),
    /// input serializer name or buffer contained an interior NUL byte.
    NulByte,
    /// value conversion failed before serialization or after deserialization.
    Conversion(ConversionError),
}

impl Display for SerialError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotInitialized => write!(f, "metacall runtime is not initialized"),
            Self::AllocatorFailed => write!(f, "failed to create metacall allocator"),
            Self::SerializeFailed => write!(f, "metacall serialization returned null"),
            Self::DeserializeFailed => write!(f, "metacall deserialization returned null"),
            Self::InvalidUtf8(err) => {
                write!(f, "serialized metacall output is not valid UTF-8: {err}")
            }
            Self::NulByte => write!(f, "input string contained an interior NUL byte"),
            Self::Conversion(err) => Display::fmt(err, f),
        }
    }
}

impl std::error::Error for SerialError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::InvalidUtf8(err) => Some(err),
            Self::Conversion(err) => Some(err),
            _ => None,
        }
    }
}

impl From<ConversionError> for SerialError {
    fn from(err: ConversionError) -> Self {
        Self::Conversion(err)
    }
}

impl From<Utf8Error> for SerialError {
    fn from(err: Utf8Error) -> Self {
        Self::InvalidUtf8(err)
    }
}

// enforce `Error: Send + Sync + 'static` at compile time.
const _: fn() = || {
    fn assert_send_sync<T: Send + Sync + 'static>() {}
    assert_send_sync::<Error>();
};
