//! two-tier MetaCall values: zero-cost borrowed [`ValueRef`] / [`ValueView`] and owned [`Value`].

mod containers;
mod convert;

pub use containers::{ArrayIter, ArrayRef, MapIter, MapRef, MapTryIter};
pub use convert::{FromValue, FromValueOwned, IntoValue};

use crate::{
    error::{ConversionError, SerialError},
    ffi::cstr_opt,
    runtime::{active_runtime_rc, RuntimeInner},
    serial::{serialize_raw, serialize_raw_with},
    types::{
        ClassRef, ExceptionRef, FunctionRef, FutureRef, ObjectRef, Pointer, TemplateRef,
        ThrowableRef, TypeRef,
    },
};
use metacall_sys::{
    metacall_value_copy, metacall_value_count, metacall_value_destroy, metacall_value_id,
    metacall_value_size, metacall_value_t, metacall_value_to_array, metacall_value_to_bool,
    metacall_value_to_buffer, metacall_value_to_char, metacall_value_to_double,
    metacall_value_to_float, metacall_value_to_int, metacall_value_to_long, metacall_value_to_map,
    metacall_value_to_ptr, metacall_value_to_short, metacall_value_to_string,
    metacall_value_type_name,
};
use std::{
    borrow::Cow,
    fmt::{self, Debug, Display, Formatter},
    marker::PhantomData,
    mem::ManuallyDrop,
    ops::{Deref, DerefMut},
    ptr::NonNull,
    rc::Rc,
    slice,
    str::Utf8Error,
};

/// discriminant of a MetaCall value, mirroring `enum metacall_value_id`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ValueType {
    Bool,
    Char,
    Short,
    Int,
    Long,
    Float,
    Double,
    String,
    Buffer,
    Array,
    Map,
    Pointer,
    Future,
    Function,
    Null,
    Class,
    Object,
    Exception,
    Throwable,
    Type,
    Template,
}

impl ValueType {
    /// maps a raw C `metacall_value_id` to a [`ValueType`], returning `None` for invalid/size sentinels.
    pub fn from_raw(id: metacall_value_id) -> Option<Self> {
        match id {
            metacall_value_id::METACALL_BOOL => Some(Self::Bool),
            metacall_value_id::METACALL_CHAR => Some(Self::Char),
            metacall_value_id::METACALL_SHORT => Some(Self::Short),
            metacall_value_id::METACALL_INT => Some(Self::Int),
            metacall_value_id::METACALL_LONG => Some(Self::Long),
            metacall_value_id::METACALL_FLOAT => Some(Self::Float),
            metacall_value_id::METACALL_DOUBLE => Some(Self::Double),
            metacall_value_id::METACALL_STRING => Some(Self::String),
            metacall_value_id::METACALL_BUFFER => Some(Self::Buffer),
            metacall_value_id::METACALL_ARRAY => Some(Self::Array),
            metacall_value_id::METACALL_MAP => Some(Self::Map),
            metacall_value_id::METACALL_PTR => Some(Self::Pointer),
            metacall_value_id::METACALL_FUTURE => Some(Self::Future),
            metacall_value_id::METACALL_FUNCTION => Some(Self::Function),
            metacall_value_id::METACALL_NULL => Some(Self::Null),
            metacall_value_id::METACALL_CLASS => Some(Self::Class),
            metacall_value_id::METACALL_OBJECT => Some(Self::Object),
            metacall_value_id::METACALL_EXCEPTION => Some(Self::Exception),
            metacall_value_id::METACALL_THROWABLE => Some(Self::Throwable),
            metacall_value_id::METACALL_TYPE => Some(Self::Type),
            metacall_value_id::METACALL_TEMPLATE => Some(Self::Template),
            metacall_value_id::METACALL_SIZE | metacall_value_id::METACALL_INVALID => None,
        }
    }

