//! conversions between Rust types and MetaCall values (`IntoValue`, `FromValue`, `FromValueOwned`).

use crate::{
    error::ConversionError,
    ffi::with_cstr_len,
    runtime::active_runtime_rc,
    types::{
        Class, ClassRef, Exception, ExceptionRef, Function, FunctionRef, Future, FutureRef, Object,
        ObjectRef, Pointer, Template, TemplateRef, Throwable, ThrowableRef, Type, TypeRef,
    },
    value::{ArrayRef, Bytes, BytesRef, MapRef, StrRef, Value, ValueRef, ValueType, ValueView},
};
use metacall_sys::{
    metacall_value_copy, metacall_value_create_array, metacall_value_create_bool,
    metacall_value_create_buffer, metacall_value_create_char, metacall_value_create_double,
    metacall_value_create_float, metacall_value_create_int, metacall_value_create_long,
    metacall_value_create_map, metacall_value_create_null, metacall_value_create_ptr,
    metacall_value_create_short, metacall_value_create_string, metacall_value_destroy,
    metacall_value_t,
};
use std::{
    borrow::Cow,
    collections::{BTreeMap, HashMap},
    ffi::{c_char, c_int, c_long, c_short, CStr, CString},
    hash::{BuildHasher, Hash},
    ptr,
};

/// converts a Rust value into a MetaCall [`Value`].
pub trait IntoValue: Sized {
    /// allocates a raw `metacall_value_t` owned by the caller.
    ///
    /// used directly by [`IntoArgs`](crate::IntoArgs) and container builders to avoid per-arg
    /// `Rc<RuntimeInner>` clones.
    fn into_raw_value(self) -> Result<*mut metacall_value_t, ConversionError>;

    /// converts `self` into an owned [`Value`] bound to the active runtime if initialized.
    fn into_value(self) -> Result<Value, ConversionError> {
        let raw = self.into_raw_value()?;
        Value::from_raw_with_runtime(raw, active_runtime_rc())
            .ok_or(ConversionError::AllocationFailed)
    }
}

/// extracts `Self` from a borrowed [`ValueRef`].
///
/// implemented for both zero-copy borrowed views (`&'a str`, `StrRef<'a>`, `BytesRef<'a>`,
/// `ArrayRef<'a>`, `MapRef<'a>`, `*Ref<'a>`) and owned types.
pub trait FromValue<'a>: Sized {
    fn from_value(value: ValueRef<'a>) -> Result<Self, ConversionError>;
}

/// extracts an owned Rust value from an owned MetaCall [`Value`].
///
/// required by [`MetaCall::call`](crate::MetaCall::call), [`Handle::call`](crate::Handle::call),
/// and [`deserialize`](crate::deserialize) so borrowed types like `&str` are rejected at compile
/// time, while handle types (`Value`, `Function`, `Class`, `Object`, `Exception`, `Throwable`,
/// `Future`, `Type`, `Template`) move ownership with zero `metacall_value_copy` calls.
///
/// # Examples
///
/// borrowed return types are rejected at compile time:
///
/// ```compile_fail
/// fn test(mc: &metacall::MetaCall) {
///     let _s: &str = mc.call("greet", ()).unwrap();
/// }
/// ```
pub trait FromValueOwned: Sized {
    /// when `false` (default), typed calls intercept `METACALL_THROWABLE` returns into
    /// `CallError::Thrown`. types that represent throwables explicitly (`Value`, `Throwable`,
    /// `Result<T, Throwable>`, and `Option<T>` when `T::ACCEPTS_THROWABLE`) set this to `true`.
    const ACCEPTS_THROWABLE: bool = false;

    fn from_value_owned(value: Value) -> Result<Self, ConversionError>;
}

fn check_alloc(ptr: *mut metacall_value_t) -> Result<*mut metacall_value_t, ConversionError> {
    if ptr.is_null() {
        Err(ConversionError::AllocationFailed)
    } else {
        Ok(ptr)
    }
}

/// drop guard for a vec of raw `metacall_value_t` pointers being assembled into an array or map.
struct RawVecGuard {
    ptrs: Vec<*mut metacall_value_t>,
}

impl RawVecGuard {
    fn with_capacity(cap: usize) -> Self {
        Self {
            ptrs: Vec::with_capacity(cap),
        }
    }

    fn push(&mut self, ptr: *mut metacall_value_t) {
        self.ptrs.push(ptr);
    }

