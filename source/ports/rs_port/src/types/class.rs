//! MetaCall class and object reflection wrappers (`Class`, `ClassRef`, `Object`, `ObjectRef`).

use crate::{
    call::{check_not_throwable, decode_call_return, raw_args_ptr, wrap_call_return, IntoArgs},
    error::{CallError, ConversionError, Error},
    ffi::with_cstr,
    handle::HandleInner,
    runtime::{active_runtime_rc, RuntimeInner},
    value::{FromValueOwned, IntoValue, Value, ValueRef, ValueType},
};
use metacall_sys::{
    metacall_class_new, metacall_class_static_get, metacall_class_static_set, metacall_class_t,
    metacall_object_get, metacall_object_set, metacall_object_t, metacall_value_to_class,
    metacall_value_to_object, metacallt_class, metacallt_object, metacallv_class, metacallv_object,
};
use std::{
    fmt::{self, Debug, Formatter},
    rc::Rc,
};

// ---------------------------------------------------------------------------
// ClassRef & Class
// ---------------------------------------------------------------------------

/// zero-copy borrowed reference to a `METACALL_CLASS` value.
#[derive(Clone, Copy)]
pub struct ClassRef<'a> {
    value: ValueRef<'a>,
}

impl<'a> ClassRef<'a> {
    pub(crate) fn from_checked_value(value: ValueRef<'a>) -> Self {
        Self { value }
    }

    pub fn as_value_ref(self) -> ValueRef<'a> {
        self.value
    }

    pub fn as_raw_class(self) -> *mut metacall_class_t {
        // SAFETY: `self.value` is a live `METACALL_CLASS`.
        unsafe { metacall_value_to_class(self.value.as_raw()) }
    }

    /// instantiates an [`Object`] of this class with constructor arguments.
    ///
    /// `name` is forwarded to `metacall_class_new` (an instance identifier used by loaders that
    /// name created objects; pass `""` if the target language ignores it).
    pub fn new_object(self, name: &str, args: impl IntoArgs) -> Result<Object, Error> {
        class_new_object(self.as_raw_class(), name, args, active_runtime_rc(), None)
    }

    /// reads a static attribute from this class.
    pub fn static_get<R: FromValueOwned>(self, key: &str) -> Result<R, Error> {
        class_static_get(self.as_raw_class(), key, active_runtime_rc())
    }

    /// assigns a static attribute on this class.
    pub fn static_set(self, key: &str, value: impl IntoValue) -> Result<(), Error> {
        class_static_set(self.as_raw_class(), key, value)
    }

    /// invokes a static method on this class and converts the return value to `R`.
    pub fn call_static<R: FromValueOwned>(
        self,
        method: &str,
        args: impl IntoArgs,
    ) -> Result<R, Error> {
        let val = class_call_static_raw(self.as_raw_class(), method, args, active_runtime_rc())?;
        decode_call_return(val)
    }

    /// invokes a static method on this class and returns the raw [`Value`].
    pub fn call_static_raw(self, method: &str, args: impl IntoArgs) -> Result<Value, Error> {
        class_call_static_raw(self.as_raw_class(), method, args, active_runtime_rc())
    }

    /// invokes an overloaded static method disambiguated by `return_type` and runtime argument
    /// types (`metacallt_class`), converting the return value to `R`.
    pub fn call_static_typed<R: FromValueOwned>(
        self,
        method: &str,
        return_type: ValueType,
        args: impl IntoArgs,
    ) -> Result<R, Error> {
        let val = class_call_static_typed_raw(
            self.as_raw_class(),
            method,
            return_type,
            args,
            active_runtime_rc(),
        )?;
        decode_call_return(val)
    }

    /// invokes an overloaded static method disambiguated by `return_type` (`metacallt_class`)
    /// and returns the raw [`Value`].
    pub fn call_static_typed_raw(
        self,
        method: &str,
        return_type: ValueType,
        args: impl IntoArgs,
    ) -> Result<Value, Error> {
        class_call_static_typed_raw(
            self.as_raw_class(),
            method,
            return_type,
            args,
            active_runtime_rc(),
        )
    }

    pub fn to_owned(self) -> Result<Class, ConversionError> {
        Ok(Class::from_checked_value(self.value.to_owned()?))
    }
}