    /// converts back to the raw C `metacall_value_id`.
    pub fn to_raw(self) -> metacall_value_id {
        match self {
            Self::Bool => metacall_value_id::METACALL_BOOL,
            Self::Char => metacall_value_id::METACALL_CHAR,
            Self::Short => metacall_value_id::METACALL_SHORT,
            Self::Int => metacall_value_id::METACALL_INT,
            Self::Long => metacall_value_id::METACALL_LONG,
            Self::Float => metacall_value_id::METACALL_FLOAT,
            Self::Double => metacall_value_id::METACALL_DOUBLE,
            Self::String => metacall_value_id::METACALL_STRING,
            Self::Buffer => metacall_value_id::METACALL_BUFFER,
            Self::Array => metacall_value_id::METACALL_ARRAY,
            Self::Map => metacall_value_id::METACALL_MAP,
            Self::Pointer => metacall_value_id::METACALL_PTR,
            Self::Future => metacall_value_id::METACALL_FUTURE,
            Self::Function => metacall_value_id::METACALL_FUNCTION,
            Self::Null => metacall_value_id::METACALL_NULL,
            Self::Class => metacall_value_id::METACALL_CLASS,
            Self::Object => metacall_value_id::METACALL_OBJECT,
            Self::Exception => metacall_value_id::METACALL_EXCEPTION,
            Self::Throwable => metacall_value_id::METACALL_THROWABLE,
            Self::Type => metacall_value_id::METACALL_TYPE,
            Self::Template => metacall_value_id::METACALL_TEMPLATE,
        }
    }
}

impl Display for ValueType {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::Bool => "bool",
            Self::Char => "char",
            Self::Short => "short",
            Self::Int => "int",
            Self::Long => "long",
            Self::Float => "float",
            Self::Double => "double",
            Self::String => "string",
            Self::Buffer => "buffer",
            Self::Array => "array",
            Self::Map => "map",
            Self::Pointer => "pointer",
            Self::Future => "future",
            Self::Function => "function",
            Self::Null => "null",
            Self::Class => "class",
            Self::Object => "object",
            Self::Exception => "exception",
            Self::Throwable => "throwable",
            Self::Type => "type",
            Self::Template => "template",
        };
        f.write_str(name)
    }
}

/// zero-copy borrowed view of a `METACALL_STRING` payload (excluding the trailing NUL byte).
///
/// keeping raw bytes lets [`ValueRef::view`] stay infallible even if a foreign loader returns
/// non-UTF-8 bytes; call [`StrRef::as_str`] for strict UTF-8 or [`StrRef::to_string_lossy`].
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct StrRef<'a> {
    bytes: &'a [u8],
}

impl<'a> StrRef<'a> {
    pub(crate) fn from_bytes(bytes: &'a [u8]) -> Self {
        Self { bytes }
    }

    /// raw string bytes without the trailing NUL terminator.
    pub fn as_bytes(self) -> &'a [u8] {
        self.bytes
    }

    /// validates UTF-8 and borrows the string without copying.
    pub fn as_str(self) -> Result<&'a str, Utf8Error> {
        std::str::from_utf8(self.bytes)
    }

    /// decodes as UTF-8, replacing invalid sequences with U+FFFD.
    pub fn to_string_lossy(self) -> Cow<'a, str> {
        String::from_utf8_lossy(self.bytes)
    }

    pub fn len(self) -> usize {
        self.bytes.len()
    }

    pub fn is_empty(self) -> bool {
        self.bytes.is_empty()
    }
}

impl AsRef<[u8]> for StrRef<'_> {
    fn as_ref(&self) -> &[u8] {
        self.bytes
    }
}

impl PartialEq<str> for StrRef<'_> {
    fn eq(&self, other: &str) -> bool {
        self.bytes == other.as_bytes()
    }
}

impl PartialEq<&str> for StrRef<'_> {
    fn eq(&self, other: &&str) -> bool {
        self.bytes == other.as_bytes()
    }
}

impl PartialEq<String> for StrRef<'_> {
    fn eq(&self, other: &String) -> bool {
        self.bytes == other.as_bytes()
    }
}

impl PartialEq<&String> for StrRef<'_> {
    fn eq(&self, other: &&String) -> bool {
        self.bytes == other.as_bytes()
    }
}

impl PartialEq<StrRef<'_>> for str {
    fn eq(&self, other: &StrRef<'_>) -> bool {
        self.as_bytes() == other.bytes
    }
}

impl PartialEq<StrRef<'_>> for &str {
    fn eq(&self, other: &StrRef<'_>) -> bool {
        self.as_bytes() == other.bytes
    }
}

