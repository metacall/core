use crate::{
    allocator::MetaCallAllocator,
    bindings::{
        metacall_allocator_free, metacall_deserialize, metacall_serial, metacall_serialize,
    },
    convert::{FromValue, IntoValue},
    error::{MetaCallError, Result},
    value::{Value, ValueRef},
};
use std::{
    ffi::{CStr, CString},
    ptr,
};

/// Converts a value into a serialized string (JSON by default). For example: ...
/// ```
/// let json = metacall::serialize(vec![1, 2, 3]).unwrap();
/// assert_eq!(json, "[1,2,3]");
/// ```
pub fn serialize(value: impl IntoValue) -> Result<String> {
    serialize_ref(value.into_value()?.view())
}

/// Same as [serialize] but the value is borrowed.
pub fn serialize_ref(value: ValueRef<'_>) -> Result<String> {
    let allocator = MetaCallAllocator::new().map_err(|_| MetaCallError::AllocatorFailure)?;
    let mut size = 0;
    let buffer = unsafe {
        metacall_serialize(
            metacall_serial(),
            value.as_raw(),
            &mut size,
            allocator.as_raw(),
        )
    };

    if buffer.is_null() {
        return Err(MetaCallError::SerializationFailure);
    }

    let result = unsafe { CStr::from_ptr(buffer) }
        .to_string_lossy()
        .into_owned();

    unsafe { metacall_allocator_free(allocator.as_raw(), buffer.cast()) };

    Ok(result)
}

/// Converts a serialized string (JSON by default) into a value. For example: ...
/// ```
/// let value = metacall::deserialize::<metacall::Value>(r#"{ "a": [1, 2] }"#).unwrap();
/// let a = value.view().as_map().unwrap().get("a").unwrap();
/// assert_eq!(a.get::<Vec<i64>>().unwrap(), vec![1, 2]);
/// ```
pub fn deserialize<T: FromValue>(buffer: impl AsRef<str>) -> Result<T> {
    let c_buffer = CString::new(buffer.as_ref())?;
    // The size must include the null terminator, the allocator is not used when deserializing
    let size = c_buffer.as_bytes_with_nul().len();
    let value = unsafe {
        Value::from_raw(metacall_deserialize(
            metacall_serial(),
            c_buffer.as_ptr(),
            size,
            ptr::null_mut(),
        ))
    }
    .ok_or(MetaCallError::DeserializationFailure)?;

    value.convert()
}
