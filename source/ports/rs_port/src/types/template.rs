//! MetaCall reflection types, loader type registry entries, and generic templates.

use crate::{
    call::{raw_args_ptr, IntoArgs},
    error::{CallError, ConversionError, Error, LoadError},
    ffi::{c_free, cstr_opt, probe_loader_exists, with_cstr},
    handle::{HandleInner, Tag},
    register::MetaCallType,
    runtime::RuntimeInner,
    value::{IntoValue, Value, ValueRef, ValueType},
};
use metacall_sys::{
    metacall_handle_t, metacall_handle_template, metacall_loader_type, metacall_loader_types,
    metacall_template, metacall_template_instantiate, metacall_template_parameter,
    metacall_template_size, metacall_template_t, metacall_type_t, metacall_value_create_template,
    metacall_value_create_type, metacall_value_id, metacall_value_t, metacall_value_to_template,
    metacall_value_to_type,
};
use std::{
    fmt::{self, Debug, Formatter},
    ptr,
    rc::Rc,
};

// ---------------------------------------------------------------------------
// TypeRef & Type
// ---------------------------------------------------------------------------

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

/// owned RAII handle to a `METACALL_TYPE` value. `!Send` and `!Sync`.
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

// ---------------------------------------------------------------------------
// LoaderType (entries returned by `metacall_loader_types` / `metacall_loader_type`)
// ---------------------------------------------------------------------------

/// language-side type entry registered by a MetaCall loader (`metacall_loader_type`).
///
/// owns a refcounted [`Type`] handle so it can be passed directly to [`Template::instantiate`]
/// after C's temporary type array has been freed. `!Send` and `!Sync`.
#[derive(Clone)]
pub struct LoaderType {
    name: String,
    kind: Option<ValueType>,
    ty: Type,
}

impl LoaderType {
    /// language-side name of this type (for example `"f64"`, `"number"`, `"bool"`).
    pub fn name(&self) -> &str {
        &self.name
    }

    /// MetaCall [`ValueType`] discriminant mapped to this loader type, if valid.
    pub fn kind(&self) -> Option<ValueType> {
        self.kind
    }

    /// borrows the underlying [`TypeRef`] handle.
    pub fn as_type(&self) -> TypeRef<'_> {
        self.ty.as_ref()
    }

    /// clones the underlying [`Type`] handle.
    pub fn to_type(&self) -> Type {
        self.ty.clone()
    }

    /// consumes `self` and returns the owned [`Type`] handle.
    pub fn into_type(self) -> Type {
        self.ty
    }
}

impl Debug for LoaderType {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("LoaderType")
            .field("name", &self.name)
            .field("kind", &self.kind)
            .finish()
    }
}

impl std::fmt::Display for LoaderType {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(&self.name)
    }
}

impl AsRef<str> for LoaderType {
    fn as_ref(&self) -> &str {
        &self.name
    }
}

impl PartialEq for LoaderType {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name && self.kind == other.kind
    }
}

impl Eq for LoaderType {}

impl From<LoaderType> for Type {
    fn from(lt: LoaderType) -> Self {
        lt.into_type()
    }
}

impl IntoValue for LoaderType {
    fn into_raw_value(self) -> Result<*mut metacall_value_t, ConversionError> {
        self.ty.into_raw_value()
    }
}

impl IntoValue for &LoaderType {
    fn into_raw_value(self) -> Result<*mut metacall_value_t, ConversionError> {
        (&self.ty).into_raw_value()
    }
}

impl MetaCallType for LoaderType {
    const TYPE_ID: metacall_value_id = metacall_value_id::METACALL_TYPE;
}

impl MetaCallType for &LoaderType {
    const TYPE_ID: metacall_value_id = metacall_value_id::METACALL_TYPE;
}

fn loader_type_from_c(
    entry: metacall_loader_type,
    runtime: Option<Rc<RuntimeInner>>,
) -> Result<LoaderType, ConversionError> {
    if entry.t.is_null() {
        return Err(ConversionError::InvalidValue);
    }
    // SAFETY: `entry.name` is borrowed from the loader for the lifetime of the runtime.
    let name = unsafe { cstr_opt(entry.name) }
        .map(|c| c.to_string_lossy().into_owned())
        .unwrap_or_default();
    let kind = ValueType::from_raw(entry.id);
    // SAFETY: `metacall_value_create_type` increments `entry.t`'s atomic refcount.
    let raw_val = unsafe { metacall_value_create_type(entry.t) };
    let val =
        Value::from_raw_with_runtime(raw_val, runtime).ok_or(ConversionError::AllocationFailed)?;
    Ok(LoaderType {
        name,
        kind,
        ty: Type::from_checked_value(val),
    })
}