impl Debug for StrRef<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self.as_str() {
            Ok(s) => Debug::fmt(s, f),
            Err(_) => Debug::fmt(&self.bytes, f),
        }
    }
}

impl Display for StrRef<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_string_lossy())
    }
}

/// explicit owned buffer wrapper mapping to `METACALL_BUFFER`.
///
/// distinct from `Vec<u8>`, which maps to `METACALL_ARRAY` of integers.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct Bytes(pub Vec<u8>);

impl Bytes {
    pub fn as_slice(&self) -> &[u8] {
        &self.0
    }

    pub fn into_vec(self) -> Vec<u8> {
        self.0
    }
}

impl From<Vec<u8>> for Bytes {
    fn from(v: Vec<u8>) -> Self {
        Self(v)
    }
}

impl From<&[u8]> for Bytes {
    fn from(s: &[u8]) -> Self {
        Self(s.to_vec())
    }
}

impl From<Bytes> for Vec<u8> {
    fn from(b: Bytes) -> Self {
        b.0
    }
}

impl AsRef<[u8]> for Bytes {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

impl Deref for Bytes {
    type Target = [u8];

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl DerefMut for Bytes {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

impl PartialEq<[u8]> for Bytes {
    fn eq(&self, other: &[u8]) -> bool {
        self.0.as_slice() == other
    }
}

impl PartialEq<&[u8]> for Bytes {
    fn eq(&self, other: &&[u8]) -> bool {
        self.0.as_slice() == *other
    }
}

impl PartialEq<Vec<u8>> for Bytes {
    fn eq(&self, other: &Vec<u8>) -> bool {
        self.0 == *other
    }
}

/// zero-copy borrowed buffer view mapping to `METACALL_BUFFER`.
///
/// distinct from `&[u8]`, which maps to `METACALL_ARRAY` of integers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BytesRef<'a>(pub &'a [u8]);

impl<'a> BytesRef<'a> {
    pub fn as_slice(self) -> &'a [u8] {
        self.0
    }

    pub fn len(self) -> usize {
        self.0.len()
    }

    pub fn is_empty(self) -> bool {
        self.0.is_empty()
    }
}

impl<'a> AsRef<[u8]> for BytesRef<'a> {
    fn as_ref(&self) -> &[u8] {
        self.0
    }
}

impl Deref for BytesRef<'_> {
    type Target = [u8];

    fn deref(&self) -> &Self::Target {
        self.0
    }
}

impl PartialEq<[u8]> for BytesRef<'_> {
    fn eq(&self, other: &[u8]) -> bool {
        self.0 == other
    }
}

impl PartialEq<&[u8]> for BytesRef<'_> {
    fn eq(&self, other: &&[u8]) -> bool {
        self.0 == *other
    }
}