    fn as_slice(&self) -> &[*mut metacall_value_t] {
        &self.ptrs
    }

    /// disarms the guard once ownership of every element has been transferred to C.
    fn disarm(mut self) {
        self.ptrs.clear();
    }
}

impl Drop for RawVecGuard {
    fn drop(&mut self) {
        for ptr in self.ptrs.drain(..) {
            if !ptr.is_null() {
                // SAFETY: each pushed pointer is uniquely owned until transferred to C.
                unsafe { metacall_value_destroy(ptr) };
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Single-table numeric extraction
// ---------------------------------------------------------------------------

enum Num {
    Int(i64),
    Float(f64),
}

impl ValueView<'_> {
    fn as_num(self) -> Option<Num> {
        match self {
            Self::Char(v) => Some(Num::Int(i64::from(v))),
            Self::Short(v) => Some(Num::Int(i64::from(v))),
            Self::Int(v) => Some(Num::Int(i64::from(v))),
            Self::Long(v) => Some(Num::Int(v)),
            Self::Float(v) => Some(Num::Float(f64::from(v))),
            Self::Double(v) => Some(Num::Float(v)),
            _ => None,
        }
    }
}

// exact IEEE-754 f64 boundaries for integer ranges:
// `i64::MAX as f64` rounds up to `2^63`, so `f < TWO_POW_63` prevents saturation bugs.
const NEG_TWO_POW_63: f64 = -9_223_372_036_854_775_808.0; // -2^63 (exact in f64)
const TWO_POW_63: f64 = 9_223_372_036_854_775_808.0; // +2^63 (exact in f64)
const TWO_POW_64: f64 = 18_446_744_073_709_551_616.0; // +2^64 (exact in f64)

fn extract_signed<T>(value: ValueRef<'_>, target: &'static str) -> Result<T, ConversionError>
where
    T: TryFrom<i64>,
{
    let view = value.view();
    let Some(num) = view.as_num() else {
        return Err(ConversionError::TypeMismatch {
            expected: target,
            actual: view.value_type(),
        });
    };

    let int_val = match num {
        Num::Int(n) => n,
        Num::Float(f) => {
            if !f.is_finite() || f.fract() != 0.0 {
                return Err(ConversionError::NotAnInteger { target, value: f });
            }
            if !(NEG_TWO_POW_63..TWO_POW_63).contains(&f) {
                return Err(ConversionError::IntOverflow {
                    target,
                    value: f.to_string(),
                });
            }
            f as i64
        }
    };

    T::try_from(int_val).map_err(|_| ConversionError::IntOverflow {
        target,
        value: int_val.to_string(),
    })
}

fn extract_unsigned<T>(value: ValueRef<'_>, target: &'static str) -> Result<T, ConversionError>
where
    T: TryFrom<u64>,
{
    let view = value.view();
    let Some(num) = view.as_num() else {
        return Err(ConversionError::TypeMismatch {
            expected: target,
            actual: view.value_type(),
        });
    };

    let uint_val = match num {
        Num::Int(n) => u64::try_from(n).map_err(|_| ConversionError::IntOverflow {
            target,
            value: n.to_string(),
        })?,
        Num::Float(f) => {
            if !f.is_finite() || f.fract() != 0.0 {
                return Err(ConversionError::NotAnInteger { target, value: f });
            }
            if !(0.0..TWO_POW_64).contains(&f) {
                return Err(ConversionError::IntOverflow {
                    target,
                    value: f.to_string(),
                });
            }
            f as u64
        }
    };

    T::try_from(uint_val).map_err(|_| ConversionError::IntOverflow {
        target,
        value: uint_val.to_string(),
    })
}

fn extract_float(value: ValueRef<'_>, target: &'static str) -> Result<f64, ConversionError> {
    let view = value.view();
    match view.as_num() {
        Some(Num::Float(f)) => Ok(f),
        // pragmatic interop: JS/Python whole numbers may arrive as Int/Long when caller asks for
        // float. note that `|n| > 2^53` rounds to the nearest representable IEEE-754 float.
        Some(Num::Int(n)) => Ok(n as f64),
        None => Err(ConversionError::TypeMismatch {
            expected: target,
            actual: view.value_type(),
        }),
    }
}

// ---------------------------------------------------------------------------
// IntoValue + FromValue + FromValueOwned for primitives
// ---------------------------------------------------------------------------

impl IntoValue for () {
    fn into_raw_value(self) -> Result<*mut metacall_value_t, ConversionError> {
        // SAFETY: `metacall_value_create_null` allocates a METACALL_NULL value.
        check_alloc(unsafe { metacall_value_create_null() })
    }
}

/// strictly requires `METACALL_NULL` so `Option<()>` and return-type checks stay unambiguous.
/// if you want to call a foreign procedure for side effects and discard a non-null return value,
/// use `call_raw` instead.
impl FromValue<'_> for () {
    fn from_value(value: ValueRef<'_>) -> Result<Self, ConversionError> {
        match value.view() {
            ValueView::Null => Ok(()),
            other => Err(ConversionError::TypeMismatch {
                expected: "null",
                actual: other.value_type(),
            }),
        }
    }
}

impl FromValueOwned for () {
    fn from_value_owned(value: Value) -> Result<Self, ConversionError> {
        Self::from_value(value.as_ref())
    }
}

impl IntoValue for bool {
    fn into_raw_value(self) -> Result<*mut metacall_value_t, ConversionError> {
        check_alloc(unsafe { metacall_value_create_bool(u8::from(self)) })
    }
}

impl FromValue<'_> for bool {
    fn from_value(value: ValueRef<'_>) -> Result<Self, ConversionError> {
        match value.view() {
            ValueView::Bool(b) => Ok(b),
            other => Err(ConversionError::TypeMismatch {
                expected: "bool",
                actual: other.value_type(),
            }),
        }
    }
}

impl FromValueOwned for bool {
    fn from_value_owned(value: Value) -> Result<Self, ConversionError> {
        Self::from_value(value.as_ref())
    }
}

impl IntoValue for char {
    fn into_raw_value(self) -> Result<*mut metacall_value_t, ConversionError> {
        if !self.is_ascii() {
            return Err(ConversionError::InvalidChar(self));
        }
        check_alloc(unsafe { metacall_value_create_char(self as u8 as c_char) })
    }
}

impl FromValue<'_> for char {
    fn from_value(value: ValueRef<'_>) -> Result<Self, ConversionError> {
        match value.view() {
            ValueView::Char(c) => {
                let byte = c as u8;
                if byte.is_ascii() {
                    Ok(char::from(byte))
                } else {
                    Err(ConversionError::IntOverflow {
                        target: "ASCII char",
                        value: c.to_string(),
                    })
                }
            }
            other => Err(ConversionError::TypeMismatch {
                expected: "char",
                actual: other.value_type(),
            }),
        }
    }
}

