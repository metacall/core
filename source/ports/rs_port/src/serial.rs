//! MetaCall value serialization and deserialization (JSON by default).
//!
//! note: `serialize` / `serialize_with` and `deserialize` / `deserialize_with` operate on UTF-8
//! text serializers (such as `simd_json` and `rapid_json`) and reject interior NUL bytes on input.

use crate::{
    error::SerialError,
    ffi::{with_cstr, Allocator},
    runtime::{active_runtime_rc, require_initialized_runtime},
    value::{FromValueOwned, IntoValue, Value},
};
use metacall_sys::{metacall_deserialize, metacall_serial, metacall_serialize, metacall_value_t};
use std::{
    ffi::{c_char, CString},
    ptr::{self, NonNull},
    slice,
};

/// serializes a raw MetaCall value pointer using the default serializer without cloning.
pub(crate) fn serialize_raw(raw: *mut metacall_value_t) -> Result<String, SerialError> {
    require_initialized_runtime().map_err(|()| SerialError::NotInitialized)?;
    // SAFETY: `metacall_serial` returns the default serializer plugin name as a C string.
    let name = unsafe { metacall_serial() };
    serialize_raw_cstr(name, raw)
}

/// serializes a raw MetaCall value pointer using a named serializer plugin without cloning.
pub(crate) fn serialize_raw_with(
    serializer: &str,
    raw: *mut metacall_value_t,
) -> Result<String, SerialError> {
    require_initialized_runtime().map_err(|()| SerialError::NotInitialized)?;
    with_cstr(serializer, |c_name| serialize_raw_cstr(c_name, raw))
        .map_err(|_| SerialError::NulByte)?
}

fn serialize_raw_cstr(
    serializer: *const c_char,
    raw: *mut metacall_value_t,
) -> Result<String, SerialError> {
    let allocator = Allocator::new()?;
    let mut size: usize = 0;
    // SAFETY: `serializer` is a valid C string, `raw` is a live MetaCall value, and `allocator`
    // outlives the returned buffer.
    let buf = unsafe { metacall_serialize(serializer, raw, &mut size, allocator.as_raw()) };
    let ptr = NonNull::new(buf).ok_or(SerialError::SerializeFailed)?;
    // SAFETY: `ptr` was allocated by `allocator` and is freed even if UTF-8 decoding fails.
    let guard = unsafe { allocator.guard_buf(ptr) };
    let bytes = if size == 0 {
        &[]
    } else {
        // SAFETY: `metacall_serialize` wrote `size` bytes (text serializers include trailing NUL).
        let raw_slice = unsafe { slice::from_raw_parts(guard.as_ptr().cast::<u8>(), size) };
        raw_slice.strip_suffix(&[0]).unwrap_or(raw_slice)
    };
    Ok(std::str::from_utf8(bytes)?.to_owned())
}

/// serializes any [`IntoValue`] Rust value using MetaCall's default serializer (JSON).
pub fn serialize(value: impl IntoValue) -> Result<String, SerialError> {
    require_initialized_runtime().map_err(|()| SerialError::NotInitialized)?;
    let val = value.into_value()?;
    serialize_raw(val.as_raw())
}

/// serializes any [`IntoValue`] Rust value using a named serializer plugin (e.g. `"rapid_json"`).
pub fn serialize_with(serializer: &str, value: impl IntoValue) -> Result<String, SerialError> {
    require_initialized_runtime().map_err(|()| SerialError::NotInitialized)?;
    let val = value.into_value()?;
    serialize_raw_with(serializer, val.as_raw())
}

/// deserializes a string using MetaCall's default serializer (JSON) into `T`.
pub fn deserialize<T: FromValueOwned>(data: &str) -> Result<T, SerialError> {
    require_initialized_runtime().map_err(|()| SerialError::NotInitialized)?;
    // SAFETY: `metacall_serial` returns the default serializer plugin name.
    let name = unsafe { metacall_serial() };
    deserialize_cstr(name, data)
}

/// deserializes a string using a named serializer plugin into `T`.
pub fn deserialize_with<T: FromValueOwned>(serializer: &str, data: &str) -> Result<T, SerialError> {
    require_initialized_runtime().map_err(|()| SerialError::NotInitialized)?;
    with_cstr(serializer, |c_name| deserialize_cstr(c_name, data))
        .map_err(|_| SerialError::NulByte)?
}

fn deserialize_cstr<T: FromValueOwned>(
    serializer: *const c_char,
    data: &str,
) -> Result<T, SerialError> {
    let c_data = CString::new(data).map_err(|_| SerialError::NulByte)?;
    // MetaCall's JSON serializers (`simd_json` / `rapid_json`) expect `size` including trailing NUL.
    let size = c_data.as_bytes_with_nul().len();
    // SAFETY: `serializer` and `c_data` are NUL-terminated; allocator is unused on deserialize.
    let raw = unsafe { metacall_deserialize(serializer, c_data.as_ptr(), size, ptr::null_mut()) };
    let val = Value::from_raw_with_runtime(raw, active_runtime_rc())
        .ok_or(SerialError::DeserializeFailed)?;
    T::from_value_owned(val).map_err(SerialError::Conversion)
}