/// single-dispatch algebraic view of a borrowed [`ValueRef`].
#[derive(Debug, Clone, Copy)]
#[non_exhaustive]
pub enum ValueView<'a> {
    Null,
    Bool(bool),
    /// MetaCall `METACALL_CHAR` stored as a portable signed 8-bit integer across x86_64 and
    /// arm64 (matching `rs_loader` directly). on platforms where C `char` is unsigned (such as
    /// aarch64 Linux), the raw byte is bit-preserved via `c as i8`. converting to Rust `char`
    /// through [`FromValue`] validates 7-bit ASCII instead of truncating.
    Char(i8),
    Short(i16),
    Int(i32),
    /// MetaCall `METACALL_LONG` widened to `i64` so callers pattern-match identically on Unix
    /// LP64 (`c_long = i64`) and Windows LLP64 (`c_long = i32`).
    Long(i64),
    Float(f32),
    Double(f64),
    String(StrRef<'a>),
    Buffer(BytesRef<'a>),
    Array(ArrayRef<'a>),
    Map(MapRef<'a>),
    Pointer(Pointer),
    Future(FutureRef<'a>),
    Function(FunctionRef<'a>),
    Class(ClassRef<'a>),
    Object(ObjectRef<'a>),
    Exception(ExceptionRef<'a>),
    Throwable(ThrowableRef<'a>),
    Type(TypeRef<'a>),
    Template(TemplateRef<'a>),
    /// returned when the underlying C value has `METACALL_INVALID` or an unknown type tag.
    Invalid,
}

impl ValueView<'_> {
    pub(crate) fn value_type(&self) -> Option<ValueType> {
        match self {
            Self::Null => Some(ValueType::Null),
            Self::Bool(_) => Some(ValueType::Bool),
            Self::Char(_) => Some(ValueType::Char),
            Self::Short(_) => Some(ValueType::Short),
            Self::Int(_) => Some(ValueType::Int),
            Self::Long(_) => Some(ValueType::Long),
            Self::Float(_) => Some(ValueType::Float),
            Self::Double(_) => Some(ValueType::Double),
            Self::String(_) => Some(ValueType::String),
            Self::Buffer(_) => Some(ValueType::Buffer),
            Self::Array(_) => Some(ValueType::Array),
            Self::Map(_) => Some(ValueType::Map),
            Self::Pointer(_) => Some(ValueType::Pointer),
            Self::Future(_) => Some(ValueType::Future),
            Self::Function(_) => Some(ValueType::Function),
            Self::Class(_) => Some(ValueType::Class),
            Self::Object(_) => Some(ValueType::Object),
            Self::Exception(_) => Some(ValueType::Exception),
            Self::Throwable(_) => Some(ValueType::Throwable),
            Self::Type(_) => Some(ValueType::Type),
            Self::Template(_) => Some(ValueType::Template),
            Self::Invalid => None,
        }
    }
}

/// zero-cost 1-word borrowed reference to a MetaCall value.
///
/// works without a Rust-owned [`MetaCall`](crate::MetaCall) guard, making it directly usable
/// from C callbacks and `rs_loader`.
///
/// # Examples
///
/// a borrowed `ValueRef` cannot outlive its parent [`Value`]:
///
/// ```compile_fail
/// use metacall::{IntoValue, ValueRef};
///
/// let dangling: ValueRef<'_> = {
///     let val = 42_i32.into_value().unwrap();
///     val.as_ref()
/// };
/// let _ = dangling.view();
/// ```
#[derive(Clone, Copy)]
pub struct ValueRef<'a> {
    ptr: NonNull<metacall_value_t>,
    _lifetime: PhantomData<&'a metacall_value_t>,
}

impl<'a> ValueRef<'a> {
    /// wraps a raw MetaCall value pointer without taking ownership.
    ///
    /// # Safety
    /// if non-null, `ptr` must point to a valid MetaCall value that remains live and unmutated
    /// for the entire lifetime `'a`.
    pub unsafe fn from_raw(ptr: *mut metacall_value_t) -> Option<Self> {
        NonNull::new(ptr).map(|ptr| Self {
            ptr,
            _lifetime: PhantomData,
        })
    }

    /// returns the underlying raw pointer.
    pub fn as_raw(self) -> *mut metacall_value_t {
        self.ptr.as_ptr()
    }

    /// returns the MetaCall type discriminant of this value.
    pub fn kind(self) -> Option<ValueType> {
        // SAFETY: `self.ptr` is a valid live MetaCall value for `'a`.
        let id = unsafe { metacall_value_id(self.ptr.as_ptr()) };
        ValueType::from_raw(id)
    }

    /// returns the human-readable C type name reported by MetaCall.
    pub fn type_name(self) -> &'a str {
        // SAFETY: `metacall_value_type_name` returns a static C string literal or NULL.
        let ptr = unsafe { metacall_value_type_name(self.ptr.as_ptr()) };
        unsafe { cstr_opt(ptr) }
            .and_then(|s| s.to_str().ok())
            .unwrap_or("invalid")
    }

    /// dispatches into a typed [`ValueView`] with a single `metacall_value_id` FFI call.
    pub fn view(self) -> ValueView<'a> {
        let raw = self.ptr.as_ptr();
        // SAFETY: `raw` is valid for `'a` and each getter matches its checked `metacall_value_id`.
        unsafe {
            match metacall_value_id(raw) {
                metacall_value_id::METACALL_NULL => ValueView::Null,
                metacall_value_id::METACALL_BOOL => {
                    ValueView::Bool(metacall_value_to_bool(raw) != 0)
                }
                metacall_value_id::METACALL_CHAR => {
                    ValueView::Char(metacall_value_to_char(raw) as i8)
                }
                metacall_value_id::METACALL_SHORT => ValueView::Short(metacall_value_to_short(raw)),
                metacall_value_id::METACALL_INT => ValueView::Int(metacall_value_to_int(raw)),
                metacall_value_id::METACALL_LONG => {
                    // widens `i32 -> i64` on Windows LLP64; no-op on Unix LP64.
                    #[allow(clippy::useless_conversion)]
                    let val = i64::from(metacall_value_to_long(raw));
                    ValueView::Long(val)
                }
                metacall_value_id::METACALL_FLOAT => ValueView::Float(metacall_value_to_float(raw)),
                metacall_value_id::METACALL_DOUBLE => {
                    ValueView::Double(metacall_value_to_double(raw))
                }
                metacall_value_id::METACALL_STRING => {
                    let size = metacall_value_size(raw);
                    let ptr = metacall_value_to_string(raw).cast::<u8>();
                    let bytes = if size == 0 || ptr.is_null() {
                        &[]
                    } else {
                        let raw_slice = slice::from_raw_parts(ptr, size);
                        // `metacall_value_create_string` appends a trailing NUL byte.
                        raw_slice.strip_suffix(&[0]).unwrap_or(raw_slice)
                    };
                    ValueView::String(StrRef::from_bytes(bytes))
                }
                metacall_value_id::METACALL_BUFFER => {
                    let size = metacall_value_size(raw);
                    let ptr = metacall_value_to_buffer(raw).cast::<u8>();
                    let bytes = if size == 0 || ptr.is_null() {
                        &[]
                    } else {
                        slice::from_raw_parts(ptr, size)
                    };
                    ValueView::Buffer(BytesRef(bytes))
                }
                metacall_value_id::METACALL_ARRAY => {
                    let count = metacall_value_count(raw);
                    let ptr = metacall_value_to_array(raw);
                    let items = if count == 0 || ptr.is_null() {
                        &[]
                    } else {
                        slice::from_raw_parts(ptr, count)
                    };
                    ValueView::Array(ArrayRef::from_raw_slice(items))
                }
                metacall_value_id::METACALL_MAP => {
                    let count = metacall_value_count(raw);
                    let ptr = metacall_value_to_map(raw);
                    let entries = if count == 0 || ptr.is_null() {
                        &[]
                    } else {
                        slice::from_raw_parts(ptr, count)
                    };
                    ValueView::Map(MapRef::from_raw_slice(entries))
                }
                metacall_value_id::METACALL_PTR => {
                    ValueView::Pointer(Pointer::new(metacall_value_to_ptr(raw)))
                }
                metacall_value_id::METACALL_FUTURE => {
                    ValueView::Future(FutureRef::from_checked_value(self))
                }
                metacall_value_id::METACALL_FUNCTION => {
                    ValueView::Function(FunctionRef::from_checked_value(self))
                }
                metacall_value_id::METACALL_CLASS => {
                    ValueView::Class(ClassRef::from_checked_value(self))
                }
                metacall_value_id::METACALL_OBJECT => {
                    ValueView::Object(ObjectRef::from_checked_value(self))
                }
                metacall_value_id::METACALL_EXCEPTION => {
                    ValueView::Exception(ExceptionRef::from_checked_value(self))
                }
                metacall_value_id::METACALL_THROWABLE => {
                    ValueView::Throwable(ThrowableRef::from_checked_value(self))
                }
                metacall_value_id::METACALL_TYPE => {
                    ValueView::Type(TypeRef::from_checked_value(self))
                }
                metacall_value_id::METACALL_TEMPLATE => {
                    ValueView::Template(TemplateRef::from_checked_value(self))
                }
                metacall_value_id::METACALL_SIZE | metacall_value_id::METACALL_INVALID => {
                    ValueView::Invalid
                }
            }
        }
    }

    /// deep-copies this value into an owned [`Value`] using `metacall_value_copy`.
    pub fn to_owned(self) -> Result<Value, ConversionError> {
        // SAFETY: `self.ptr` is a valid MetaCall value.
        let copy = unsafe { metacall_value_copy(self.ptr.as_ptr()) };
        Value::from_raw_with_runtime(copy, active_runtime_rc())
            .ok_or(ConversionError::AllocationFailed)
    }

    /// attempts to convert this borrowed value into `T`.
    pub fn try_as<T: FromValue<'a>>(self) -> Result<T, ConversionError> {
        T::from_value(self)
    }

    /// returns `true` when this value is `METACALL_NULL`.
    pub fn is_null(self) -> bool {
        self.kind() == Some(ValueType::Null)
    }

    /// borrows the string payload if this value is a valid UTF-8 `METACALL_STRING`.
    pub fn as_str(self) -> Option<&'a str> {
        match self.view() {
            ValueView::String(s) => s.as_str().ok(),
            _ => None,
        }
    }

    /// borrows the buffer slice if this value is `METACALL_BUFFER`.
    pub fn as_bytes(self) -> Option<&'a [u8]> {
        match self.view() {
            ValueView::Buffer(b) => Some(b.0),
            _ => None,
        }
    }

    /// returns the array view if this value is `METACALL_ARRAY`.
    pub fn as_array(self) -> Option<ArrayRef<'a>> {
        match self.view() {
            ValueView::Array(a) => Some(a),
            _ => None,
        }
    }

    /// returns the map view if this value is `METACALL_MAP`.
    pub fn as_map(self) -> Option<MapRef<'a>> {
        match self.view() {
            ValueView::Map(m) => Some(m),
            _ => None,
        }
    }

    /// looks up `key` if this value is a `METACALL_MAP`, returning `None` otherwise.
    pub fn get(self, key: &str) -> Option<ValueRef<'a>> {
        self.as_map()?.get(key)
    }

    /// indexes element `index` if this value is a `METACALL_ARRAY`, returning `None` otherwise.
    pub fn at(self, index: usize) -> Option<ValueRef<'a>> {
        self.as_array()?.get(index)
    }

    /// serializes this value using MetaCall's default serializer without cloning.
    pub fn serialize(self) -> Result<String, SerialError> {
        serialize_raw(self.ptr.as_ptr())
    }

    /// serializes this value using the named serializer plugin without cloning.
    pub fn serialize_with(self, serializer: &str) -> Result<String, SerialError> {
        serialize_raw_with(serializer, self.ptr.as_ptr())
    }
}

