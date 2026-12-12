use crate::{
    bindings::{
        metacall_class, metacall_class_new, metacall_class_static_get, metacall_class_static_set,
        metacall_class_t, metacall_object_get, metacall_object_set, metacall_object_t,
        metacall_value_create_class, metacall_value_t, metacall_value_to_class,
        metacall_value_to_object, metacallv_class, metacallv_object,
    },
    call::{call_raw, call_result, Args},
    convert::{created, FromValue, IntoValue},
    error::{MetaCallError, Result},
    value::{Value, ValueType},
};
use std::ffi::{c_int, CString};

#[derive(Clone)]
/// A class of any language. Cloning it shares the class (reference counting).
pub struct MetaCallClass {
    value: Value,
}

handle_impl!(MetaCallClass, Class);

#[derive(Clone)]
/// An object of any language. Cloning it shares the object (reference counting).
pub struct MetaCallObject {
    value: Value,
}

handle_impl!(MetaCallObject, Object);

/// Gets an attribute with a getter that returns a new value owned by the caller.
fn get_attribute<R: FromValue>(
    name: &str,
    get: impl FnOnce(*const std::ffi::c_char) -> *mut metacall_value_t,
) -> Result<R> {
    let c_name = CString::new(name)?;
    let value = unsafe { Value::from_raw(get(c_name.as_ptr())) }
        .ok_or_else(|| MetaCallError::AttributeNotFound(name.to_owned()))?;

    call_result(value)
}

/// Sets an attribute with a setter that borrows the value.
fn set_attribute(
    name: &str,
    value: impl IntoValue,
    set: impl FnOnce(*const std::ffi::c_char, *mut metacall_value_t) -> c_int,
) -> Result<()> {
    let c_name = CString::new(name)?;
    let value = value.into_value()?;

    if set(c_name.as_ptr(), value.as_raw()) != 0 {
        return Err(MetaCallError::SetAttributeFailure(name.to_owned()));
    }

    Ok(())
}

impl MetaCallClass {
    /// Gets a loaded class by its name.
    pub fn from_name(name: impl AsRef<str>) -> Result<Self> {
        let name = name.as_ref();
        let c_name = CString::new(name)?;
        let class = unsafe { metacall_class(c_name.as_ptr()) };

        if class.is_null() {
            return Err(MetaCallError::ClassNotFound(name.to_owned()));
        }

        // The value holds its own reference to the class
        Ok(Self {
            value: created(unsafe { metacall_value_create_class(class) })?,
        })
    }

    fn as_class(&self) -> *mut metacall_class_t {
        unsafe { metacall_value_to_class(self.value.as_raw()) }
    }

    /// Creates an object of the class, `name` is the name of the new object.
    pub fn create_object(&self, name: impl AsRef<str>, args: impl Args) -> Result<MetaCallObject> {
        let name = name.as_ref();
        let c_name = CString::new(name)?;
        let class = self.as_class();
        let object = call_raw(args, |args, size| unsafe {
            metacall_class_new(class, c_name.as_ptr(), args, size)
        })?;

        if object.ty() == ValueType::Null {
            return Err(MetaCallError::ObjectCreationFailure(name.to_owned()));
        }

        call_result(object)
    }

    /// Gets a static attribute.
    pub fn get_attribute<R: FromValue>(&self, name: impl AsRef<str>) -> Result<R> {
        let class = self.as_class();

        get_attribute(name.as_ref(), |name| unsafe {
            metacall_class_static_get(class, name)
        })
    }

    /// Sets a static attribute.
    pub fn set_attribute(&self, name: impl AsRef<str>, value: impl IntoValue) -> Result<()> {
        let class = self.as_class();

        set_attribute(name.as_ref(), value, |name, value| unsafe {
            metacall_class_static_set(class, name, value)
        })
    }

    /// Calls a static method.
    pub fn call_method<R: FromValue>(&self, name: impl AsRef<str>, args: impl Args) -> Result<R> {
        let c_name = CString::new(name.as_ref())?;
        let class = self.as_class();

        call_result(call_raw(args, |args, size| unsafe {
            metacallv_class(class, c_name.as_ptr(), args, size)
        })?)
    }
}

impl MetaCallObject {
    fn as_object(&self) -> *mut metacall_object_t {
        unsafe { metacall_value_to_object(self.value.as_raw()) }
    }

    /// Gets an attribute.
    pub fn get_attribute<R: FromValue>(&self, name: impl AsRef<str>) -> Result<R> {
        let object = self.as_object();

        get_attribute(name.as_ref(), |name| unsafe {
            metacall_object_get(object, name)
        })
    }

    /// Sets an attribute.
    pub fn set_attribute(&self, name: impl AsRef<str>, value: impl IntoValue) -> Result<()> {
        let object = self.as_object();

        set_attribute(name.as_ref(), value, |name, value| unsafe {
            metacall_object_set(object, name, value)
        })
    }

    /// Calls a method.
    pub fn call_method<R: FromValue>(&self, name: impl AsRef<str>, args: impl Args) -> Result<R> {
        let c_name = CString::new(name.as_ref())?;
        let object = self.as_object();

        call_result(call_raw(args, |args, size| unsafe {
            metacallv_object(object, c_name.as_ptr(), args, size)
        })?)
    }
}