impl FromValueOwned for char {
    fn from_value_owned(value: Value) -> Result<Self, ConversionError> {
        Self::from_value(value.as_ref())
    }
}

impl IntoValue for i8 {
    fn into_raw_value(self) -> Result<*mut metacall_value_t, ConversionError> {
        check_alloc(unsafe { metacall_value_create_char(self as c_char) })
    }
}

impl IntoValue for i16 {
    fn into_raw_value(self) -> Result<*mut metacall_value_t, ConversionError> {
        check_alloc(unsafe { metacall_value_create_short(self as c_short) })
    }
}

impl IntoValue for i32 {
    fn into_raw_value(self) -> Result<*mut metacall_value_t, ConversionError> {
        check_alloc(unsafe { metacall_value_create_int(self as c_int) })
    }
}

impl IntoValue for i64 {
    fn into_raw_value(self) -> Result<*mut metacall_value_t, ConversionError> {
        let long = c_long::try_from(self).map_err(|_| ConversionError::IntOverflow {
            target: "c_long",
            value: self.to_string(),
        })?;
        check_alloc(unsafe { metacall_value_create_long(long) })
    }
}

impl IntoValue for isize {
    fn into_raw_value(self) -> Result<*mut metacall_value_t, ConversionError> {
        let long = c_long::try_from(self).map_err(|_| ConversionError::IntOverflow {
            target: "c_long",
            value: self.to_string(),
        })?;
        check_alloc(unsafe { metacall_value_create_long(long) })
    }
}

impl IntoValue for u8 {
    fn into_raw_value(self) -> Result<*mut metacall_value_t, ConversionError> {
        // use short so 128..=255 never wraps negative on signed-char platforms.
        check_alloc(unsafe { metacall_value_create_short(c_short::from(self)) })
    }
}

impl IntoValue for u16 {
    fn into_raw_value(self) -> Result<*mut metacall_value_t, ConversionError> {
        check_alloc(unsafe { metacall_value_create_int(c_int::from(self)) })
    }
}

