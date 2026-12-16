use std::{
    ffi::{c_void, CString},
    os::raw::{c_char, c_int, c_long, c_short, c_uchar},
    path::PathBuf,
};
pub type OpaqueType = *mut c_void;
pub type OpaqueTypeList = *mut OpaqueType;
mod class;
mod function;
mod object;
mod template;
mod types;

/// Argument of a template instantiation, the value can be a type, a class,
/// a template or a constant, the template keeps its own copy of the value
#[repr(C)]
pub struct TemplateArgument {
    pub name: *const c_char,
    pub value: OpaqueType,
}

pub use function::{
    create_function_with_signature, function_rs_singleton, register_existing_function,
    register_function, FunctionCreate, FunctionInputSignature, FunctionRegistration,
};

pub use class::{class_rs_singleton, create_class, register_existing_class, ClassCreate};

pub use template::{
    const_type_check, const_value, instance_keys, register_template, template_rs_singleton,
    TemplateImpl, TemplateItem,
};

pub use types::{class_type, resolve_return_type, resolve_type};

pub struct LoaderLifecycleState {
    pub execution_paths: Vec<PathBuf>,
    pub destroy_list: Vec<super::DynlinkLibrary>,
}
impl LoaderLifecycleState {
    pub fn new(execution_paths: Vec<PathBuf>) -> LoaderLifecycleState {
        LoaderLifecycleState {
            execution_paths,
            destroy_list: vec![],
        }
    }
}
extern "C" {
    fn loader_impl_get(loader_impl: OpaqueType) -> OpaqueType;

    fn loader_initialization_register(loader_impl: OpaqueType);

    fn loader_unload_children(loader_impl: OpaqueType);

    fn loader_impl_type_define(
        loader_impl: OpaqueType,
        name: *const c_char,
        the_type: OpaqueType,
    ) -> c_int;

    fn type_create(
        type_id: c_int,
        name: *const c_char,
        type_impl: OpaqueType,
        singleton: OpaqueType,
    ) -> OpaqueType;

    fn type_name(t: OpaqueType) -> *const c_char;

    fn type_destroy(t: OpaqueType);

    fn type_index(t: OpaqueType) -> c_int;

    fn type_id_name(id: c_int) -> *const c_char;

    fn function_create(
        name: *const c_char,
        args_count: usize,
        function_impl: OpaqueType,
        singleton: OpaqueType,
    ) -> OpaqueType;

    fn signature_set(signature: OpaqueType, index: usize, name: *const c_char, t: OpaqueType);

    fn context_scope(ctx: OpaqueType) -> OpaqueType;

    fn function_name(function: OpaqueType) -> *mut c_char;

    fn function_signature(function: OpaqueType) -> OpaqueType;

    fn function_destroy(function: OpaqueType);

    fn value_create_function(function: OpaqueType) -> OpaqueType;

    pub fn value_to_function(v: OpaqueType) -> OpaqueType;

    pub fn value_to_class(v: OpaqueType) -> OpaqueType;

    pub fn value_type_destroy(v: OpaqueType);

    pub fn value_create_type(t: OpaqueType) -> OpaqueType;

    fn value_to_type(v: OpaqueType) -> OpaqueType;

    fn value_to_bool(v: OpaqueType) -> c_uchar;

    fn value_to_char(v: OpaqueType) -> c_char;

    fn value_to_short(v: OpaqueType) -> c_short;

    fn value_to_int(v: OpaqueType) -> c_int;

    fn value_to_long(v: OpaqueType) -> c_long;

    fn value_create_bool(b: c_uchar) -> OpaqueType;

    fn value_create_char(c: c_char) -> OpaqueType;

    fn value_create_short(s: c_short) -> OpaqueType;

    fn value_create_int(i: c_int) -> OpaqueType;

    fn value_create_long(l: c_long) -> OpaqueType;

    fn signature_set_return(signature: OpaqueType, t: OpaqueType);

    fn loader_impl_type(loader_impl: OpaqueType, name: *const c_char) -> OpaqueType;

    fn scope_define(scope: OpaqueType, key: *mut c_char, value: OpaqueType) -> c_int;
    fn class_create(
        name: *const c_char,
        accessor_type_id: c_int,
        class_impl: OpaqueType,
        singleton: OpaqueType,
    ) -> OpaqueType;
    pub fn value_create_class(class: OpaqueType) -> OpaqueType;

    fn class_destroy(class: OpaqueType);
    fn class_name(class: OpaqueType) -> *mut c_char;
    fn constructor_create(count: usize, visibility: c_int) -> OpaqueType;
    fn constructor_set(ctor: OpaqueType, index: usize, name: *const c_char, t: OpaqueType);
    fn class_register_constructor(class: OpaqueType, ctor: OpaqueType) -> c_int;
    fn attribute_create(
        class: OpaqueType,
        name: *const c_char,
        t: OpaqueType,
        attr_impl: OpaqueType,
        visibility: c_int,
        singleton: OpaqueType,
    ) -> OpaqueType;
    // fn class_register_static_attribute(class: OpaqueType, attr: OpaqueType) -> c_int;
    fn class_register_attribute(class: OpaqueType, attr: OpaqueType) -> c_int;
    fn accessor_attribute(accessor: OpaqueType) -> OpaqueType;
    fn attribute_name(attr: OpaqueType) -> *mut c_char;
    fn method_create(
        class: OpaqueType,
        name: *const c_char,
        args_count: usize,
        method_impl: OpaqueType,
        visibility: c_int,
        async_id: c_int,
        singleton: OpaqueType,
    ) -> OpaqueType;
    fn class_register_static_method(class: OpaqueType, method: OpaqueType) -> c_int;
    fn class_register_method(class: OpaqueType, method: OpaqueType) -> c_int;
    fn method_signature(method: OpaqueType) -> OpaqueType;
    fn method_name(method: OpaqueType) -> *mut c_char;
    fn object_create(
        name: *const c_char,
        accessor_id: c_int,
        object_impl: OpaqueType,
        singleton: OpaqueType,
        class: OpaqueType,
    ) -> OpaqueType;
    fn object_impl_get(obj: OpaqueType) -> OpaqueType;
    fn object_class_get(obj: OpaqueType) -> OpaqueType;
    fn value_create_object(obj: OpaqueType) -> OpaqueType;
    fn value_to_object(v: OpaqueType) -> OpaqueType;
    fn value_type_id(v: OpaqueType) -> c_int;
    fn value_type_copy(v: OpaqueType) -> OpaqueType;
    fn class_interface_get(klass: OpaqueType) -> OpaqueType;

    fn loader_is_destroyed(loader_impl: OpaqueType) -> i32;

    fn exception_create_const(
        message: *const c_char,
        label: *const c_char,
        code: i64,
        stacktrace: *const c_char,
    ) -> OpaqueType;

    fn value_create_exception(ex: OpaqueType) -> OpaqueType;

    fn throwable_create(v: OpaqueType) -> OpaqueType;

    fn value_create_throwable(th: OpaqueType) -> OpaqueType;

    fn template_create(
        name: *const c_char,
        template_type: c_int,
        template_impl: OpaqueType,
        singleton: OpaqueType,
    ) -> OpaqueType;

    fn template_add_parameter(tpl: OpaqueType, parameter: *const c_char) -> c_int;

    fn template_name(tpl: OpaqueType) -> *const c_char;

    fn template_type(tpl: OpaqueType) -> c_int;

    pub fn template_instantiate(
        tpl: OpaqueType,
        args: *mut TemplateArgument,
        size: usize,
    ) -> OpaqueType;

    fn value_create_template(tpl: OpaqueType) -> OpaqueType;
}

