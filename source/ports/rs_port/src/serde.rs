//! direct `serde` serializer and deserializer over MetaCall values (no JSON round-trip).
//!
//! enabled via the optional `serde` crate feature (`metacall = { features = ["serde"] }`).

use crate::{
    error::ConversionError,
    register::MetaCallType,
    value::{
        ArrayRef, BytesRef, FromValue, FromValueOwned, IntoValue, MapRef, MapTryIter, Value,
        ValueRef, ValueView,
    },
};
use metacall_sys::{
    metacall_value_create_array, metacall_value_create_map, metacall_value_destroy,
    metacall_value_id, metacall_value_t,
};
use serde::{
    de::{
        self, Deserialize, DeserializeOwned, Deserializer, EnumAccess, IntoDeserializer, MapAccess,
        SeqAccess, VariantAccess, Visitor,
    },
    ser::{
        self, Serialize, SerializeMap, SerializeSeq, SerializeStruct, SerializeStructVariant,
        SerializeTuple, SerializeTupleStruct, SerializeTupleVariant, Serializer,
    },
};
use std::{
    fmt::{self, Display},
    ops::{Deref, DerefMut},
    ptr,
};

/// adapter that bridges any `serde::Serialize` / `serde::Deserialize` Rust type directly with
/// MetaCall [`Value`]s without a JSON intermediate step.
///
/// works anywhere [`IntoValue`], [`FromValue`], or [`FromValueOwned`] is accepted:
/// `mc.call::<Serde<MyStruct>>("fn", (Serde(&req),))`, `fut.into_typed::<Serde<MyStruct>>()`,
/// and `mc.register("cb", |Serde(x): Serde<MyStruct>| ...)`.
///
/// # Mapping Notes
///
/// - `i128` / `u128` are rejected (MetaCall has no 128-bit integer ABI).
/// - `char` serializes as a 1-character UTF-8 `METACALL_STRING` (unlike `IntoValue for char`,
///   which is ASCII-only `METACALL_CHAR`).
/// - integer values larger than `c_long` fail with `IntOverflow` (on Windows LLP64, `c_long` is
///   32-bit).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Serde<T>(pub T);

impl<T> Serde<T> {
    pub fn into_inner(self) -> T {
        self.0
    }
}

impl<T> From<T> for Serde<T> {
    fn from(value: T) -> Self {
        Self(value)
    }
}

impl<T> Deref for Serde<T> {
    type Target = T;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl<T> DerefMut for Serde<T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

impl<T> AsRef<T> for Serde<T> {
    fn as_ref(&self) -> &T {
        &self.0
    }
}

impl<T> AsMut<T> for Serde<T> {
    fn as_mut(&mut self) -> &mut T {
        &mut self.0
    }
}

impl<T: Display> Display for Serde<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        Display::fmt(&self.0, f)
    }
}

impl<T> MetaCallType for Serde<T> {
    const TYPE_ID: metacall_value_id = metacall_value_id::METACALL_INVALID;
}

impl<T> MetaCallType for &Serde<T> {
    const TYPE_ID: metacall_value_id = metacall_value_id::METACALL_INVALID;
}

/// serializes a `serde::Serialize` value directly into an owned MetaCall [`Value`].
pub fn to_value<T: Serialize + ?Sized>(value: &T) -> Result<Value, ConversionError> {
    let raw = value.serialize(ValueSerializer)?.into_raw();
    Value::from_raw_with_runtime(raw, crate::runtime::active_runtime_rc())
        .ok_or(ConversionError::AllocationFailed)
}

/// deserializes a `serde::Deserialize` value directly from a [`ValueRef`] or `&Value`.
///
/// supports zero-copy `&'de str` and `&'de [u8]` borrowing directly from MetaCall's pinned C
/// string and buffer payloads.
pub fn from_value<'de, T: Deserialize<'de>>(
    value: impl Into<ValueRef<'de>>,
) -> Result<T, ConversionError> {
    T::deserialize(ValueDeserializer::new(value.into()))
}

impl<T: Serialize> IntoValue for Serde<T> {
    fn into_raw_value(self) -> Result<*mut metacall_value_t, ConversionError> {
        Ok(self.0.serialize(ValueSerializer)?.into_raw())
    }
}