impl IntoValue for u32 {
    fn into_raw_value(self) -> Result<*mut metacall_value_t, ConversionError> {
        // fallible on Windows LLP64 (`c_long` is `i32`), infallible on Unix LP64 (`i64`).
        #[allow(clippy::unnecessary_fallible_conversions)]
        let long = c_long::try_from(self).map_err(|_| ConversionError::IntOverflow {
            target: "c_long",
            value: self.to_string(),
        })?;
        check_alloc(unsafe { metacall_value_create_long(long) })
    }
}

impl IntoValue for u64 {
    fn into_raw_value(self) -> Result<*mut metacall_value_t, ConversionError> {
        let long = c_long::try_from(self).map_err(|_| ConversionError::IntOverflow {
            target: "c_long",
            value: self.to_string(),
        })?;
        check_alloc(unsafe { metacall_value_create_long(long) })
    }
}

impl IntoValue for usize {
    fn into_raw_value(self) -> Result<*mut metacall_value_t, ConversionError> {
        let long = c_long::try_from(self).map_err(|_| ConversionError::IntOverflow {
            target: "c_long",
            value: self.to_string(),
        })?;
        check_alloc(unsafe { metacall_value_create_long(long) })
    }
}

macro_rules! impl_signed_from_value {
    ($($ty:ty),* $(,)?) => {
        $(
            impl FromValue<'_> for $ty {
                fn from_value(value: ValueRef<'_>) -> Result<Self, ConversionError> {
                    extract_signed(value, stringify!($ty))
                }
            }

            impl FromValueOwned for $ty {
                fn from_value_owned(value: Value) -> Result<Self, ConversionError> {
                    Self::from_value(value.as_ref())
                }
            }
        )*
    };
}

macro_rules! impl_unsigned_from_value {
    ($($ty:ty),* $(,)?) => {
        $(
            impl FromValue<'_> for $ty {
                fn from_value(value: ValueRef<'_>) -> Result<Self, ConversionError> {
                    extract_unsigned(value, stringify!($ty))
                }
            }

            impl FromValueOwned for $ty {
                fn from_value_owned(value: Value) -> Result<Self, ConversionError> {
                    Self::from_value(value.as_ref())
                }
            }
        )*
    };
}

impl_signed_from_value!(i8, i16, i32, i64, isize);
impl_unsigned_from_value!(u8, u16, u32, u64, usize);

impl IntoValue for f32 {
    fn into_raw_value(self) -> Result<*mut metacall_value_t, ConversionError> {
        check_alloc(unsafe { metacall_value_create_float(self) })
    }
}

/// converts MetaCall numeric values into `f32` using standard IEEE-754 narrowing semantics
/// (values outside `f32` range become `±infinity`, subnormals flush toward `0.0`).
impl FromValue<'_> for f32 {
    fn from_value(value: ValueRef<'_>) -> Result<Self, ConversionError> {
        Ok(extract_float(value, "f32")? as f32)
    }
}

impl FromValueOwned for f32 {
    fn from_value_owned(value: Value) -> Result<Self, ConversionError> {
        Self::from_value(value.as_ref())
    }
}

impl IntoValue for f64 {
    fn into_raw_value(self) -> Result<*mut metacall_value_t, ConversionError> {
        check_alloc(unsafe { metacall_value_create_double(self) })
    }
}

impl FromValue<'_> for f64 {
    fn from_value(value: ValueRef<'_>) -> Result<Self, ConversionError> {
        extract_float(value, "f64")
    }
}

impl FromValueOwned for f64 {
    fn from_value_owned(value: Value) -> Result<Self, ConversionError> {
        Self::from_value(value.as_ref())
    }
}

// ---------------------------------------------------------------------------
// Strings and Buffers
// ---------------------------------------------------------------------------

impl IntoValue for &str {
    fn into_raw_value(self) -> Result<*mut metacall_value_t, ConversionError> {
        // `metacall_value_create_string` reads `length + 1` bytes including trailing NUL.
        let raw = with_cstr_len(self, |ptr, len| unsafe {
            metacall_value_create_string(ptr, len)
        })?;
        check_alloc(raw)
    }
}

impl IntoValue for String {
    fn into_raw_value(self) -> Result<*mut metacall_value_t, ConversionError> {
        self.as_str().into_raw_value()
    }
}