impl Debug for ValueRef<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        Debug::fmt(&self.view(), f)
    }
}

impl<'a> From<&'a Value> for ValueRef<'a> {
    fn from(value: &'a Value) -> Self {
        value.as_ref()
    }
}

/// owned RAII wrapper around a heap-allocated `metacall_value_t`.
///
/// holds an optional runtime reference so values created while a Rust [`MetaCall`](crate::MetaCall)
/// guard is active are always destroyed before `metacall_destroy()` runs. `!Send` and `!Sync`.
///
/// # Examples
///
/// ```compile_fail
/// fn assert_send<T: Send>() {}
/// assert_send::<metacall::Value>();
/// ```
pub struct Value {
    ptr: NonNull<metacall_value_t>,
    // field order matters: `Drop::drop` destroys `ptr` before `_runtime` drops.
    // FIXME: remove the `None` C-hosted path once `rs_loader` is refactored to pass an explicit
    // host runtime handle.
    _runtime: Option<Rc<RuntimeInner>>,
}

impl Value {
    /// creates a `METACALL_NULL` value.
    pub fn null() -> Result<Self, ConversionError> {
        ().into_value()
    }

    /// converts any [`IntoValue`] Rust value into an owned [`Value`].
    pub fn from_rust<T: IntoValue>(value: T) -> Result<Self, ConversionError> {
        value.into_value()
    }