impl<T: Serialize> IntoValue for &Serde<T> {
    fn into_raw_value(self) -> Result<*mut metacall_value_t, ConversionError> {
        Ok(self.0.serialize(ValueSerializer)?.into_raw())
    }
}

impl<'de, T: Deserialize<'de>> FromValue<'de> for Serde<T> {
    fn from_value(value: ValueRef<'de>) -> Result<Self, ConversionError> {
        from_value(value).map(Self)
    }
}

impl<T: DeserializeOwned> FromValueOwned for Serde<T> {
    fn from_value_owned(value: Value) -> Result<Self, ConversionError> {
        from_value(value.as_ref()).map(Self)
    }
}

impl ser::Error for ConversionError {
    fn custom<T: Display>(msg: T) -> Self {
        Self::Serde(msg.to_string())
    }
}

impl de::Error for ConversionError {
    fn custom<T: Display>(msg: T) -> Self {
        Self::Serde(msg.to_string())
    }
}

// ---------------------------------------------------------------------------
// Unwind-safe raw value guard for direct Serializer
// ---------------------------------------------------------------------------

struct RawVal(*mut metacall_value_t);

impl RawVal {
    fn new(ptr: *mut metacall_value_t) -> Result<Self, ConversionError> {
        if ptr.is_null() {
            Err(ConversionError::AllocationFailed)
        } else {
            Ok(Self(ptr))
        }
    }

    fn into_raw(self) -> *mut metacall_value_t {
        let ptr = self.0;
        std::mem::forget(self);
        ptr
    }
}

impl Drop for RawVal {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: uniquely owned until transferred to C via `into_raw`.
            unsafe { metacall_value_destroy(self.0) };
        }
    }
}

fn finish_array(mut items: Vec<RawVal>) -> Result<RawVal, ConversionError> {
    let raw_ptrs: Vec<*mut metacall_value_t> = items.iter().map(|v| v.0).collect();
    let ptr = if raw_ptrs.is_empty() {
        ptr::null()
    } else {
        raw_ptrs.as_ptr()
    };
    // SAFETY: `metacall_value_create_array` takes ownership of elements on non-null return.
    let arr = RawVal::new(unsafe { metacall_value_create_array(ptr, raw_ptrs.len()) })?;
    for item in items.drain(..) {
        let _ = item.into_raw();
    }
    Ok(arr)
}

fn finish_map(mut entries: Vec<RawVal>) -> Result<RawVal, ConversionError> {
    let raw_ptrs: Vec<*mut metacall_value_t> = entries.iter().map(|v| v.0).collect();
    let ptr = if raw_ptrs.is_empty() {
        ptr::null()
    } else {
        raw_ptrs.as_ptr()
    };
    // SAFETY: `metacall_value_create_map` takes ownership of tuple entries on non-null return.
    let map = RawVal::new(unsafe { metacall_value_create_map(ptr, raw_ptrs.len()) })?;
    for entry in entries.drain(..) {
        let _ = entry.into_raw();
    }
    Ok(map)
}

fn make_pair(key: RawVal, val: RawVal) -> Result<RawVal, ConversionError> {
    let pair = [key.0, val.0];
    // SAFETY: `metacall_value_create_array` takes ownership of `[key, val]` on non-null return.
    let tuple = RawVal::new(unsafe { metacall_value_create_array(pair.as_ptr(), 2) })?;
    let _ = key.into_raw();
    let _ = val.into_raw();
    Ok(tuple)
}

fn wrap_single_entry_map(variant: &str, value: RawVal) -> Result<RawVal, ConversionError> {
    let key = RawVal::new(variant.into_raw_value()?)?;
    let tuple = make_pair(key, value)?;
    finish_map(vec![tuple])
}

// ---------------------------------------------------------------------------
// Direct `serde::Serializer` -> `RawVal`
// ---------------------------------------------------------------------------

struct ValueSerializer;

impl Serializer for ValueSerializer {
    type Ok = RawVal;
    type Error = ConversionError;

    type SerializeSeq = SeqSerializer;
    type SerializeTuple = SeqSerializer;
    type SerializeTupleStruct = SeqSerializer;
    type SerializeTupleVariant = TupleVariantSerializer;
    type SerializeMap = MapSerializer;
    type SerializeStruct = MapSerializer;
    type SerializeStructVariant = StructVariantSerializer;

    fn serialize_bool(self, v: bool) -> Result<Self::Ok, Self::Error> {
        RawVal::new(v.into_raw_value()?)
    }