impl Debug for ClassRef<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("ClassRef")
            .field("ptr", &self.as_raw_class())
            .finish()
    }
}

/// owned RAII handle to a MetaCall class (`METACALL_CLASS`). `!Send` and `!Sync`.
#[derive(Clone)]
pub struct Class {
    // field order matters: `value` drops before `_handle` so the class refcount decrements
    // before its originating scoped `Handle` can call `metacall_clear`.
    value: Value,
    _handle: Option<Rc<HandleInner>>,
}

impl Class {
    pub(crate) fn from_checked_value(value: Value) -> Self {
        Self {
            value,
            _handle: None,
        }
    }

    pub(crate) fn from_checked_value_with_handle(value: Value, handle: Rc<HandleInner>) -> Self {
        Self {
            value,
            _handle: Some(handle),
        }
    }

    pub fn as_ref(&self) -> ClassRef<'_> {
        ClassRef::from_checked_value(self.value.as_ref())
    }

    pub fn as_value_ref(&self) -> ValueRef<'_> {
        self.value.as_ref()
    }

    /// unwraps the inner [`Value`], releasing any scoped [`Handle`](crate::Handle) keepalive.
    pub fn into_value(self) -> Value {
        self.value
    }

    pub fn as_raw_class(&self) -> *mut metacall_class_t {
        self.as_ref().as_raw_class()
    }

    /// instantiates an [`Object`] of this class with constructor arguments.
    ///
    /// `name` is forwarded to `metacall_class_new` (an instance identifier used by loaders that
    /// name created objects; pass `""` if the target language ignores it). if this class came from
    /// a scoped [`Handle`](crate::Handle), the returned object retains that keepalive.
    pub fn new_object(&self, name: &str, args: impl IntoArgs) -> Result<Object, Error> {
        class_new_object(
            self.as_raw_class(),
            name,
            args,
            self.value.runtime_rc(),
            self._handle.clone(),
        )
    }

    /// reads a static attribute from this class.
    pub fn static_get<R: FromValueOwned>(&self, key: &str) -> Result<R, Error> {
        class_static_get(self.as_raw_class(), key, self.value.runtime_rc())
    }

    /// assigns a static attribute on this class.
    pub fn static_set(&self, key: &str, value: impl IntoValue) -> Result<(), Error> {
        class_static_set(self.as_raw_class(), key, value)
    }

    /// invokes a static method on this class and converts the return value to `R`.
    pub fn call_static<R: FromValueOwned>(
        &self,
        method: &str,
        args: impl IntoArgs,
    ) -> Result<R, Error> {
        let val =
            class_call_static_raw(self.as_raw_class(), method, args, self.value.runtime_rc())?;
        decode_call_return(val)
    }

    /// invokes a static method on this class and returns the raw [`Value`].
    pub fn call_static_raw(&self, method: &str, args: impl IntoArgs) -> Result<Value, Error> {
        class_call_static_raw(self.as_raw_class(), method, args, self.value.runtime_rc())
    }

    /// invokes an overloaded static method disambiguated by `return_type` and runtime argument
    /// types (`metacallt_class`), converting the return value to `R`.
    pub fn call_static_typed<R: FromValueOwned>(
        &self,
        method: &str,
        return_type: ValueType,
        args: impl IntoArgs,
    ) -> Result<R, Error> {
        let val = class_call_static_typed_raw(
            self.as_raw_class(),
            method,
            return_type,
            args,
            self.value.runtime_rc(),
        )?;
        decode_call_return(val)
    }

    /// invokes an overloaded static method disambiguated by `return_type` (`metacallt_class`)
    /// and returns the raw [`Value`].
    pub fn call_static_typed_raw(
        &self,
        method: &str,
        return_type: ValueType,
        args: impl IntoArgs,
    ) -> Result<Value, Error> {
        class_call_static_typed_raw(
            self.as_raw_class(),
            method,
            return_type,
            args,
            self.value.runtime_rc(),
        )
    }
}

impl Debug for Class {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("Class")
            .field("ptr", &self.as_raw_class())
            .finish()
    }
}