    /// takes ownership of a raw MetaCall value pointer, attaching the active runtime if present.
    ///
    /// # Safety
    /// if non-null, `ptr` must be an owned `metacall_value_t` valid to pass to
    /// `metacall_value_destroy` once.
    pub unsafe fn from_raw_owned(ptr: *mut metacall_value_t) -> Option<Self> {
        Self::from_raw_with_runtime(ptr, active_runtime_rc())
    }

    pub(crate) fn from_raw_with_runtime(
        ptr: *mut metacall_value_t,
        runtime: Option<Rc<RuntimeInner>>,
    ) -> Option<Self> {
        NonNull::new(ptr).map(|ptr| Self {
            ptr,
            _runtime: runtime,
        })
    }

    /// consumes `self` and returns the raw `metacall_value_t` pointer without destroying it.
    pub fn into_raw(self) -> *mut metacall_value_t {
        let this = ManuallyDrop::new(self);
        // drop the runtime refcount cleanly without destroying the C value.
        // SAFETY: `this` will not be dropped again and `_runtime` is read once.
        let runtime = unsafe { std::ptr::read(&this._runtime) };
        drop(runtime);
        this.ptr.as_ptr()
    }

    /// borrows the underlying raw pointer without transferring ownership.
    pub fn as_raw(&self) -> *mut metacall_value_t {
        self.ptr.as_ptr()
    }