impl IntoValue for &String {
    fn into_raw_value(self) -> Result<*mut metacall_value_t, ConversionError> {
        self.as_str().into_raw_value()
    }
}

impl IntoValue for Cow<'_, str> {
    fn into_raw_value(self) -> Result<*mut metacall_value_t, ConversionError> {
        self.as_ref().into_raw_value()
    }
}

impl IntoValue for &CStr {
    fn into_raw_value(self) -> Result<*mut metacall_value_t, ConversionError> {
        let len = self.to_bytes().len();
        // SAFETY: `CStr` is guaranteed NUL-terminated at `len`.
        check_alloc(unsafe { metacall_value_create_string(self.as_ptr(), len) })
    }
}

impl IntoValue for CString {
    fn into_raw_value(self) -> Result<*mut metacall_value_t, ConversionError> {
        self.as_c_str().into_raw_value()
    }
}

impl<'a> FromValue<'a> for StrRef<'a> {
    fn from_value(value: ValueRef<'a>) -> Result<Self, ConversionError> {
        match value.view() {
            ValueView::String(s) => Ok(s),
            other => Err(ConversionError::TypeMismatch {
                expected: "string",
                actual: other.value_type(),
            }),
        }
    }
}

impl<'a> FromValue<'a> for &'a str {
    fn from_value(value: ValueRef<'a>) -> Result<Self, ConversionError> {
        Ok(StrRef::from_value(value)?.as_str()?)
    }
}

impl FromValue<'_> for String {
    fn from_value(value: ValueRef<'_>) -> Result<Self, ConversionError> {
        Ok(StrRef::from_value(value)?.as_str()?.to_owned())
    }
}

impl FromValueOwned for String {
    fn from_value_owned(value: Value) -> Result<Self, ConversionError> {
        Self::from_value(value.as_ref())
    }
}

impl IntoValue for BytesRef<'_> {
    fn into_raw_value(self) -> Result<*mut metacall_value_t, ConversionError> {
        let ptr = if self.0.is_empty() {
            ptr::null()
        } else {
            self.0.as_ptr().cast()
        };
        check_alloc(unsafe { metacall_value_create_buffer(ptr, self.0.len()) })
    }
}

impl IntoValue for Bytes {
    fn into_raw_value(self) -> Result<*mut metacall_value_t, ConversionError> {
        BytesRef(&self.0).into_raw_value()
    }
}

impl IntoValue for &Bytes {
    fn into_raw_value(self) -> Result<*mut metacall_value_t, ConversionError> {
        BytesRef(&self.0).into_raw_value()
    }
}

impl<'a> FromValue<'a> for BytesRef<'a> {
    fn from_value(value: ValueRef<'a>) -> Result<Self, ConversionError> {
        match value.view() {
            ValueView::Buffer(b) => Ok(b),
            other => Err(ConversionError::TypeMismatch {
                expected: "buffer",
                actual: other.value_type(),
            }),
        }
    }
}

impl FromValue<'_> for Bytes {
    fn from_value(value: ValueRef<'_>) -> Result<Self, ConversionError> {
        Ok(Bytes(BytesRef::from_value(value)?.0.to_vec()))
    }
}

impl FromValueOwned for Bytes {
    fn from_value_owned(value: Value) -> Result<Self, ConversionError> {
        Self::from_value(value.as_ref())
    }
}

// ---------------------------------------------------------------------------
// Arrays and Maps
// ---------------------------------------------------------------------------

fn build_array<T: IntoValue>(
    iter: impl IntoIterator<Item = T>,
    cap_hint: usize,
) -> Result<*mut metacall_value_t, ConversionError> {
    let mut guard = RawVecGuard::with_capacity(cap_hint);
    for item in iter {
        guard.push(item.into_raw_value()?);
    }

    let slice = guard.as_slice();
    let ptr = if slice.is_empty() {
        ptr::null()
    } else {
        slice.as_ptr()
    };
    // SAFETY: `metacall_value_create_array` copies the pointer array and takes ownership of the
    // elements if it returns non-null.
    let arr = check_alloc(unsafe { metacall_value_create_array(ptr, slice.len()) })?;
    guard.disarm();
    Ok(arr)
}

/// drop guard for a single raw value pointer until transferred to a container.
struct SingleRawGuard(*mut metacall_value_t);

impl SingleRawGuard {
    fn disarm(self) -> *mut metacall_value_t {
        let ptr = self.0;
        std::mem::forget(self);
        ptr
    }
}