    fn serialize_i8(self, v: i8) -> Result<Self::Ok, Self::Error> {
        RawVal::new(v.into_raw_value()?)
    }

    fn serialize_i16(self, v: i16) -> Result<Self::Ok, Self::Error> {
        RawVal::new(v.into_raw_value()?)
    }

    fn serialize_i32(self, v: i32) -> Result<Self::Ok, Self::Error> {
        RawVal::new(v.into_raw_value()?)
    }

    fn serialize_i64(self, v: i64) -> Result<Self::Ok, Self::Error> {
        RawVal::new(v.into_raw_value()?)
    }

    fn serialize_i128(self, _v: i128) -> Result<Self::Ok, Self::Error> {
        Err(ConversionError::Serde(
            "i128 is not supported by MetaCall".to_owned(),
        ))
    }

    fn serialize_u8(self, v: u8) -> Result<Self::Ok, Self::Error> {
        RawVal::new(v.into_raw_value()?)
    }

    fn serialize_u16(self, v: u16) -> Result<Self::Ok, Self::Error> {
        RawVal::new(v.into_raw_value()?)
    }

    fn serialize_u32(self, v: u32) -> Result<Self::Ok, Self::Error> {
        RawVal::new(v.into_raw_value()?)
    }

    fn serialize_u64(self, v: u64) -> Result<Self::Ok, Self::Error> {
        RawVal::new(v.into_raw_value()?)
    }

    fn serialize_u128(self, _v: u128) -> Result<Self::Ok, Self::Error> {
        Err(ConversionError::Serde(
            "u128 is not supported by MetaCall".to_owned(),
        ))
    }

    fn serialize_f32(self, v: f32) -> Result<Self::Ok, Self::Error> {
        RawVal::new(v.into_raw_value()?)
    }

    fn serialize_f64(self, v: f64) -> Result<Self::Ok, Self::Error> {
        RawVal::new(v.into_raw_value()?)
    }

    fn serialize_char(self, v: char) -> Result<Self::Ok, Self::Error> {
        // encode as a 1-character UTF-8 string so full Unicode scalar values round-trip cleanly.
        let mut buf = [0_u8; 4];
        let s: &str = v.encode_utf8(&mut buf);
        RawVal::new(s.into_raw_value()?)
    }

    fn serialize_str(self, v: &str) -> Result<Self::Ok, Self::Error> {
        RawVal::new(v.into_raw_value()?)
    }

    fn serialize_bytes(self, v: &[u8]) -> Result<Self::Ok, Self::Error> {
        RawVal::new(BytesRef(v).into_raw_value()?)
    }

    fn serialize_none(self) -> Result<Self::Ok, Self::Error> {
        RawVal::new(().into_raw_value()?)
    }

    fn serialize_some<T: Serialize + ?Sized>(self, value: &T) -> Result<Self::Ok, Self::Error> {
        value.serialize(self)
    }

    fn serialize_unit(self) -> Result<Self::Ok, Self::Error> {
        RawVal::new(().into_raw_value()?)
    }

    fn serialize_unit_struct(self, _name: &'static str) -> Result<Self::Ok, Self::Error> {
        self.serialize_unit()
    }

    fn serialize_unit_variant(
        self,
        _name: &'static str,
        _variant_index: u32,
        variant: &'static str,
    ) -> Result<Self::Ok, Self::Error> {
        self.serialize_str(variant)
    }

    fn serialize_newtype_struct<T: Serialize + ?Sized>(
        self,
        _name: &'static str,
        value: &T,
    ) -> Result<Self::Ok, Self::Error> {
        value.serialize(self)
    }

    fn serialize_newtype_variant<T: Serialize + ?Sized>(
        self,
        _name: &'static str,
        _variant_index: u32,
        variant: &'static str,
        value: &T,
    ) -> Result<Self::Ok, Self::Error> {
        let inner = value.serialize(ValueSerializer)?;
        wrap_single_entry_map(variant, inner)
    }

    fn serialize_seq(self, len: Option<usize>) -> Result<Self::SerializeSeq, Self::Error> {
        Ok(SeqSerializer {
            items: Vec::with_capacity(len.unwrap_or(0)),
        })
    }