    /// borrows this value as a zero-cost [`ValueRef`].
    pub fn as_ref(&self) -> ValueRef<'_> {
        ValueRef {
            ptr: self.ptr,
            _lifetime: PhantomData,
        }
    }

    pub fn kind(&self) -> Option<ValueType> {
        self.as_ref().kind()
    }

    /// returns the human-readable C type name reported by MetaCall.
    pub fn type_name(&self) -> &str {
        self.as_ref().type_name()
    }

    pub fn view(&self) -> ValueView<'_> {
        self.as_ref().view()
    }

    pub fn is_null(&self) -> bool {
        self.as_ref().is_null()
    }

    /// borrows the string payload if this value is a valid UTF-8 `METACALL_STRING`.
    pub fn as_str(&self) -> Option<&str> {
        self.as_ref().as_str()
    }

    /// borrows the buffer slice if this value is `METACALL_BUFFER`.
    pub fn as_bytes(&self) -> Option<&[u8]> {
        self.as_ref().as_bytes()
    }

    /// returns the array view if this value is `METACALL_ARRAY`.
    pub fn as_array(&self) -> Option<ArrayRef<'_>> {
        self.as_ref().as_array()
    }

    /// returns the map view if this value is `METACALL_MAP`.
    pub fn as_map(&self) -> Option<MapRef<'_>> {
        self.as_ref().as_map()
    }

    pub fn get(&self, key: &str) -> Option<ValueRef<'_>> {
        self.as_ref().get(key)
    }

    pub fn at(&self, index: usize) -> Option<ValueRef<'_>> {
        self.as_ref().at(index)
    }

    /// borrows and converts this value into `T`.
    pub fn try_as<'a, T: FromValue<'a>>(&'a self) -> Result<T, ConversionError> {
        T::from_value(self.as_ref())
    }

    /// consumes this value and converts it into an owned `T`, avoiding copies for handle types.
    pub fn into_rust<T: FromValueOwned>(self) -> Result<T, ConversionError> {
        T::from_value_owned(self)
    }

    /// fallible deep copy via `metacall_value_copy`.
    pub fn try_clone(&self) -> Result<Self, ConversionError> {
        // SAFETY: `self.ptr` is owned and valid.
        let copy = unsafe { metacall_value_copy(self.ptr.as_ptr()) };
        Self::from_raw_with_runtime(copy, self._runtime.clone())
            .ok_or(ConversionError::AllocationFailed)
    }

    /// serializes this value using MetaCall's default serializer without cloning.
    pub fn serialize(&self) -> Result<String, SerialError> {
        self.as_ref().serialize()
    }

    /// serializes this value using the named serializer plugin without cloning.
    pub fn serialize_with(&self, serializer: &str) -> Result<String, SerialError> {
        self.as_ref().serialize_with(serializer)
    }

    pub(crate) fn runtime_rc(&self) -> Option<Rc<RuntimeInner>> {
        self._runtime.clone()
    }
}

impl Clone for Value {
    fn clone(&self) -> Self {
        self.try_clone()
            .expect("metacall_value_copy failed to allocate")
    }
}

impl Debug for Value {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        Debug::fmt(&self.view(), f)
    }
}

impl Drop for Value {
    fn drop(&mut self) {
        // SAFETY: `self.ptr` is uniquely owned and destroyed before `_runtime` drops.
        unsafe { metacall_value_destroy(self.ptr.as_ptr()) };
    }
}
