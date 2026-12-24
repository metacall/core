use crate::{
    bindings::{
        metacall_value_copy, metacall_value_count, metacall_value_create_null,
        metacall_value_destroy, metacall_value_id, metacall_value_size, metacall_value_t,
        metacall_value_to_array, metacall_value_to_bool, metacall_value_to_char,
        metacall_value_to_double, metacall_value_to_float, metacall_value_to_int,
        metacall_value_to_long, metacall_value_to_map, metacall_value_to_ptr,
        metacall_value_to_short, metacall_value_to_string,
    },
    convert::{FromValue, IntoValue},
    error::Result,
};
use std::{
    fmt::{self, Debug, Formatter},
    marker::PhantomData,
    ptr::NonNull,
    slice, str,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
/// Type of a MetaCall value.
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
    Invalid,
}

impl From<metacall_value_id> for ValueType {
    fn from(id: metacall_value_id) -> Self {
        match id {
            metacall_value_id::METACALL_BOOL => Self::Bool,
            metacall_value_id::METACALL_CHAR => Self::Char,
            metacall_value_id::METACALL_SHORT => Self::Short,
            metacall_value_id::METACALL_INT => Self::Int,
            metacall_value_id::METACALL_LONG => Self::Long,
            metacall_value_id::METACALL_FLOAT => Self::Float,
            metacall_value_id::METACALL_DOUBLE => Self::Double,
            metacall_value_id::METACALL_STRING => Self::String,
            metacall_value_id::METACALL_BUFFER => Self::Buffer,
            metacall_value_id::METACALL_ARRAY => Self::Array,
            metacall_value_id::METACALL_MAP => Self::Map,
            metacall_value_id::METACALL_PTR => Self::Pointer,
            metacall_value_id::METACALL_FUTURE => Self::Future,
            metacall_value_id::METACALL_FUNCTION => Self::Function,
            metacall_value_id::METACALL_NULL => Self::Null,
            metacall_value_id::METACALL_CLASS => Self::Class,
            metacall_value_id::METACALL_OBJECT => Self::Object,
            metacall_value_id::METACALL_EXCEPTION => Self::Exception,
            metacall_value_id::METACALL_THROWABLE => Self::Throwable,
            metacall_value_id::METACALL_TYPE => Self::Type,
            metacall_value_id::METACALL_TEMPLATE => Self::Template,
            metacall_value_id::METACALL_SIZE | metacall_value_id::METACALL_INVALID => Self::Invalid,
        }
    }
}

/// A MetaCall value owned by Rust, the same as `metacall::value_base` with the destroy deleter
/// in the C++ port. It is destroyed when dropped and cloning it copies the value with
/// `metacall_value_copy` (arrays and maps are copied deeply, functions, classes, objects,
/// futures and exceptions are shared by reference counting).
///
/// It is neither `Send` nor `Sync`, a value must be used in the thread that created it.
pub struct Value {
    ptr: NonNull<metacall_value_t>,
}

impl Value {
    /// Converts a Rust value into a MetaCall value.
    /// ```
    /// let value = metacall::Value::new(vec![1, 2, 3]).unwrap();
    /// assert_eq!(value.get::<Vec<i32>>().unwrap(), vec![1, 2, 3]);
    /// ```
    pub fn new(value: impl IntoValue) -> Result<Self> {
        value.into_value()
    }

    /// Creates a null value.
    pub fn null() -> Self {
        unsafe { Self::from_raw(metacall_value_create_null()) }
            .expect("MetaCall failed to allocate a null value")
    }

    /// Takes the ownership of a raw value, `None` if it is null.
    ///
    /// # Safety
    /// The pointer must be a valid MetaCall value that is not owned by anything else,
    /// it will be destroyed when the returned value is dropped.
    pub unsafe fn from_raw(ptr: *mut metacall_value_t) -> Option<Self> {
        NonNull::new(ptr).map(|ptr| Self { ptr })
    }

    /// Releases the ownership of the value, the caller must destroy it.
    pub fn into_raw(self) -> *mut metacall_value_t {
        let ptr = self.ptr.as_ptr();

        std::mem::forget(self);

        ptr
    }

    /// Returns the raw pointer without releasing the ownership of the value.
    pub fn as_raw(&self) -> *mut metacall_value_t {
        self.ptr.as_ptr()
    }

