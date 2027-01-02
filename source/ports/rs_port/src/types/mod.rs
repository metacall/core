//! first-class MetaCall reflection wrappers (`Function`, `Class`, `Object`, `Exception`,
//! `Throwable`, `Pointer`, plus minimal RAII shells for `Future`, `Type`, and `Template`).

mod class;
mod exception;
mod function;
mod pointer;

pub use class::{Class, ClassRef, Object, ObjectRef};
pub use exception::{Exception, ExceptionRef, Throwable, ThrowableRef};
pub use function::{Function, FunctionRef, Signature, TypedFunction};
pub use pointer::Pointer;

use crate::{
    error::ConversionError,
    value::{Value, ValueRef},
};
use metacall_sys::{
    metacall_future_t, metacall_template_t, metacall_type_t, metacall_value_to_future,
    metacall_value_to_template, metacall_value_to_type,
};
use std::fmt::{self, Debug, Formatter};

/// zero-copy borrowed reference to a `METACALL_FUTURE` value.
#[derive(Clone, Copy)]
pub struct FutureRef<'a> {
    value: ValueRef<'a>,
}

impl<'a> FutureRef<'a> {
    pub(crate) fn from_checked_value(value: ValueRef<'a>) -> Self {
        Self { value }
    }

    pub fn as_value_ref(self) -> ValueRef<'a> {
        self.value
    }

    pub fn as_raw_future(self) -> *mut metacall_future_t {
        // SAFETY: `self.value` is a live `METACALL_FUTURE`.
        unsafe { metacall_value_to_future(self.value.as_raw()) }
    }

    pub fn to_owned(self) -> Result<Future, ConversionError> {
        Ok(Future::from_checked_value(self.value.to_owned()?))
    }
}

impl Debug for FutureRef<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("FutureRef")
            .field("ptr", &self.as_raw_future())
            .finish()
    }
}

/// owned RAII handle to a `METACALL_FUTURE` value.
///
/// `!Send` and `!Sync`. native `std::future::Future` polling and callback APIs are added in the
/// async follow-up PR without changing this representation.
#[derive(Clone)]
pub struct Future(Value);

impl Future {
    pub(crate) fn from_checked_value(value: Value) -> Self {
        Self(value)
    }

    pub fn as_ref(&self) -> FutureRef<'_> {
        FutureRef::from_checked_value(self.0.as_ref())
    }

    pub fn as_value_ref(&self) -> ValueRef<'_> {
        self.0.as_ref()
    }

    pub fn into_value(self) -> Value {
        self.0
    }

    pub fn as_raw_future(&self) -> *mut metacall_future_t {
        self.as_ref().as_raw_future()
    }
}

impl Debug for Future {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("Future")
            .field("ptr", &self.as_raw_future())
            .finish()
    }
}

impl From<Future> for Value {
    fn from(fut: Future) -> Self {
        fut.into_value()
    }
}

/// zero-copy borrowed reference to a `METACALL_TYPE` value.
#[derive(Clone, Copy)]
pub struct TypeRef<'a> {
    value: ValueRef<'a>,
}

impl<'a> TypeRef<'a> {
    pub(crate) fn from_checked_value(value: ValueRef<'a>) -> Self {
        Self { value }
    }

    pub fn as_value_ref(self) -> ValueRef<'a> {
        self.value
    }

    pub fn as_raw_type(self) -> *mut metacall_type_t {
        // SAFETY: `self.value` is a live `METACALL_TYPE`.
        unsafe { metacall_value_to_type(self.value.as_raw()) }
    }

    pub fn to_owned(self) -> Result<Type, ConversionError> {
        Ok(Type::from_checked_value(self.value.to_owned()?))
    }
}

impl Debug for TypeRef<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("TypeRef")
            .field("ptr", &self.as_raw_type())
            .finish()
    }
}

/// owned RAII handle to a `METACALL_TYPE` value.
#[derive(Clone)]
pub struct Type(Value);

impl Type {
    pub(crate) fn from_checked_value(value: Value) -> Self {
        Self(value)
    }

    pub fn as_ref(&self) -> TypeRef<'_> {
        TypeRef::from_checked_value(self.0.as_ref())
    }

    pub fn as_value_ref(&self) -> ValueRef<'_> {
        self.0.as_ref()
    }

    pub fn into_value(self) -> Value {
        self.0
    }

    pub fn as_raw_type(&self) -> *mut metacall_type_t {
        self.as_ref().as_raw_type()
    }
}

impl Debug for Type {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("Type")
            .field("ptr", &self.as_raw_type())
            .finish()
    }
}

impl From<Type> for Value {
    fn from(ty: Type) -> Self {
        ty.into_value()
    }
}

/// zero-copy borrowed reference to a `METACALL_TEMPLATE` value.
#[derive(Clone, Copy)]
pub struct TemplateRef<'a> {
    value: ValueRef<'a>,
}

impl<'a> TemplateRef<'a> {
    pub(crate) fn from_checked_value(value: ValueRef<'a>) -> Self {
        Self { value }
    }

    pub fn as_value_ref(self) -> ValueRef<'a> {
        self.value
    }

    pub fn as_raw_template(self) -> *mut metacall_template_t {
        // SAFETY: `self.value` is a live `METACALL_TEMPLATE`.
        unsafe { metacall_value_to_template(self.value.as_raw()) }
    }

    pub fn to_owned(self) -> Result<Template, ConversionError> {
        Ok(Template::from_checked_value(self.value.to_owned()?))
    }
}

impl Debug for TemplateRef<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("TemplateRef")
            .field("ptr", &self.as_raw_template())
            .finish()
    }
}

/// owned RAII handle to a `METACALL_TEMPLATE` value.
#[derive(Clone)]
pub struct Template(Value);

impl Template {
    pub(crate) fn from_checked_value(value: Value) -> Self {
        Self(value)
    }

    pub fn as_ref(&self) -> TemplateRef<'_> {
        TemplateRef::from_checked_value(self.0.as_ref())
    }

    pub fn as_value_ref(&self) -> ValueRef<'_> {
        self.0.as_ref()
    }

    pub fn into_value(self) -> Value {
        self.0
    }

    pub fn as_raw_template(&self) -> *mut metacall_template_t {
        self.as_ref().as_raw_template()
    }
}

impl Debug for Template {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("Template")
            .field("ptr", &self.as_raw_template())
            .finish()
    }
}

impl From<Template> for Value {
    fn from(tpl: Template) -> Self {
        tpl.into_value()
    }
}