impl From<Class> for Value {
    fn from(cls: Class) -> Self {
        cls.into_value()
    }
}

// ---------------------------------------------------------------------------
// ObjectRef & Object
// ---------------------------------------------------------------------------

/// zero-copy borrowed reference to a `METACALL_OBJECT` value.
#[derive(Clone, Copy)]
pub struct ObjectRef<'a> {
    value: ValueRef<'a>,
}

impl<'a> ObjectRef<'a> {
    pub(crate) fn from_checked_value(value: ValueRef<'a>) -> Self {
        Self { value }
    }

    pub fn as_value_ref(self) -> ValueRef<'a> {
        self.value
    }

    pub fn as_raw_object(self) -> *mut metacall_object_t {
        // SAFETY: `self.value` is a live `METACALL_OBJECT`.
        unsafe { metacall_value_to_object(self.value.as_raw()) }
    }

    /// reads an attribute from this object.
    pub fn get<R: FromValueOwned>(self, key: &str) -> Result<R, Error> {
        object_get(self.as_raw_object(), key, active_runtime_rc())
    }

    /// assigns an attribute on this object.
    pub fn set(self, key: &str, value: impl IntoValue) -> Result<(), Error> {
        object_set(self.as_raw_object(), key, value)
    }

    /// invokes a method on this object and converts the return value to `R`.
    pub fn call<R: FromValueOwned>(self, method: &str, args: impl IntoArgs) -> Result<R, Error> {
        let val = object_call_raw(self.as_raw_object(), method, args, active_runtime_rc())?;
        decode_call_return(val)
    }

    /// invokes a method on this object and returns the raw [`Value`].
    pub fn call_raw(self, method: &str, args: impl IntoArgs) -> Result<Value, Error> {
        object_call_raw(self.as_raw_object(), method, args, active_runtime_rc())
    }

    /// invokes an overloaded method disambiguated by `return_type` and runtime argument types
    /// (`metacallt_object`), converting the return value to `R`.
    pub fn call_typed<R: FromValueOwned>(
        self,
        method: &str,
        return_type: ValueType,
        args: impl IntoArgs,
    ) -> Result<R, Error> {
        let val = object_call_typed_raw(
            self.as_raw_object(),
            method,
            return_type,
            args,
            active_runtime_rc(),
        )?;
        decode_call_return(val)
    }

    /// invokes an overloaded method disambiguated by `return_type` (`metacallt_object`) and
    /// returns the raw [`Value`].
    pub fn call_typed_raw(
        self,
        method: &str,
        return_type: ValueType,
        args: impl IntoArgs,
    ) -> Result<Value, Error> {
        object_call_typed_raw(
            self.as_raw_object(),
            method,
            return_type,
            args,
            active_runtime_rc(),
        )
    }

    pub fn to_owned(self) -> Result<Object, ConversionError> {
        Ok(Object::from_checked_value(self.value.to_owned()?))
    }
}

impl Debug for ObjectRef<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("ObjectRef")
            .field("ptr", &self.as_raw_object())
            .finish()
    }
}

/// owned RAII handle to a MetaCall object (`METACALL_OBJECT`).
///
/// `!Send` and `!Sync`.
///
/// # Examples
///
/// ```compile_fail
/// fn assert_send<T: Send>() {}
/// assert_send::<metacall::Object>();
/// ```
#[derive(Clone)]
pub struct Object {
    // field order matters: `value` drops before `_handle` so the object refcount decrements
    // before its originating scoped `Handle` can call `metacall_clear`.
    value: Value,
    _handle: Option<Rc<HandleInner>>,
}

impl Object {
    pub(crate) fn from_checked_value(value: Value) -> Self {
        Self {
            value,
            _handle: None,
        }
    }

    pub(crate) fn from_checked_value_with_handle(
        value: Value,
        handle: Option<Rc<HandleInner>>,
    ) -> Self {
        Self {
            value,
            _handle: handle,
        }
    }