    fn serialize_tuple(self, len: usize) -> Result<Self::SerializeTuple, Self::Error> {
        Ok(SeqSerializer {
            items: Vec::with_capacity(len),
        })
    }

    fn serialize_tuple_struct(
        self,
        _name: &'static str,
        len: usize,
    ) -> Result<Self::SerializeTupleStruct, Self::Error> {
        Ok(SeqSerializer {
            items: Vec::with_capacity(len),
        })
    }

    fn serialize_tuple_variant(
        self,
        _name: &'static str,
        _variant_index: u32,
        variant: &'static str,
        len: usize,
    ) -> Result<Self::SerializeTupleVariant, Self::Error> {
        Ok(TupleVariantSerializer {
            variant,
            items: Vec::with_capacity(len),
        })
    }

    fn serialize_map(self, len: Option<usize>) -> Result<Self::SerializeMap, Self::Error> {
        Ok(MapSerializer {
            entries: Vec::with_capacity(len.unwrap_or(0)),
            next_key: None,
        })
    }

    fn serialize_struct(
        self,
        _name: &'static str,
        len: usize,
    ) -> Result<Self::SerializeStruct, Self::Error> {
        Ok(MapSerializer {
            entries: Vec::with_capacity(len),
            next_key: None,
        })
    }

    fn serialize_struct_variant(
        self,
        _name: &'static str,
        _variant_index: u32,
        variant: &'static str,
        len: usize,
    ) -> Result<Self::SerializeStructVariant, Self::Error> {
        Ok(StructVariantSerializer {
            variant,
            map: MapSerializer {
                entries: Vec::with_capacity(len),
                next_key: None,
            },
        })
    }
}

struct SeqSerializer {
    items: Vec<RawVal>,
}

impl SerializeSeq for SeqSerializer {
    type Ok = RawVal;
    type Error = ConversionError;

    fn serialize_element<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Self::Error> {
        self.items.push(value.serialize(ValueSerializer)?);
        Ok(())
    }

    fn end(self) -> Result<Self::Ok, Self::Error> {
        finish_array(self.items)
    }
}

impl SerializeTuple for SeqSerializer {
    type Ok = RawVal;
    type Error = ConversionError;

    fn serialize_element<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Self::Error> {
        SerializeSeq::serialize_element(self, value)
    }

    fn end(self) -> Result<Self::Ok, Self::Error> {
        SerializeSeq::end(self)
    }
}

impl SerializeTupleStruct for SeqSerializer {
    type Ok = RawVal;
    type Error = ConversionError;

    fn serialize_field<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Self::Error> {
        SerializeSeq::serialize_element(self, value)
    }

    fn end(self) -> Result<Self::Ok, Self::Error> {
        SerializeSeq::end(self)
    }
}

struct TupleVariantSerializer {
    variant: &'static str,
    items: Vec<RawVal>,
}

impl SerializeTupleVariant for TupleVariantSerializer {
    type Ok = RawVal;
    type Error = ConversionError;

    fn serialize_field<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Self::Error> {
        self.items.push(value.serialize(ValueSerializer)?);
        Ok(())
    }

    fn end(self) -> Result<Self::Ok, Self::Error> {
        let arr = finish_array(self.items)?;
        wrap_single_entry_map(self.variant, arr)
    }
}

struct MapSerializer {
    entries: Vec<RawVal>,
    next_key: Option<RawVal>,
}

impl SerializeMap for MapSerializer {
    type Ok = RawVal;
    type Error = ConversionError;

    fn serialize_key<T: Serialize + ?Sized>(&mut self, key: &T) -> Result<(), Self::Error> {
        if self.next_key.is_some() {
            return Err(ConversionError::Serde(
                "serialize_key called twice without serialize_value".to_owned(),
            ));
        }
        self.next_key = Some(key.serialize(ValueSerializer)?);
        Ok(())
    }

    fn serialize_value<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Self::Error> {
        let key = self.next_key.take().ok_or_else(|| {
            ConversionError::Serde("serialize_value called before serialize_key".to_owned())
        })?;
        let val = value.serialize(ValueSerializer)?;
        self.entries.push(make_pair(key, val)?);
        Ok(())
    }