/// queries all types registered by loader `tag` (`metacall_loader_types`).
pub(crate) fn query_loader_types(
    tag: &Tag,
    runtime: Option<Rc<RuntimeInner>>,
) -> Result<Vec<LoaderType>, Error> {
    let c_tag = tag.as_cstr().map_err(|_| LoadError::NulByte)?;
    if !probe_loader_exists(&c_tag) {
        return Err(CallError::NotFound {
            name: tag.to_string(),
        }
        .into());
    }

    let mut array: *mut metacall_loader_type = ptr::null_mut();
    let mut size: usize = 0;

    // SAFETY: `c_tag` is NUL-terminated; `array` and `size` are writable out-params.
    let status = unsafe { metacall_loader_types(c_tag.as_ptr(), &mut array, &mut size) };
    if status != 0 {
        return Err(CallError::NotFound {
            name: tag.to_string(),
        }
        .into());
    }

    struct CArrayGuard(*mut metacall_loader_type);
    impl Drop for CArrayGuard {
        fn drop(&mut self) {
            // SAFETY: `metacall_loader_types` allocates `*out_array` with C `malloc`.
            unsafe { c_free(self.0.cast()) };
        }
    }
    let _guard = CArrayGuard(array);

    if size == 0 || array.is_null() {
        return Ok(Vec::new());
    }

    // SAFETY: `array` holds `size` initialized `metacall_loader_type` entries until `_guard` drops.
    let entries = unsafe { std::slice::from_raw_parts(array, size) };
    let mut out = Vec::with_capacity(size);
    for &entry in entries {
        out.push(loader_type_from_c(entry, runtime.clone())?);
    }
    Ok(out)
}

/// queries a single named type registered by loader `tag` (`metacall_loader_type`).
pub(crate) fn query_loader_type(
    tag: &Tag,
    name: &str,
    runtime: Option<Rc<RuntimeInner>>,
) -> Result<LoaderType, Error> {
    let c_tag = tag.as_cstr().map_err(|_| LoadError::NulByte)?;
    if !probe_loader_exists(&c_tag) {
        return Err(CallError::NotFound {
            name: format!("{tag}:{name}"),
        }
        .into());
    }

    let mut out = metacall_loader_type {
        name: ptr::null(),
        id: metacall_value_id::METACALL_INVALID,
        t: ptr::null_mut(),
    };

    let status = with_cstr(name, |c_name| {
        // SAFETY: `c_tag` and `c_name` are NUL-terminated; `out` is writable.
        unsafe { metacall_loader_type(c_tag.as_ptr(), c_name, &mut out) }
    })?;
    if status != 0 {
        return Err(CallError::NotFound {
            name: format!("{tag}:{name}"),
        }
        .into());
    }

    Ok(loader_type_from_c(out, runtime)?)
}

// ---------------------------------------------------------------------------
// TemplateRef & Template
// ---------------------------------------------------------------------------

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

    /// number of template parameters (`metacall_template_size`).
    pub fn arity(self) -> usize {
        // SAFETY: raw template pointer is live for `'a`.
        unsafe { metacall_template_size(self.as_raw_template()) }
    }

    /// borrows the name of parameter `index`, or `None` if out of range or non-UTF-8.
    pub fn param_name(self, index: usize) -> Option<&'a str> {
        // SAFETY: `metacall_template_parameter` borrows a template-owned string valid for `'a`.
        let ptr = unsafe { metacall_template_parameter(self.as_raw_template(), index) };
        unsafe { cstr_opt(ptr) }.and_then(|c| c.to_str().ok())
    }

    /// collects all declared parameter names in positional order.
    pub fn param_names(self) -> Vec<&'a str> {
        (0..self.arity())
            .filter_map(|i| self.param_name(i))
            .collect()
    }

    /// instantiates this template with positional arguments (`metacall_template_instantiate`).
    ///
    /// MetaCall caches and owns the instantiated value inside the template, so the returned
    /// [`ValueRef`] borrows `'a` with zero copies and must not be destroyed separately. call
    /// `.to_owned()` or [`Self::instantiate_owned`] when you need an owned [`Value`].
    ///
    /// note: MetaCall C's `metacall_template_arguments` rejects empty argument lists (`()`) with
    /// `NULL`, surfacing as `CallError::NullReturn`.
    pub fn instantiate(self, args: impl IntoArgs) -> Result<ValueRef<'a>, Error> {
        let raw_tpl = self.as_raw_template();
        let ret = args.with_raw_args(|raw_args| {
            let ptr = raw_args_ptr(raw_args);
            let len = raw_args.len();
            // SAFETY: `raw_tpl` is valid for `'a`; `metacall_template_instantiate` borrows `args`
            // and returns a template-owned pointer (or NULL on error).
            unsafe { metacall_template_instantiate(raw_tpl, ptr, len) }
        })?;

        // SAFETY: non-null return is owned by `raw_tpl` and remains valid for `'a`.
        unsafe { ValueRef::from_raw(ret) }.ok_or_else(|| {
            CallError::NullReturn {
                name: "<template>".to_owned(),
            }
            .into()
        })
    }

    /// instantiates this template and returns an owned copy of the resulting [`Value`].
    pub fn instantiate_owned(self, args: impl IntoArgs) -> Result<Value, Error> {
        let borrowed = self.instantiate(args)?;
        Ok(borrowed.to_owned()?)
    }

    pub fn to_owned(self) -> Result<Template, ConversionError> {
        Ok(Template::from_checked_value(self.value.to_owned()?))
    }
}