// Values of enum type_primitive_id (reflect_type_id.h)
pub const TYPE_BOOL: c_int = 0;
pub const TYPE_CHAR: c_int = 1;
pub const TYPE_SHORT: c_int = 2;
pub const TYPE_INT: c_int = 3;
pub const TYPE_LONG: c_int = 4;
pub const TYPE_FLOAT: c_int = 5;
pub const TYPE_DOUBLE: c_int = 6;
pub const TYPE_STRING: c_int = 7;
pub const TYPE_BUFFER: c_int = 8;
pub const TYPE_ARRAY: c_int = 9;
pub const TYPE_MAP: c_int = 10;
pub const TYPE_PTR: c_int = 11;
pub const TYPE_FUTURE: c_int = 12;
pub const TYPE_FUNCTION: c_int = 13;
pub const TYPE_NULL: c_int = 14;
pub const TYPE_CLASS: c_int = 15;
pub const TYPE_OBJECT: c_int = 16;
pub const TYPE_EXCEPTION: c_int = 17;
pub const TYPE_THROWABLE: c_int = 18;
pub const TYPE_TYPE: c_int = 19;
pub const TYPE_TEMPLATE: c_int = 20;

/// # Safety
/// `template_impl` and `singleton` must be valid for the template interface.
pub unsafe fn create_template(
    name: &str,
    template_type: c_int,
    template_impl: OpaqueType,
    singleton: OpaqueType,
) -> OpaqueType {
    let name = CString::new(name).expect("template name contains NUL");

    unsafe { template_create(name.as_ptr(), template_type, template_impl, singleton) }
}