    fn serialize_entry<K: Serialize + ?Sized, V: Serialize + ?Sized>(
        &mut self,
        key: &K,
        value: &V,
    ) -> Result<(), Self::Error> {
        if self.next_key.is_some() {
            return Err(ConversionError::Serde(
                "serialize_entry called while a previous serialize_key had no value".to_owned(),
            ));
        }
        let k = key.serialize(ValueSerializer)?;
        let v = value.serialize(ValueSerializer)?;
        self.entries.push(make_pair(k, v)?);
        Ok(())
    }

    fn end(self) -> Result<Self::Ok, Self::Error> {
        if self.next_key.is_some() {
            return Err(ConversionError::Serde(
                "map serialization ended with a dangling key without value".to_owned(),
            ));
        }
        finish_map(self.entries)
    }
}

impl SerializeStruct for MapSerializer {
    type Ok = RawVal;
    type Error = ConversionError;

    fn serialize_field<T: Serialize + ?Sized>(
        &mut self,
        key: &'static str,
        value: &T,
    ) -> Result<(), Self::Error> {
        self.serialize_entry(key, value)
    }

    fn end(self) -> Result<Self::Ok, Self::Error> {
        SerializeMap::end(self)
    }
}

struct StructVariantSerializer {
    variant: &'static str,
    map: MapSerializer,
}

impl SerializeStructVariant for StructVariantSerializer {
    type Ok = RawVal;
    type Error = ConversionError;

    fn serialize_field<T: Serialize + ?Sized>(
        &mut self,
        key: &'static str,
        value: &T,
    ) -> Result<(), Self::Error> {
        self.map.serialize_entry(key, value)
    }

    fn end(self) -> Result<Self::Ok, Self::Error> {
        let fields = SerializeMap::end(self.map)?;
        wrap_single_entry_map(self.variant, fields)
    }
}

// ---------------------------------------------------------------------------
// Direct zero-copy `serde::Deserializer<'de>` over `ValueRef<'de>`
// ---------------------------------------------------------------------------

struct ValueDeserializer<'de> {
    value: ValueRef<'de>,
}

impl<'de> ValueDeserializer<'de> {
    fn new(value: ValueRef<'de>) -> Self {
        Self { value }
    }
}