    /// Borrows the value, the view cannot outlive it.
    pub fn view(&self) -> ValueRef<'_> {
        unsafe { ValueRef::from_raw(self.ptr.as_ptr()) }
    }

    /// Returns the type of the value.
    pub fn ty(&self) -> ValueType {
        self.view().ty()
    }

    /// Converts a copy of the value into a Rust value, the value is not consumed.
    pub fn get<T: FromValue>(&self) -> Result<T> {
        T::from_value(self.view())
    }

    /// Converts the value into a Rust value, consuming it. Handles (functions, classes,
    /// objects...) take the ownership of the value instead of copying it.
    pub fn convert<T: FromValue>(self) -> Result<T> {
        T::from_owned(self)
    }
}

impl Clone for Value {
    fn clone(&self) -> Self {
        self.view().to_value()
    }
}

impl Drop for Value {
    fn drop(&mut self) {
        unsafe { metacall_value_destroy(self.ptr.as_ptr()) }
    }
}

impl Debug for Value {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        self.view().fmt(f)
    }
}

/// A MetaCall value borrowed from a [Value] or from MetaCall (an element of an array, the
/// argument of a callback or the value of a throwable), the same as a view in the C++ port.
/// It never destroys the value and the lifetime ties it to its owner.
#[derive(Clone, Copy)]
pub struct ValueRef<'a> {
    ptr: *mut metacall_value_t,
    owner: PhantomData<&'a Value>,
}

impl<'a> ValueRef<'a> {
    /// Borrows a raw value, a null pointer is a null value.
    ///
    /// # Safety
    /// The pointer must be null or a valid MetaCall value that lives for `'a`.
    pub unsafe fn from_raw(ptr: *mut metacall_value_t) -> Self {
        Self {
            ptr,
            owner: PhantomData,
        }
    }

    /// Returns the raw pointer, which is still owned by its owner.
    pub fn as_raw(self) -> *mut metacall_value_t {
        self.ptr
    }

    /// Returns the type of the value.
    pub fn ty(self) -> ValueType {
        if self.ptr.is_null() {
            return ValueType::Null;
        }

        unsafe { metacall_value_id(self.ptr) }.into()
    }

    /// Converts the value into a Rust value.
    pub fn get<T: FromValue>(self) -> Result<T> {
        T::from_value(self)
    }

    /// Copies the value into a value owned by Rust.
    pub fn to_value(self) -> Value {
        if self.ptr.is_null() {
            return Value::null();
        }

        unsafe { Value::from_raw(metacall_value_copy(self.ptr)) }
            .expect("MetaCall failed to copy the value")
    }

    /// Borrows the string, `None` if it is not a string or it is not valid UTF-8.
    pub fn as_str(self) -> Option<&'a str> {
        str::from_utf8(self.string_bytes()?).ok()
    }

    /// Bytes of a string without the null terminator, `None` if it is not a string.
    pub(crate) fn string_bytes(self) -> Option<&'a [u8]> {
        if self.ty() != ValueType::String {
            return None;
        }

        let data = unsafe { metacall_value_to_string(self.ptr) };

        if data.is_null() {
            return Some(&[]);
        }

        // The size of a string includes the null terminator
        let size = unsafe { metacall_value_size(self.ptr) }.saturating_sub(1);

        Some(unsafe { slice::from_raw_parts(data.cast::<u8>(), size) })
    }

    /// Borrows the elements, `None` if it is not an array.
    pub fn as_array(self) -> Option<ArrayRef<'a>> {
        if self.ty() != ValueType::Array {
            return None;
        }

        Some(unsafe { ArrayRef::new(metacall_value_to_array(self.ptr), self.ptr) })
    }

    /// Borrows the entries, `None` if it is not a map.
    pub fn as_map(self) -> Option<MapRef<'a>> {
        if self.ty() != ValueType::Map {
            return None;
        }

        Some(MapRef(unsafe {
            ArrayRef::new(metacall_value_to_map(self.ptr), self.ptr)
        }))
    }
}

