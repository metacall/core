use crate::{
    bindings::{
        metacall_value_create_array, metacall_value_create_bool, metacall_value_create_buffer,
        metacall_value_create_char, metacall_value_create_double, metacall_value_create_float,
        metacall_value_create_int, metacall_value_create_long, metacall_value_create_map,
        metacall_value_create_ptr, metacall_value_create_short, metacall_value_create_string,
        metacall_value_size, metacall_value_t, metacall_value_to_bool, metacall_value_to_buffer,
        metacall_value_to_char, metacall_value_to_double, metacall_value_to_float,
        metacall_value_to_int, metacall_value_to_long, metacall_value_to_ptr,
        metacall_value_to_short,
    },
    error::{MetaCallError, Result},
    value::{Value, ValueRef, ValueType},
};
use std::{
    collections::HashMap,
    ffi::{c_char, c_long, c_void},
    hash::Hash,
    slice,
};

/// Conversion of a Rust value into a MetaCall value, used for the arguments of the calls.
pub trait IntoValue {
    fn into_value(self) -> Result<Value>;
}

/// Conversion of a MetaCall value into a Rust value, used for the results of the calls.
pub trait FromValue: Sized {
    /// Converts a borrowed value, anything that must outlive it is copied.
    fn from_value(value: ValueRef<'_>) -> Result<Self>;

    /// Converts an owned value. Handles override it to take the value instead of copying it.
    fn from_owned(value: Value) -> Result<Self> {
        Self::from_value(value.view())
    }

    /// If it is `false`, a call that returns a throwable fails with [MetaCallError::Thrown]
    /// instead of converting the throwable.
    #[doc(hidden)]
    const ACCEPTS_THROWABLE: bool = false;
}

/// Creates a value from a pointer returned by a `metacall_value_create_*` function.
pub(crate) fn created(ptr: *mut metacall_value_t) -> Result<Value> {
    unsafe { Value::from_raw(ptr) }
        .ok_or_else(|| MetaCallError::Conversion(String::from("failed to create the value")))
}

/// Creates an array whose elements are moved into it (the array owns them).
fn create_array(elements: Vec<Value>) -> Result<Value> {
    let raw: Vec<*mut metacall_value_t> = elements.into_iter().map(Value::into_raw).collect();
    let array = unsafe { metacall_value_create_array(raw.as_ptr(), raw.len()) };

    if array.is_null() {
        // The array was not created, so the elements are still owned here
        for element in raw {
            drop(unsafe { Value::from_raw(element) });
        }
    }

    created(array)
}

impl IntoValue for Value {
    fn into_value(self) -> Result<Value> {
        Ok(self)
    }
}

impl IntoValue for &Value {
    fn into_value(self) -> Result<Value> {
        Ok(self.clone())
    }
}

impl IntoValue for ValueRef<'_> {
    fn into_value(self) -> Result<Value> {
        Ok(self.to_value())
    }
}

impl FromValue for Value {
    fn from_value(value: ValueRef<'_>) -> Result<Self> {
        Ok(value.to_value())
    }

    fn from_owned(value: Value) -> Result<Self> {
        Ok(value)
    }

    const ACCEPTS_THROWABLE: bool = true;
}

impl IntoValue for bool {
    fn into_value(self) -> Result<Value> {
        created(unsafe { metacall_value_create_bool(self.into()) })
    }
}

impl FromValue for bool {
    fn from_value(value: ValueRef<'_>) -> Result<Self> {
        match value.ty() {
            ValueType::Bool => Ok(unsafe { metacall_value_to_bool(value.as_raw()) } != 0),
            _ => Err(MetaCallError::type_mismatch("bool", value)),
        }
    }
}

/// Integer stored in a value of any integer type.
// A long has 32 bits on Windows, so the conversion of a long is not useless there
#[allow(clippy::useless_conversion)]
fn integer(value: ValueRef<'_>) -> Option<i64> {
    let v = value.as_raw();

    Some(match value.ty() {
        ValueType::Char => i64::from(unsafe { metacall_value_to_char(v) } as i8),
        ValueType::Short => i64::from(unsafe { metacall_value_to_short(v) }),
        ValueType::Int => i64::from(unsafe { metacall_value_to_int(v) }),
        ValueType::Long => i64::from(unsafe { metacall_value_to_long(v) }),
        // Languages like JavaScript only have doubles, they are accepted if they are integers
        ValueType::Double => {
            let d = unsafe { metacall_value_to_double(v) };

            if d.fract() != 0.0 || d < i64::MIN as f64 || d >= i64::MAX as f64 {
                return None;
            }

            d as i64
        }
        _ => return None,
    })
}