impl<'de> Deserializer<'de> for ValueDeserializer<'de> {
    type Error = ConversionError;

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        match self.value.view() {
            ValueView::Null => visitor.visit_unit(),
            ValueView::Bool(b) => visitor.visit_bool(b),
            ValueView::Char(c) => visitor.visit_i8(c),
            ValueView::Short(s) => visitor.visit_i16(s),
            ValueView::Int(i) => visitor.visit_i32(i),
            ValueView::Long(l) => visitor.visit_i64(l),
            ValueView::Float(f) => visitor.visit_f32(f),
            ValueView::Double(d) => visitor.visit_f64(d),
            ValueView::String(s) => visitor.visit_borrowed_str(s.as_str()?),
            ValueView::Buffer(b) => visitor.visit_borrowed_bytes(b.0),
            ValueView::Array(a) => visitor.visit_seq(ArraySeqAccess::new(a)),
            ValueView::Map(m) => visitor.visit_map(MapMapAccess::new(m)),
            other => match other.value_type() {
                Some(ty) => Err(ConversionError::Serde(format!(
                    "cannot deserialize MetaCall {ty:?} value via serde"
                ))),
                None => Err(ConversionError::Serde(
                    "cannot deserialize MetaCall invalid value via serde".to_owned(),
                )),
            },
        }
    }

    fn deserialize_bool<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        visitor.visit_bool(bool::from_value(self.value)?)
    }

    fn deserialize_i8<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        visitor.visit_i8(i8::from_value(self.value)?)
    }

    fn deserialize_i16<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        visitor.visit_i16(i16::from_value(self.value)?)
    }

    fn deserialize_i32<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        visitor.visit_i32(i32::from_value(self.value)?)
    }

    fn deserialize_i64<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        visitor.visit_i64(i64::from_value(self.value)?)
    }

    fn deserialize_u8<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        visitor.visit_u8(u8::from_value(self.value)?)
    }

    fn deserialize_u16<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        visitor.visit_u16(u16::from_value(self.value)?)
    }

    fn deserialize_u32<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        visitor.visit_u32(u32::from_value(self.value)?)
    }

    fn deserialize_u64<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        visitor.visit_u64(u64::from_value(self.value)?)
    }

    fn deserialize_f32<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        visitor.visit_f32(f32::from_value(self.value)?)
    }

    fn deserialize_f64<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        visitor.visit_f64(f64::from_value(self.value)?)
    }

    fn deserialize_char<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        match self.value.view() {
            ValueView::Char(_) => visitor.visit_char(char::from_value(self.value)?),
            ValueView::String(s) => {
                let text = s.as_str()?;
                let mut chars = text.chars();
                match (chars.next(), chars.next()) {
                    (Some(ch), None) => visitor.visit_char(ch),
                    _ => Err(ConversionError::Serde(format!(
                        "expected single-character string for char, got '{text}'"
                    ))),
                }
            }
            other => Err(ConversionError::TypeMismatch {
                expected: "char or 1-char string",
                actual: other.value_type(),
            }),
        }
    }

    fn deserialize_str<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        match self.value.view() {
            ValueView::String(s) => visitor.visit_borrowed_str(s.as_str()?),
            other => Err(ConversionError::TypeMismatch {
                expected: "string",
                actual: other.value_type(),
            }),
        }
    }

    fn deserialize_string<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        self.deserialize_str(visitor)
    }

    fn deserialize_bytes<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        match self.value.view() {
            ValueView::Buffer(b) => visitor.visit_borrowed_bytes(b.0),
            ValueView::Array(a) => visitor.visit_seq(ArraySeqAccess::new(a)),
            other => Err(ConversionError::TypeMismatch {
                expected: "buffer or byte array",
                actual: other.value_type(),
            }),
        }
    }

    fn deserialize_byte_buf<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        self.deserialize_bytes(visitor)
    }

    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        match self.value.view() {
            ValueView::Null => visitor.visit_none(),
            _ => visitor.visit_some(self),
        }
    }

    fn deserialize_unit<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        match self.value.view() {
            ValueView::Null => visitor.visit_unit(),
            other => Err(ConversionError::TypeMismatch {
                expected: "null",
                actual: other.value_type(),
            }),
        }
    }

    fn deserialize_unit_struct<V: Visitor<'de>>(
        self,
        _name: &'static str,
        visitor: V,
    ) -> Result<V::Value, Self::Error> {
        self.deserialize_unit(visitor)
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(
        self,
        _name: &'static str,
        visitor: V,
    ) -> Result<V::Value, Self::Error> {
        visitor.visit_newtype_struct(self)
    }

    fn deserialize_seq<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        match self.value.view() {
            ValueView::Array(a) => visitor.visit_seq(ArraySeqAccess::new(a)),
            other => Err(ConversionError::TypeMismatch {
                expected: "array",
                actual: other.value_type(),
            }),
        }
    }

    fn deserialize_tuple<V: Visitor<'de>>(
        self,
        _len: usize,
        visitor: V,
    ) -> Result<V::Value, Self::Error> {
        self.deserialize_seq(visitor)
    }

    fn deserialize_tuple_struct<V: Visitor<'de>>(
        self,
        _name: &'static str,
        _len: usize,
        visitor: V,
    ) -> Result<V::Value, Self::Error> {
        self.deserialize_seq(visitor)
    }

    fn deserialize_map<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        match self.value.view() {
            ValueView::Map(m) => visitor.visit_map(MapMapAccess::new(m)),
            other => Err(ConversionError::TypeMismatch {
                expected: "map",
                actual: other.value_type(),
            }),
        }
    }

    fn deserialize_struct<V: Visitor<'de>>(
        self,
        _name: &'static str,
        _fields: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Self::Error> {
        self.deserialize_map(visitor)
    }

    fn deserialize_enum<V: Visitor<'de>>(
        self,
        _name: &'static str,
        _variants: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Self::Error> {
        match self.value.view() {
            ValueView::String(s) => visitor.visit_enum(s.as_str()?.into_deserializer()),
            ValueView::Map(m) => {
                if m.len() != 1 {
                    return Err(ConversionError::Serde(format!(
                        "expected 1-entry map for externally tagged enum, got {} entries",
                        m.len()
                    )));
                }
                let mut iter = m.try_iter();
                let (key, value) = iter
                    .next()
                    .transpose()?
                    .ok_or_else(|| ConversionError::Serde("empty map for enum".to_owned()))?;
                visitor.visit_enum(EnumMapAccess { key, value })
            }
            other => Err(ConversionError::TypeMismatch {
                expected: "string or 1-entry map for enum",
                actual: other.value_type(),
            }),
        }
    }

    fn deserialize_identifier<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        self.deserialize_str(visitor)
    }

    fn deserialize_ignored_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        // skip unknown fields without failing on non-serde MetaCall handles (such as JS methods).
        visitor.visit_unit()
    }
}