impl Drop for SingleRawGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: uniquely owned until disarmed.
            unsafe { metacall_value_destroy(self.0) };
        }
    }
}

fn build_map<K: IntoValue, V: IntoValue>(
    iter: impl IntoIterator<Item = (K, V)>,
    cap_hint: usize,
) -> Result<*mut metacall_value_t, ConversionError> {
    let mut tuples = RawVecGuard::with_capacity(cap_hint);
    for (k, v) in iter {
        // guards guarantee `k` and `v` are destroyed even if conversion or C panics/errors.
        let k_guard = SingleRawGuard(k.into_raw_value()?);
        let v_guard = SingleRawGuard(v.into_raw_value()?);
        let pair = [k_guard.0, v_guard.0];
        // SAFETY: `metacall_value_create_array` takes ownership of `[k, v]` on success.
        let tuple = check_alloc(unsafe { metacall_value_create_array(pair.as_ptr(), 2) })?;
        k_guard.disarm();
        v_guard.disarm();
        tuples.push(tuple);
    }

    let slice = tuples.as_slice();
    let ptr = if slice.is_empty() {
        ptr::null()
    } else {
        slice.as_ptr()
    };
    // SAFETY: `metacall_value_create_map` takes ownership of the tuple pointers on success.
    let map = check_alloc(unsafe { metacall_value_create_map(ptr, slice.len()) })?;
    tuples.disarm();
    Ok(map)
}

impl<T: IntoValue> IntoValue for Vec<T> {
    fn into_raw_value(self) -> Result<*mut metacall_value_t, ConversionError> {
        let len = self.len();
        build_array(self, len)
    }
}

impl<T: IntoValue + Clone> IntoValue for &[T] {
    fn into_raw_value(self) -> Result<*mut metacall_value_t, ConversionError> {
        build_array(self.iter().cloned(), self.len())
    }
}

impl<T: IntoValue + Clone> IntoValue for &Vec<T> {
    fn into_raw_value(self) -> Result<*mut metacall_value_t, ConversionError> {
        self.as_slice().into_raw_value()
    }
}

impl<T: IntoValue, const N: usize> IntoValue for [T; N] {
    fn into_raw_value(self) -> Result<*mut metacall_value_t, ConversionError> {
        build_array(self, N)
    }
}

impl<'a> FromValue<'a> for ArrayRef<'a> {
    fn from_value(value: ValueRef<'a>) -> Result<Self, ConversionError> {
        match value.view() {
            ValueView::Array(a) => Ok(a),
            other => Err(ConversionError::TypeMismatch {
                expected: "array",
                actual: other.value_type(),
            }),
        }
    }
}

impl<'a, T: FromValue<'a>> FromValue<'a> for Vec<T> {
    fn from_value(value: ValueRef<'a>) -> Result<Self, ConversionError> {
        let arr = ArrayRef::from_value(value)?;
        let mut out = Vec::with_capacity(arr.len());
        for item in arr.iter() {
            out.push(T::from_value(item)?);
        }
        Ok(out)
    }
}

impl<T: for<'a> FromValue<'a>> FromValueOwned for Vec<T> {
    fn from_value_owned(value: Value) -> Result<Self, ConversionError> {
        Self::from_value(value.as_ref())
    }
}

impl<K: IntoValue, V: IntoValue, S> IntoValue for HashMap<K, V, S> {
    fn into_raw_value(self) -> Result<*mut metacall_value_t, ConversionError> {
        let len = self.len();
        build_map(self, len)
    }
}

impl<K: IntoValue + Clone, V: IntoValue + Clone, S> IntoValue for &HashMap<K, V, S> {
    fn into_raw_value(self) -> Result<*mut metacall_value_t, ConversionError> {
        build_map(self.iter().map(|(k, v)| (k.clone(), v.clone())), self.len())
    }
}

impl<K: IntoValue, V: IntoValue> IntoValue for BTreeMap<K, V> {
    fn into_raw_value(self) -> Result<*mut metacall_value_t, ConversionError> {
        let len = self.len();
        build_map(self, len)
    }
}

impl<K: IntoValue + Clone, V: IntoValue + Clone> IntoValue for &BTreeMap<K, V> {
    fn into_raw_value(self) -> Result<*mut metacall_value_t, ConversionError> {
        build_map(self.iter().map(|(k, v)| (k.clone(), v.clone())), self.len())
    }
}