impl Debug for ValueRef<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let v = self.ptr;

        match self.ty() {
            ValueType::Bool => write!(f, "{}", unsafe { metacall_value_to_bool(v) } != 0),
            ValueType::Char => write!(f, "{}", unsafe { metacall_value_to_char(v) } as u8 as char),
            ValueType::Short => write!(f, "{}", unsafe { metacall_value_to_short(v) }),
            ValueType::Int => write!(f, "{}", unsafe { metacall_value_to_int(v) }),
            ValueType::Long => write!(f, "{}", unsafe { metacall_value_to_long(v) }),
            ValueType::Float => write!(f, "{}", unsafe { metacall_value_to_float(v) }),
            ValueType::Double => write!(f, "{}", unsafe { metacall_value_to_double(v) }),
            ValueType::String => match self.string_bytes() {
                Some(bytes) => write!(f, "{:?}", String::from_utf8_lossy(bytes)),
                None => write!(f, "\"\""),
            },
            ValueType::Array => f
                .debug_list()
                .entries(self.as_array().into_iter().flatten())
                .finish(),
            ValueType::Map => f
                .debug_map()
                .entries(self.as_map().into_iter().flatten())
                .finish(),
            ValueType::Pointer => write!(f, "Pointer({:?})", unsafe { metacall_value_to_ptr(v) }),
            ValueType::Null => write!(f, "null"),
            ty => write!(f, "{:?}", ty),
        }
    }
}

/// Elements of an array borrowed from its value.
#[derive(Clone, Copy)]
pub struct ArrayRef<'a> {
    elements: &'a [*mut metacall_value_t],
}

impl<'a> ArrayRef<'a> {
    unsafe fn new(elements: *mut *mut metacall_value_t, value: *mut metacall_value_t) -> Self {
        let count = metacall_value_count(value);
        let elements = if elements.is_null() || count == 0 {
            &[]
        } else {
            slice::from_raw_parts(elements.cast_const(), count)
        };

        Self { elements }
    }

    /// Number of elements.
    pub fn len(self) -> usize {
        self.elements.len()
    }

    /// Returns `true` if there are no elements.
    pub fn is_empty(self) -> bool {
        self.elements.is_empty()
    }

    /// Borrows the element at `index`.
    pub fn get(self, index: usize) -> Option<ValueRef<'a>> {
        self.elements
            .get(index)
            .map(|element| unsafe { ValueRef::from_raw(*element) })
    }

    /// Iterates over the elements.
    pub fn iter(self) -> impl ExactSizeIterator<Item = ValueRef<'a>> {
        self.elements
            .iter()
            .map(|element| unsafe { ValueRef::from_raw(*element) })
    }
}

impl<'a> IntoIterator for ArrayRef<'a> {
    type Item = ValueRef<'a>;
    type IntoIter = Box<dyn ExactSizeIterator<Item = ValueRef<'a>> + 'a>;

    fn into_iter(self) -> Self::IntoIter {
        Box::new(self.iter())
    }
}

/// Entries of a map borrowed from its value. A MetaCall map is an array of pairs, an array of
/// two elements with the key and the value, the keys can be of any type.
#[derive(Clone, Copy)]
pub struct MapRef<'a>(ArrayRef<'a>);

impl<'a> MapRef<'a> {
    /// Number of entries.
    pub fn len(self) -> usize {
        self.0.len()
    }

    /// Returns `true` if there are no entries.
    pub fn is_empty(self) -> bool {
        self.0.is_empty()
    }

    /// Iterates over the entries, skipping the ones that are not a pair.
    pub fn iter(self) -> impl Iterator<Item = (ValueRef<'a>, ValueRef<'a>)> {
        self.0.iter().filter_map(|pair| {
            let pair = pair.as_array()?;

            Some((pair.get(0)?, pair.get(1)?))
        })
    }

    /// Borrows the value of the entry whose key is the string `key`.
    pub fn get(self, key: &str) -> Option<ValueRef<'a>> {
        self.iter()
            .find(|(entry_key, _)| entry_key.as_str() == Some(key))
            .map(|(_, value)| value)
    }
}

impl<'a> IntoIterator for MapRef<'a> {
    type Item = (ValueRef<'a>, ValueRef<'a>);
    type IntoIter = Box<dyn Iterator<Item = (ValueRef<'a>, ValueRef<'a>)> + 'a>;

    fn into_iter(self) -> Self::IntoIter {
        Box::new(self.iter())
    }
}