impl Debug for TemplateRef<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("TemplateRef")
            .field("arity", &self.arity())
            .field("ptr", &self.as_raw_template())
            .finish()
    }
}

/// owned RAII handle to a `METACALL_TEMPLATE` value. `!Send` and `!Sync`.
///
/// # Examples
///
/// instantiated values borrow the template and cannot outlive it:
///
/// ```compile_fail
/// use metacall::{Template, ValueRef};
///
/// fn dangling(tpl: Template) -> ValueRef<'static> {
///     tpl.instantiate((1_i32,)).unwrap()
/// }
/// ```
#[derive(Clone)]
pub struct Template {
    // field order matters: `value` drops before `_handle` so the template refcount decrements
    // before its originating scoped `Handle` can call `metacall_clear`.
    value: Value,
    _handle: Option<Rc<HandleInner>>,
}

impl Template {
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

    pub fn as_ref(&self) -> TemplateRef<'_> {
        TemplateRef::from_checked_value(self.value.as_ref())
    }

    pub fn as_value_ref(&self) -> ValueRef<'_> {
        self.value.as_ref()
    }

    /// unwraps the inner [`Value`], releasing any scoped [`Handle`](crate::Handle) keepalive.
    pub fn into_value(self) -> Value {
        self.value
    }

    pub fn as_raw_template(&self) -> *mut metacall_template_t {
        self.as_ref().as_raw_template()
    }

    pub fn arity(&self) -> usize {
        self.as_ref().arity()
    }

    pub fn param_name(&self, index: usize) -> Option<&str> {
        self.as_ref().param_name(index)
    }

    pub fn param_names(&self) -> Vec<&str> {
        self.as_ref().param_names()
    }

    /// instantiates this template, borrowing the template-owned instance for `&self`.
    pub fn instantiate(&self, args: impl IntoArgs) -> Result<ValueRef<'_>, Error> {
        self.as_ref().instantiate(args)
    }

    /// instantiates this template and returns an owned [`Value`] copy.
    pub fn instantiate_owned(&self, args: impl IntoArgs) -> Result<Value, Error> {
        self.as_ref().instantiate_owned(args)
    }
}

impl Debug for Template {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("Template")
            .field("arity", &self.arity())
            .field("ptr", &self.as_raw_template())
            .finish()
    }
}

impl From<Template> for Value {
    fn from(tpl: Template) -> Self {
        tpl.into_value()
    }
}

// ---------------------------------------------------------------------------
// Scope lookup helpers
// ---------------------------------------------------------------------------

pub(crate) fn lookup_global_template(
    name: &str,
    runtime: Option<Rc<RuntimeInner>>,
) -> Result<Template, Error> {
    let raw_tpl = with_cstr(name, |c_name| {
        // SAFETY: `c_name` is NUL-terminated and runtime is initialized.
        unsafe { metacall_template(c_name) }
    })?;

    if raw_tpl.is_null() {
        return Err(CallError::NotFound {
            name: name.to_owned(),
        }
        .into());
    }

    // SAFETY: `metacall_value_create_template` increments the template's atomic refcount.
    let raw_val = unsafe { metacall_value_create_template(raw_tpl) };
    let val =
        Value::from_raw_with_runtime(raw_val, runtime).ok_or(ConversionError::AllocationFailed)?;
    Ok(Template::from_checked_value(val))
}

pub(crate) fn lookup_handle_template(
    handle_ptr: *mut metacall_handle_t,
    handle_rc: Rc<HandleInner>,
    name: &str,
    runtime: Option<Rc<RuntimeInner>>,
) -> Result<Template, Error> {
    let raw_tpl = with_cstr(name, |c_name| {
        // SAFETY: `handle_ptr` is live and `c_name` is NUL-terminated.
        unsafe { metacall_handle_template(handle_ptr, c_name) }
    })?;

    if raw_tpl.is_null() {
        return Err(CallError::NotFound {
            name: name.to_owned(),
        }
        .into());
    }

    // SAFETY: increments template refcount.
    let raw_val = unsafe { metacall_value_create_template(raw_tpl) };
    let val =
        Value::from_raw_with_runtime(raw_val, runtime).ok_or(ConversionError::AllocationFailed)?;
    Ok(Template::from_checked_value_with_handle(val, handle_rc))
}