impl<'a> FromValue<'a> for MapRef<'a> {
    fn from_value(value: ValueRef<'a>) -> Result<Self, ConversionError> {
        match value.view() {
            ValueView::Map(m) => Ok(m),
            other => Err(ConversionError::TypeMismatch {
                expected: "map",
                actual: other.value_type(),
            }),
        }
    }
}

impl<'a, K, V, S> FromValue<'a> for HashMap<K, V, S>
where
    K: FromValue<'a> + Eq + Hash,
    V: FromValue<'a>,
    S: BuildHasher + Default,
{
    fn from_value(value: ValueRef<'a>) -> Result<Self, ConversionError> {
        let map = MapRef::from_value(value)?;
        let mut out = HashMap::with_capacity_and_hasher(map.len(), S::default());
        for entry in map.try_iter() {
            let (k, v) = entry?;
            out.insert(K::from_value(k)?, V::from_value(v)?);
        }
        Ok(out)
    }
}

impl<K, V, S> FromValueOwned for HashMap<K, V, S>
where
    K: for<'a> FromValue<'a> + Eq + Hash,
    V: for<'a> FromValue<'a>,
    S: BuildHasher + Default,
{
    fn from_value_owned(value: Value) -> Result<Self, ConversionError> {
        Self::from_value(value.as_ref())
    }
}

impl<'a, K, V> FromValue<'a> for BTreeMap<K, V>
where
    K: FromValue<'a> + Ord,
    V: FromValue<'a>,
{
    fn from_value(value: ValueRef<'a>) -> Result<Self, ConversionError> {
        let map = MapRef::from_value(value)?;
        let mut out = BTreeMap::new();
        for entry in map.try_iter() {
            let (k, v) = entry?;
            out.insert(K::from_value(k)?, V::from_value(v)?);
        }
        Ok(out)
    }
}

impl<K, V> FromValueOwned for BTreeMap<K, V>
where
    K: for<'a> FromValue<'a> + Ord,
    V: for<'a> FromValue<'a>,
{
    fn from_value_owned(value: Value) -> Result<Self, ConversionError> {
        Self::from_value(value.as_ref())
    }
}

// ---------------------------------------------------------------------------
// Option<T> and Result<T, Throwable>
// ---------------------------------------------------------------------------

impl<T: IntoValue> IntoValue for Option<T> {
    fn into_raw_value(self) -> Result<*mut metacall_value_t, ConversionError> {
        match self {
            Some(v) => v.into_raw_value(),
            None => ().into_raw_value(),
        }
    }
}

impl<'a, T: FromValue<'a>> FromValue<'a> for Option<T> {
    fn from_value(value: ValueRef<'a>) -> Result<Self, ConversionError> {
        if value.is_null() {
            Ok(None)
        } else {
            T::from_value(value).map(Some)
        }
    }
}

impl<T: FromValueOwned> FromValueOwned for Option<T> {
    const ACCEPTS_THROWABLE: bool = T::ACCEPTS_THROWABLE;

    fn from_value_owned(value: Value) -> Result<Self, ConversionError> {
        if value.is_null() {
            Ok(None)
        } else {
            T::from_value_owned(value).map(Some)
        }
    }
}

impl<'a, T: FromValue<'a>> FromValue<'a> for Result<T, Throwable> {
    fn from_value(value: ValueRef<'a>) -> Result<Self, ConversionError> {
        if value.kind() == Some(ValueType::Throwable) {
            Ok(Err(Throwable::from_checked_value(value.to_owned()?)))
        } else {
            Ok(Ok(T::from_value(value)?))
        }
    }
}

impl<T: FromValueOwned> FromValueOwned for Result<T, Throwable> {
    const ACCEPTS_THROWABLE: bool = true;

    fn from_value_owned(value: Value) -> Result<Self, ConversionError> {
        if value.kind() == Some(ValueType::Throwable) {
            Ok(Err(Throwable::from_checked_value(value)))
        } else {
            Ok(Ok(T::from_value_owned(value)?))
        }
    }
}

// ---------------------------------------------------------------------------
// Value, ValueRef, ValueView, Pointer, and reflection wrappers
// ---------------------------------------------------------------------------

impl IntoValue for Value {
    fn into_raw_value(self) -> Result<*mut metacall_value_t, ConversionError> {
        Ok(self.into_raw())
    }

    fn into_value(self) -> Result<Value, ConversionError> {
        Ok(self)
    }
}