macro_rules! integer_impl {
    ($($t:ty => $create:expr),* $(,)?) => {
        $(
            impl IntoValue for $t {
                fn into_value(self) -> Result<Value> {
                    #[allow(clippy::redundant_closure_call)]
                    $create(self)
                }
            }

            impl FromValue for $t {
                fn from_value(value: ValueRef<'_>) -> Result<Self> {
                    let number = integer(value)
                        .ok_or_else(|| MetaCallError::type_mismatch(stringify!($t), value))?;

                    <$t>::try_from(number).map_err(|_| {
                        MetaCallError::Conversion(format!(
                            "{} does not fit in {}",
                            number,
                            stringify!($t)
                        ))
                    })
                }
            }
        )*
    };
}

/// Creates a long, or fails if it does not fit (a long has 32 bits on Windows).
fn create_long<T: TryInto<c_long> + std::fmt::Display + Copy>(number: T) -> Result<Value> {
    let long: c_long = number.try_into().map_err(|_| {
        MetaCallError::Conversion(format!("{} does not fit in a MetaCall long", number))
    })?;

    created(unsafe { metacall_value_create_long(long) })
}

// MetaCall has no unsigned types, so an unsigned integer is stored in the smallest signed type
// that can hold all its values (u64 and usize fail if the value does not fit in a long)
integer_impl!(
    i8 => |n: i8| created(unsafe { metacall_value_create_char(n as c_char) }),
    i16 => |n: i16| created(unsafe { metacall_value_create_short(n) }),
    i32 => |n: i32| created(unsafe { metacall_value_create_int(n) }),
    i64 => create_long,
    isize => create_long,
    u8 => |n: u8| created(unsafe { metacall_value_create_short(n.into()) }),
    u16 => |n: u16| created(unsafe { metacall_value_create_int(n.into()) }),
    u32 => create_long,
    u64 => create_long,
    usize => create_long,
);

/// Decimal stored in a value of any number type.
fn decimal(value: ValueRef<'_>) -> Option<f64> {
    match value.ty() {
        ValueType::Float => Some(f64::from(unsafe {
            metacall_value_to_float(value.as_raw())
        })),
        ValueType::Double => Some(unsafe { metacall_value_to_double(value.as_raw()) }),
        _ => integer(value).map(|number| number as f64),
    }
}

impl IntoValue for f32 {
    fn into_value(self) -> Result<Value> {
        created(unsafe { metacall_value_create_float(self) })
    }
}

impl FromValue for f32 {
    fn from_value(value: ValueRef<'_>) -> Result<Self> {
        decimal(value)
            .map(|number| number as f32)
            .ok_or_else(|| MetaCallError::type_mismatch("f32", value))
    }
}

impl IntoValue for f64 {
    fn into_value(self) -> Result<Value> {
        created(unsafe { metacall_value_create_double(self) })
    }
}

impl FromValue for f64 {
    fn from_value(value: ValueRef<'_>) -> Result<Self> {
        decimal(value).ok_or_else(|| MetaCallError::type_mismatch("f64", value))
    }
}

/// A char is a MetaCall char if it is ASCII, otherwise it is a string with the char because
/// a MetaCall char has only one byte.
impl IntoValue for char {
    fn into_value(self) -> Result<Value> {
        if self.is_ascii() {
            created(unsafe { metacall_value_create_char(self as u8 as c_char) })
        } else {
            self.to_string().into_value()
        }
    }
}

impl FromValue for char {
    fn from_value(value: ValueRef<'_>) -> Result<Self> {
        match value.ty() {
            ValueType::Char => {
                let byte = unsafe { metacall_value_to_char(value.as_raw()) } as u8;

                if byte.is_ascii() {
                    Ok(byte as char)
                } else {
                    Err(MetaCallError::Conversion(format!(
                        "the byte {} is not an ASCII char",
                        byte
                    )))
                }
            }
            ValueType::String => {
                let string = String::from_value(value)?;
                let mut chars = string.chars();

                match (chars.next(), chars.next()) {
                    (Some(c), None) => Ok(c),
                    _ => Err(MetaCallError::Conversion(format!(
                        "the string {:?} is not a single char",
                        string
                    ))),
                }
            }
            _ => Err(MetaCallError::type_mismatch("char", value)),
        }
    }
}

impl IntoValue for &str {
    fn into_value(self) -> Result<Value> {
        // MetaCall copies the length plus the null terminator, so the terminator must be there.
        // The length is passed too, so the string can contain null characters
        let mut bytes = Vec::with_capacity(self.len() + 1);

        bytes.extend_from_slice(self.as_bytes());
        bytes.push(0);

        created(unsafe { metacall_value_create_string(bytes.as_ptr().cast(), self.len()) })
    }
}

impl IntoValue for String {
    fn into_value(self) -> Result<Value> {
        self.as_str().into_value()
    }
}

impl IntoValue for &String {
    fn into_value(self) -> Result<Value> {
        self.as_str().into_value()
    }
}