    pub fn as_ref(&self) -> ObjectRef<'_> {
        ObjectRef::from_checked_value(self.value.as_ref())
    }

    pub fn as_value_ref(&self) -> ValueRef<'_> {
        self.value.as_ref()
    }

    /// unwraps the inner [`Value`], releasing any scoped [`Handle`](crate::Handle) keepalive.
    pub fn into_value(self) -> Value {
        self.value
    }

    pub fn as_raw_object(&self) -> *mut metacall_object_t {
        self.as_ref().as_raw_object()
    }

    /// reads an attribute from this object.
    pub fn get<R: FromValueOwned>(&self, key: &str) -> Result<R, Error> {
        object_get(self.as_raw_object(), key, self.value.runtime_rc())
    }

    /// assigns an attribute on this object.
    pub fn set(&self, key: &str, value: impl IntoValue) -> Result<(), Error> {
        object_set(self.as_raw_object(), key, value)
    }

    /// invokes a method on this object and converts the return value to `R`.
    pub fn call<R: FromValueOwned>(&self, method: &str, args: impl IntoArgs) -> Result<R, Error> {
        let val = object_call_raw(self.as_raw_object(), method, args, self.value.runtime_rc())?;
        decode_call_return(val)
    }

    /// invokes a method on this object and returns the raw [`Value`].
    pub fn call_raw(&self, method: &str, args: impl IntoArgs) -> Result<Value, Error> {
        object_call_raw(self.as_raw_object(), method, args, self.value.runtime_rc())
    }

    /// invokes an overloaded method disambiguated by `return_type` and runtime argument types
    /// (`metacallt_object`), converting the return value to `R`.
    pub fn call_typed<R: FromValueOwned>(
        &self,
        method: &str,
        return_type: ValueType,
        args: impl IntoArgs,
    ) -> Result<R, Error> {
        let val = object_call_typed_raw(
            self.as_raw_object(),
            method,
            return_type,
            args,
            self.value.runtime_rc(),
        )?;
        decode_call_return(val)
    }

    /// invokes an overloaded method disambiguated by `return_type` (`metacallt_object`) and
    /// returns the raw [`Value`].
    pub fn call_typed_raw(
        &self,
        method: &str,
        return_type: ValueType,
        args: impl IntoArgs,
    ) -> Result<Value, Error> {
        object_call_typed_raw(
            self.as_raw_object(),
            method,
            return_type,
            args,
            self.value.runtime_rc(),
        )
    }
}

impl Debug for Object {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("Object")
            .field("ptr", &self.as_raw_object())
            .finish()
    }
}

impl From<Object> for Value {
    fn from(obj: Object) -> Self {
        obj.into_value()
    }
}

// ---------------------------------------------------------------------------
// Internal FFI helpers
// ---------------------------------------------------------------------------

fn class_new_object(
    cls: *mut metacall_class_t,
    name: &str,
    args: impl IntoArgs,
    runtime: Option<Rc<RuntimeInner>>,
    handle: Option<Rc<HandleInner>>,
) -> Result<Object, Error> {
    let raw = with_cstr(name, |c_name| {
        args.with_raw_args(|raw_args| {
            let ptr = raw_args_ptr(raw_args);
            let len = raw_args.len();
            // SAFETY: `cls` is valid, `c_name` is NUL-terminated, and `ArgsGuard` destroys
            // `raw_args` after `metacall_class_new` returns.
            unsafe { metacall_class_new(cls, c_name, ptr, len) }
        })
    })??;

    let val = wrap_call_return(raw, name, runtime)?;
    let val = check_not_throwable(val)?;
    if val.kind() == Some(ValueType::Object) {
        Ok(Object::from_checked_value_with_handle(val, handle))
    } else {
        Err(ConversionError::TypeMismatch {
            expected: "object",
            actual: val.kind(),
        }
        .into())
    }
}

fn class_static_get<R: FromValueOwned>(
    cls: *mut metacall_class_t,
    key: &str,
    runtime: Option<Rc<RuntimeInner>>,
) -> Result<R, Error> {
    let raw = with_cstr(key, |c_key| unsafe {
        metacall_class_static_get(cls, c_key)
    })?;
    let val =
        Value::from_raw_with_runtime(raw, runtime).ok_or_else(|| CallError::AttributeNotFound {
            key: key.to_owned(),
        })?;
    decode_call_return(val)
}