impl IntoValue for &Value {
    fn into_raw_value(self) -> Result<*mut metacall_value_t, ConversionError> {
        self.as_ref().into_raw_value()
    }
}

impl IntoValue for ValueRef<'_> {
    fn into_raw_value(self) -> Result<*mut metacall_value_t, ConversionError> {
        check_alloc(unsafe { metacall_value_copy(self.as_raw()) })
    }
}

impl<'a> FromValue<'a> for ValueRef<'a> {
    fn from_value(value: ValueRef<'a>) -> Result<Self, ConversionError> {
        Ok(value)
    }
}

impl<'a> FromValue<'a> for ValueView<'a> {
    fn from_value(value: ValueRef<'a>) -> Result<Self, ConversionError> {
        Ok(value.view())
    }
}

impl FromValue<'_> for Value {
    fn from_value(value: ValueRef<'_>) -> Result<Self, ConversionError> {
        value.to_owned()
    }
}

impl FromValueOwned for Value {
    const ACCEPTS_THROWABLE: bool = true;

    fn from_value_owned(value: Value) -> Result<Self, ConversionError> {
        Ok(value)
    }
}

impl IntoValue for Pointer {
    fn into_raw_value(self) -> Result<*mut metacall_value_t, ConversionError> {
        check_alloc(unsafe { metacall_value_create_ptr(self.as_ptr().cast_const()) })
    }
}

impl FromValue<'_> for Pointer {
    fn from_value(value: ValueRef<'_>) -> Result<Self, ConversionError> {
        match value.view() {
            ValueView::Pointer(p) => Ok(p),
            other => Err(ConversionError::TypeMismatch {
                expected: "pointer",
                actual: other.value_type(),
            }),
        }
    }
}

impl FromValueOwned for Pointer {
    fn from_value_owned(value: Value) -> Result<Self, ConversionError> {
        Self::from_value(value.as_ref())
    }
}

macro_rules! impl_ref_handle_conversions {
    ($owned:ident, $borrowed:ident, $variant:ident, $name:literal, $accepts_throwable:expr) => {
        impl IntoValue for $owned {
            fn into_raw_value(self) -> Result<*mut metacall_value_t, ConversionError> {
                Ok(self.into_value().into_raw())
            }

            fn into_value(self) -> Result<Value, ConversionError> {
                Ok(self.into_value())
            }
        }

        impl IntoValue for &$owned {
            fn into_raw_value(self) -> Result<*mut metacall_value_t, ConversionError> {
                self.as_value_ref().into_raw_value()
            }
        }

        impl<'a> FromValue<'a> for $borrowed<'a> {
            fn from_value(value: ValueRef<'a>) -> Result<Self, ConversionError> {
                match value.view() {
                    ValueView::$variant(r) => Ok(r),
                    other => Err(ConversionError::TypeMismatch {
                        expected: $name,
                        actual: other.value_type(),
                    }),
                }
            }
        }

        impl FromValue<'_> for $owned {
            fn from_value(value: ValueRef<'_>) -> Result<Self, ConversionError> {
                if value.kind() == Some(ValueType::$variant) {
                    Ok($owned::from_checked_value(value.to_owned()?))
                } else {
                    Err(ConversionError::TypeMismatch {
                        expected: $name,
                        actual: value.kind(),
                    })
                }
            }
        }

        impl FromValueOwned for $owned {
            const ACCEPTS_THROWABLE: bool = $accepts_throwable;

            fn from_value_owned(value: Value) -> Result<Self, ConversionError> {
                if value.kind() == Some(ValueType::$variant) {
                    Ok($owned::from_checked_value(value))
                } else {
                    Err(ConversionError::TypeMismatch {
                        expected: $name,
                        actual: value.kind(),
                    })
                }
            }
        }
    };
}

impl_ref_handle_conversions!(Function, FunctionRef, Function, "function", false);
impl_ref_handle_conversions!(Class, ClassRef, Class, "class", false);
impl_ref_handle_conversions!(Object, ObjectRef, Object, "object", false);
impl_ref_handle_conversions!(Exception, ExceptionRef, Exception, "exception", false);
impl_ref_handle_conversions!(Throwable, ThrowableRef, Throwable, "throwable", true);
impl_ref_handle_conversions!(Future, FutureRef, Future, "future", false);
impl_ref_handle_conversions!(Type, TypeRef, Type, "type", false);
impl_ref_handle_conversions!(Template, TemplateRef, Template, "template", false);