impl FromValue for String {
    fn from_value(value: ValueRef<'_>) -> Result<Self> {
        let bytes = value
            .string_bytes()
            .ok_or_else(|| MetaCallError::type_mismatch("String", value))?;

        String::from_utf8(bytes.to_vec())
            .map_err(|error| MetaCallError::Conversion(format!("invalid UTF-8 string: {}", error)))
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
/// Bytes of a MetaCall buffer.
pub struct Buffer(pub Vec<u8>);

impl IntoValue for Buffer {
    fn into_value(self) -> Result<Value> {
        self.0.as_slice().into_value()
    }
}

impl IntoValue for &[u8] {
    fn into_value(self) -> Result<Value> {
        created(unsafe { metacall_value_create_buffer(self.as_ptr().cast(), self.len()) })
    }
}

impl FromValue for Buffer {
    fn from_value(value: ValueRef<'_>) -> Result<Self> {
        if value.ty() != ValueType::Buffer {
            return Err(MetaCallError::type_mismatch("Buffer", value));
        }

        let data = unsafe { metacall_value_to_buffer(value.as_raw()) };
        let size = unsafe { metacall_value_size(value.as_raw()) };

        if data.is_null() || size == 0 {
            return Ok(Self::default());
        }

        Ok(Self(
            unsafe { slice::from_raw_parts(data.cast::<u8>(), size) }.to_vec(),
        ))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
/// A raw pointer stored in a MetaCall value. MetaCall does not own the memory it points to and
/// neither does this type, it is never freed: whoever allocated it must free it.
pub struct MetaCallPointer(pub *mut c_void);

impl IntoValue for MetaCallPointer {
    fn into_value(self) -> Result<Value> {
        created(unsafe { metacall_value_create_ptr(self.0.cast_const()) })
    }
}

impl FromValue for MetaCallPointer {
    fn from_value(value: ValueRef<'_>) -> Result<Self> {
        match value.ty() {
            ValueType::Pointer => Ok(Self(unsafe { metacall_value_to_ptr(value.as_raw()) })),
            _ => Err(MetaCallError::type_mismatch("MetaCallPointer", value)),
        }
    }
}

/// The unit type is the null value.
impl IntoValue for () {
    fn into_value(self) -> Result<Value> {
        Ok(Value::null())
    }
}

impl FromValue for () {
    fn from_value(value: ValueRef<'_>) -> Result<Self> {
        match value.ty() {
            ValueType::Null => Ok(()),
            _ => Err(MetaCallError::type_mismatch("()", value)),
        }
    }
}

/// `None` is the null value.
impl<T: IntoValue> IntoValue for Option<T> {
    fn into_value(self) -> Result<Value> {
        match self {
            Some(value) => value.into_value(),
            None => Ok(Value::null()),
        }
    }
}

impl<T: FromValue> FromValue for Option<T> {
    fn from_value(value: ValueRef<'_>) -> Result<Self> {
        match value.ty() {
            ValueType::Null => Ok(None),
            _ => T::from_value(value).map(Some),
        }
    }

    fn from_owned(value: Value) -> Result<Self> {
        match value.ty() {
            ValueType::Null => Ok(None),
            _ => T::from_owned(value).map(Some),
        }
    }
}

impl<T: IntoValue> IntoValue for Vec<T> {
    fn into_value(self) -> Result<Value> {
        create_array(
            self.into_iter()
                .map(IntoValue::into_value)
                .collect::<Result<_>>()?,
        )
    }
}

impl<T: IntoValue, const N: usize> IntoValue for [T; N] {
    fn into_value(self) -> Result<Value> {
        Vec::from(self).into_value()
    }
}

impl<T: FromValue> FromValue for Vec<T> {
    fn from_value(value: ValueRef<'_>) -> Result<Self> {
        value
            .as_array()
            .ok_or_else(|| MetaCallError::type_mismatch("Vec", value))?
            .iter()
            .map(T::from_value)
            .collect()
    }
}

impl<K: IntoValue, V: IntoValue> IntoValue for HashMap<K, V> {
    fn into_value(self) -> Result<Value> {
        let pairs = self
            .into_iter()
            .map(|(key, value)| create_array(vec![key.into_value()?, value.into_value()?]))
            .collect::<Result<Vec<_>>>()?;
        let raw: Vec<*mut metacall_value_t> = pairs.into_iter().map(Value::into_raw).collect();
        let map = unsafe { metacall_value_create_map(raw.as_ptr(), raw.len()) };

        if map.is_null() {
            for pair in raw {
                drop(unsafe { Value::from_raw(pair) });
            }
        }

        created(map)
    }
}

impl<K: FromValue + Eq + Hash, V: FromValue> FromValue for HashMap<K, V> {
    fn from_value(value: ValueRef<'_>) -> Result<Self> {
        value
            .as_map()
            .ok_or_else(|| MetaCallError::type_mismatch("HashMap", value))?
            .iter()
            .map(|(key, value)| Ok((K::from_value(key)?, V::from_value(value)?)))
            .collect()
    }
}