struct ArraySeqAccess<'de> {
    array: ArrayRef<'de>,
    index: usize,
}

impl<'de> ArraySeqAccess<'de> {
    fn new(array: ArrayRef<'de>) -> Self {
        Self { array, index: 0 }
    }
}

impl<'de> SeqAccess<'de> for ArraySeqAccess<'de> {
    type Error = ConversionError;

    fn next_element_seed<T: de::DeserializeSeed<'de>>(
        &mut self,
        seed: T,
    ) -> Result<Option<T::Value>, Self::Error> {
        if self.index >= self.array.len() {
            return Ok(None);
        }
        let elem = self
            .array
            .get(self.index)
            .ok_or(ConversionError::InvalidValue)?;
        self.index += 1;
        seed.deserialize(ValueDeserializer::new(elem)).map(Some)
    }

    fn size_hint(&self) -> Option<usize> {
        Some(self.array.len().saturating_sub(self.index))
    }
}

struct MapMapAccess<'de> {
    iter: MapTryIter<'de>,
    pending_value: Option<ValueRef<'de>>,
}

impl<'de> MapMapAccess<'de> {
    fn new(map: MapRef<'de>) -> Self {
        Self {
            iter: map.try_iter(),
            pending_value: None,
        }
    }
}

impl<'de> MapAccess<'de> for MapMapAccess<'de> {
    type Error = ConversionError;

    fn next_key_seed<K: de::DeserializeSeed<'de>>(
        &mut self,
        seed: K,
    ) -> Result<Option<K::Value>, Self::Error> {
        if self.pending_value.is_some() {
            return Err(ConversionError::Serde(
                "next_key_seed called before consuming previous map value".to_owned(),
            ));
        }
        match self.iter.next() {
            Some(entry) => {
                let (k, v) = entry?;
                self.pending_value = Some(v);
                seed.deserialize(ValueDeserializer::new(k)).map(Some)
            }
            None => Ok(None),
        }
    }

    fn next_value_seed<V: de::DeserializeSeed<'de>>(
        &mut self,
        seed: V,
    ) -> Result<V::Value, Self::Error> {
        let val = self.pending_value.take().ok_or_else(|| {
            ConversionError::Serde("next_value_seed called before next_key_seed".to_owned())
        })?;
        seed.deserialize(ValueDeserializer::new(val))
    }

    fn size_hint(&self) -> Option<usize> {
        Some(self.iter.len())
    }
}

struct EnumMapAccess<'de> {
    key: ValueRef<'de>,
    value: ValueRef<'de>,
}

impl<'de> EnumAccess<'de> for EnumMapAccess<'de> {
    type Error = ConversionError;
    type Variant = VariantDeserializer<'de>;

    fn variant_seed<V: de::DeserializeSeed<'de>>(
        self,
        seed: V,
    ) -> Result<(V::Value, Self::Variant), Self::Error> {
        let variant = seed.deserialize(ValueDeserializer::new(self.key))?;
        Ok((variant, VariantDeserializer { value: self.value }))
    }
}

struct VariantDeserializer<'de> {
    value: ValueRef<'de>,
}

impl<'de> VariantAccess<'de> for VariantDeserializer<'de> {
    type Error = ConversionError;

    fn unit_variant(self) -> Result<(), Self::Error> {
        Err(ConversionError::TypeMismatch {
            expected: "unit variant string",
            actual: self.value.kind(),
        })
    }

    fn newtype_variant_seed<T: de::DeserializeSeed<'de>>(
        self,
        seed: T,
    ) -> Result<T::Value, Self::Error> {
        seed.deserialize(ValueDeserializer::new(self.value))
    }

    fn tuple_variant<V: Visitor<'de>>(
        self,
        _len: usize,
        visitor: V,
    ) -> Result<V::Value, Self::Error> {
        ValueDeserializer::new(self.value).deserialize_seq(visitor)
    }

    fn struct_variant<V: Visitor<'de>>(
        self,
        _fields: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Self::Error> {
        ValueDeserializer::new(self.value).deserialize_map(visitor)
    }
}