fn class_static_set(
    cls: *mut metacall_class_t,
    key: &str,
    value: impl IntoValue,
) -> Result<(), Error> {
    // RAII `Value` destroys the temporary C value even when `metacall_class_static_set` errors.
    let val = value.into_value()?;
    let status = with_cstr(key, |c_key| unsafe {
        metacall_class_static_set(cls, c_key, val.as_raw())
    })?;
    if status == 0 {
        Ok(())
    } else {
        Err(CallError::AttributeSetFailed {
            key: key.to_owned(),
        }
        .into())
    }
}

fn class_call_static_raw(
    cls: *mut metacall_class_t,
    method: &str,
    args: impl IntoArgs,
    runtime: Option<Rc<RuntimeInner>>,
) -> Result<Value, Error> {
    let ret = with_cstr(method, |c_method| {
        args.with_raw_args(|raw_args| {
            let ptr = raw_args_ptr(raw_args);
            let len = raw_args.len();
            // SAFETY: `ArgsGuard` destroys post-call `raw_args` after any in-place casts.
            unsafe { metacallv_class(cls, c_method, ptr, len) }
        })
    })??;
    wrap_call_return(ret, method, runtime)
}

fn class_call_static_typed_raw(
    cls: *mut metacall_class_t,
    method: &str,
    return_type: ValueType,
    args: impl IntoArgs,
    runtime: Option<Rc<RuntimeInner>>,
) -> Result<Value, Error> {
    let ret = with_cstr(method, |c_method| {
        args.with_raw_args(|raw_args| {
            let ptr = raw_args_ptr(raw_args);
            let len = raw_args.len();
            // SAFETY: `metacallt_class` borrows `raw_args`; `ArgsGuard` destroys them on exit.
            unsafe { metacallt_class(cls, c_method, return_type.to_raw(), ptr, len) }
        })
    })??;
    wrap_call_return(ret, method, runtime)
}

fn object_get<R: FromValueOwned>(
    obj: *mut metacall_object_t,
    key: &str,
    runtime: Option<Rc<RuntimeInner>>,
) -> Result<R, Error> {
    let raw = with_cstr(key, |c_key| unsafe { metacall_object_get(obj, c_key) })?;
    let val =
        Value::from_raw_with_runtime(raw, runtime).ok_or_else(|| CallError::AttributeNotFound {
            key: key.to_owned(),
        })?;
    decode_call_return(val)
}

fn object_set(obj: *mut metacall_object_t, key: &str, value: impl IntoValue) -> Result<(), Error> {
    // RAII `Value` destroys the temporary C value even when `metacall_object_set` errors.
    let val = value.into_value()?;
    let status = with_cstr(key, |c_key| unsafe {
        metacall_object_set(obj, c_key, val.as_raw())
    })?;
    if status == 0 {
        Ok(())
    } else {
        Err(CallError::AttributeSetFailed {
            key: key.to_owned(),
        }
        .into())
    }
}

fn object_call_raw(
    obj: *mut metacall_object_t,
    method: &str,
    args: impl IntoArgs,
    runtime: Option<Rc<RuntimeInner>>,
) -> Result<Value, Error> {
    let ret = with_cstr(method, |c_method| {
        args.with_raw_args(|raw_args| {
            let ptr = raw_args_ptr(raw_args);
            let len = raw_args.len();
            // SAFETY: `ArgsGuard` destroys post-call `raw_args` after any in-place casts.
            unsafe { metacallv_object(obj, c_method, ptr, len) }
        })
    })??;
    wrap_call_return(ret, method, runtime)
}

fn object_call_typed_raw(
    obj: *mut metacall_object_t,
    method: &str,
    return_type: ValueType,
    args: impl IntoArgs,
    runtime: Option<Rc<RuntimeInner>>,
) -> Result<Value, Error> {
    let ret = with_cstr(method, |c_method| {
        args.with_raw_args(|raw_args| {
            let ptr = raw_args_ptr(raw_args);
            let len = raw_args.len();
            // SAFETY: `metacallt_object` borrows `raw_args`; `ArgsGuard` destroys them on exit.
            unsafe { metacallt_object(obj, c_method, return_type.to_raw(), ptr, len) }
        })
    })??;
    wrap_call_return(ret, method, runtime)
}