/// # Safety
/// `tpl` must be a valid reflect_template.
pub unsafe fn add_template_parameter(tpl: OpaqueType, parameter: &str) -> c_int {
    let parameter = CString::new(parameter).expect("template parameter contains NUL");

    unsafe { template_add_parameter(tpl, parameter.as_ptr()) }
}

/// # Safety
/// `loader_impl` must be a valid loader implementation and `name` must
/// identify a valid MetaCall type.
pub unsafe fn get_loader_type(loader_impl: OpaqueType, name: &str) -> OpaqueType {
    let name = CString::new(name).expect("type name contains NUL");

    unsafe { loader_impl_type(loader_impl, name.as_ptr()) }
}

/// # Safety
/// `loader_impl` must be a valid initialized loader implementation pointer.
pub unsafe fn get_loader_lifecycle_state(loader_impl: OpaqueType) -> *mut LoaderLifecycleState {
    (unsafe { loader_impl_get(loader_impl) }) as *mut LoaderLifecycleState
}

/// # Safety
/// `loader_impl` must be valid and remain alive during registration.
pub unsafe fn loader_lifecycle_register(loader_impl: OpaqueType) {
    unsafe {
        loader_initialization_register(loader_impl);
    }
}

/// # Safety
/// `loader_impl` must be valid and own the children being unloaded.
pub unsafe fn loader_lifecycle_unload_children(loader_impl: OpaqueType) {
    unsafe {
        loader_unload_children(loader_impl);
    }
}

pub enum PrimitiveMetacallProtocolTypes {
    Bool = 0,
    Char = 1,
    Short = 2,
    Int = 3,
    Long = 4,
    Float = 5,
    Double = 6,
    String = 7,
    Buffer = 8,
    Array = 9,
    Map = 10,
    Pointer = 11,
    Future = 12,
    Function = 13,
    Null = 14,
    Class = 15,
    Object = 16,
}

impl From<PrimitiveMetacallProtocolTypes> for c_int {
    fn from(id: PrimitiveMetacallProtocolTypes) -> Self {
        id as c_int
    }
}

/// Creates a type and stores it in the loader, it returns null on error
///
/// # Safety
/// All pointer arguments must be valid for the duration of type registration.
pub unsafe fn define_type(
    loader_impl: OpaqueType,
    name: &str,
    type_id: impl Into<c_int>,
    type_impl: OpaqueType,
    singleton: OpaqueType,
) -> OpaqueType {
    let name = CString::new(name).expect("Failed to convert type name to C string");
    let type_id = type_id.into();

    unsafe {
        let t = type_create(type_id, name.as_ptr(), type_impl, singleton);

        if t.is_null() {
            return t;
        }

        if loader_impl_type_define(loader_impl, type_name(t), t) != 0 {
            type_destroy(t);
            return std::ptr::null_mut();
        }

        t
    }
}

/// Throwable value of an error of the Rust code, the label of the exception is the kind of the
/// error (TypeError, BorrowError or Panic) and the message describes it, as the other loaders do
/// with the errors of their runtimes (i.e: rb_loader), it returns null if it cannot be created
pub fn error_throwable(error: &crate::wrapper::class::Error) -> OpaqueType {
    // The message cannot have NUL bytes inside, it is copied as a C string
    let message = CString::new(error.message.replace('\0', "")).unwrap_or_default();
    let label = CString::new(error.label()).unwrap_or_default();

    unsafe {
        let ex = exception_create_const(message.as_ptr(), label.as_ptr(), 0, c"".as_ptr());

        if ex.is_null() {
            return std::ptr::null_mut();
        }

        let v = value_create_exception(ex);

        if v.is_null() {
            return std::ptr::null_mut();
        }

        let th = throwable_create(v);

        if th.is_null() {
            value_type_destroy(v);
            return std::ptr::null_mut();
        }

        value_create_throwable(th)
    }
}

/// The loader has been destroyed, so the implementations of its functions, classes, objects and
/// templates are not released anymore, the code of their crates may not be loaded
pub(crate) fn rs_loader_destroyed(loader_impl: OpaqueType) -> bool {
    unsafe { loader_is_destroyed(loader_impl) == 0 }
}
