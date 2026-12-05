use super::object::{
    object_args, object_new, register_object_class, return_value, unregister_object_class,
};
use super::*;
use crate::wrapper::class;
use crate::{Class, FunctionType};

use std::{
    ffi::{CStr, CString},
    os::raw::{c_char, c_int},
};
#[repr(C)]
pub struct ClassInterface {
    create: extern "C" fn(OpaqueType, OpaqueType) -> c_int,
    constructor: extern "C" fn(
        OpaqueType,
        OpaqueType,
        *const c_char,
        OpaqueType,
        OpaqueTypeList,
        usize,
    ) -> OpaqueType,
    static_get: extern "C" fn(OpaqueType, OpaqueType, OpaqueType) -> OpaqueType,
    static_set: extern "C" fn(OpaqueType, OpaqueType, OpaqueType, OpaqueType) -> c_int,
    static_invoke:
        extern "C" fn(OpaqueType, OpaqueType, OpaqueType, OpaqueTypeList, usize) -> OpaqueType,
    static_await:
        extern "C" fn(OpaqueType, OpaqueType, OpaqueType, OpaqueTypeList, usize) -> OpaqueType,
    destroy: extern "C" fn(OpaqueType, OpaqueType),
}

/// Implementation of a class, the class built by the wrapper of its crate and the loader where it
/// is loaded
struct ClassImpl {
    loader_impl: OpaqueType,
    class: *mut class::Class,
}

#[no_mangle]
extern "C" fn class_rs_interface_create(_klass: OpaqueType, _class_impl: OpaqueType) -> c_int {
    0
}
#[no_mangle]
extern "C" fn class_rs_interface_constructor(
    klass: OpaqueType,
    class_impl: OpaqueType,
    name: *const c_char,
    _constructor: OpaqueType,
    class_args: OpaqueTypeList,
    size: usize,
) -> OpaqueType {
    unsafe {
        let class_impl = &*(class_impl as *const ClassImpl);
        let args = object_args(std::slice::from_raw_parts(class_args, size));
        let instance = (*class_impl.class).init(args);

        // The constructor returns an object, so the error cannot be returned as a throwable
        match instance {
            Ok(instance) => object_new(
                class_impl.loader_impl,
                name,
                instance,
                class_impl.class,
                klass,
            ),
            Err(error) => {
                eprintln!(
                    "Rust Loader: Invalid constructor call, {}: {}",
                    error.label(),
                    error.message
                );
                std::ptr::null_mut()
            }
        }
    }
}
#[no_mangle]
extern "C" fn class_rs_interface_static_set(
    _klass: OpaqueType,
    _class_impl: OpaqueType,
    _accessor: OpaqueType,
    _value: OpaqueType,
) -> c_int {
    eprintln!("Rust Loader: Class static set not implemented");
    0
}

#[no_mangle]
extern "C" fn class_rs_interface_static_get(
    _klass: OpaqueType,
    _class_impl: OpaqueType,
    _accessor: OpaqueType,
) -> OpaqueType {
    eprintln!("Rust Loader: Class static get not implemented");
    0 as OpaqueType
}

#[no_mangle]
extern "C" fn class_rs_interface_static_invoke(
    _klass: OpaqueType,
    class_impl: OpaqueType,
    method: OpaqueType,
    args_p: OpaqueTypeList,
    size: usize,
) -> OpaqueType {
    let ret = unsafe {
        let class = &*(*(class_impl as *const ClassImpl)).class;
        let args = object_args(std::slice::from_raw_parts(args_p, size));
        let name = CStr::from_ptr(method_name(method))
            .to_str()
            .expect("Unable to get method name");
        class.call(name, args)
    };
    match ret {
        Ok(ret) => unsafe { return_value(ret) },
        Err(error) => error_throwable(&error),
    }
}

#[no_mangle]
extern "C" fn class_rs_interface_static_await(
    _klass: OpaqueType,
    _class_impl: OpaqueType,
    _method: OpaqueType,
    _args_p: OpaqueTypeList,
    _size: usize,
) -> OpaqueType {
    eprintln!("Rust Loader: Class static await not implemented");
    0 as OpaqueType
}

#[no_mangle]
extern "C" fn class_rs_interface_destroy(klass: OpaqueType, class_impl: OpaqueType) {
    if class_impl.is_null() {
        return;
    }

    let class_impl = unsafe { Box::from_raw(class_impl as *mut ClassImpl) };

    if !rs_loader_destroyed(class_impl.loader_impl) {
        let class = unsafe { Box::from_raw(class_impl.class) };
        unregister_object_class(class.type_id, klass);
        drop(class);
    }
}

#[no_mangle]
pub extern "C" fn class_rs_singleton() -> *const ClassInterface {
    static SINGLETON: ClassInterface = ClassInterface {
        create: class_rs_interface_create,
        constructor: class_rs_interface_constructor,
        static_get: class_rs_interface_static_get,
        static_set: class_rs_interface_static_set,
        static_invoke: class_rs_interface_static_invoke,
        static_await: class_rs_interface_static_await,
        destroy: class_rs_interface_destroy,
    };

    &SINGLETON
}
pub struct ClassCreate {
    pub name: String,
    // Crate of the struct, it is the crate of the template for the instantiations (i.e: Point<i32>)
    pub crate_name: String,
    pub singleton: OpaqueType,
    pub class_impl: OpaqueType,
    pub class_info: Class,
}

/// Creates a MetaCall class with its constructor, attributes and methods
///
/// # Safety
/// `loader_impl` must be a valid loader implementation and the implementation and singleton
/// of `create` must be valid MetaCall pointers.
pub unsafe fn create_class(loader_impl: OpaqueType, create: ClassCreate) -> OpaqueType {
    let ClassCreate {
        name,
        crate_name,
        class_impl,
        singleton,
        class_info,
    } = create;
    let name = CString::new(name).expect("Failed to convert function name to C string");
    let class_impl = class_impl as *mut class::Class;
    let wrapper = Box::into_raw(Box::new(ClassImpl {
        loader_impl,
        class: class_impl,
    }));
    let class = unsafe { class_create(name.as_ptr(), 0, wrapper as OpaqueType, singleton) };

    // The values of the struct returned by the runtime are converted into objects of this class
    if class.is_null() {
        // The class interface is not called if the creation fails, so the implementation must be released here
        drop(unsafe { Box::from_raw(wrapper) });
    } else {
        register_object_class(
            loader_impl,
            unsafe { (*class_impl).type_id },
            class,
            class_impl,
            crate_name,
        );
    }

    // Register ctor
    if let Some(constructor) = class_info.constructor {
        let ctor = unsafe { constructor_create(constructor.args.len(), 0) };
        for (idx, arg) in constructor.args.iter().enumerate() {
            let name = CString::new(arg.name.clone())
                .expect("Failed to convert function parameter name to C string");

            unsafe { constructor_set(ctor, idx, name.as_ptr(), resolve_type(loader_impl, arg)) };
        }
        unsafe { class_register_constructor(class, ctor) };
    } else {
        // TODO: add default constructor
        eprintln!("Rust Loader: Class default constructor not implemented");
    }

    // Register attrs
    for attr in class_info.attributes.iter() {
        let name =
            CString::new(attr.name.clone()).expect("Failed to convert function name to C string");
        let attribute = unsafe {
            attribute_create(
                class,
                name.as_ptr(),
                resolve_type(loader_impl, &attr.ty),
                std::ptr::null_mut(),
                0,
                std::ptr::null_mut(),
            )
        };
        unsafe { class_register_attribute(class, attribute) };
    }

    // TODO: We don't have static attributes in rust for now.
    // for attr in class_info.static_attributes.iter() {
    //     let static_attribute = unsafe { attribute_create(class, name, ty, null, 0, null) };
    //     unsafe { class_register_static_attribute(class, static_attribute) };
    // }

    for method in class_info.methods.iter() {
        let name =
            CString::new(method.name.clone()).expect("Failed to convert function name to C string");

        // The receiver (self) is the object the method is called on, not an argument, so it must
        // not be part of the signature, otherwise every argument is cast to the previous parameter type
        let params: Vec<_> = method
            .args
            .iter()
            .filter(|param| !matches!(param.ty, FunctionType::This))
            .collect();

        let m = unsafe {
            method_create(
                class,
                name.as_ptr(),
                params.len(),
                std::ptr::null_mut(),
                0,
                0,
                std::ptr::null_mut(),
            )
        };

        let s = unsafe { method_signature(m) };

        unsafe {
            signature_set_return(s, resolve_return_type(loader_impl, method.ret.as_ref()));
        };

        for (idx, param) in params.into_iter().enumerate() {
            let name = CString::new(param.name.clone())
                .expect("Failed to convert function parameter name to C string");

            unsafe { signature_set(s, idx, name.as_ptr(), resolve_type(loader_impl, param)) };
        }
        unsafe { class_register_method(class, m) };
    }
    for method in class_info.static_methods.iter() {
        let name =
            CString::new(method.name.clone()).expect("Failed to convert function name to C string");
        let m = unsafe {
            method_create(
                class,
                name.as_ptr(),
                method.args.len(),
                std::ptr::null_mut(),
                0,
                0,
                std::ptr::null_mut(),
            )
        };

        let s = unsafe { method_signature(m) };

        unsafe {
            signature_set_return(s, resolve_return_type(loader_impl, method.ret.as_ref()));
        };

        for (idx, param) in method.args.iter().enumerate() {
            let name = CString::new(param.name.clone())
                .expect("Failed to convert function parameter name to C string");

            unsafe { signature_set(s, idx, name.as_ptr(), resolve_type(loader_impl, param)) };
        }
        unsafe { class_register_static_method(class, m) };
    }

    class
}

/// Registers a class in the scope of the context by its name
///
/// # Safety
/// `ctx` must be a valid MetaCall context and `class` must be a valid MetaCall class.
pub unsafe fn register_existing_class(ctx: OpaqueType, class: OpaqueType) {
    let sp = unsafe { context_scope(ctx) };

    unsafe {
        let v = value_create_class(class);
        if scope_define(sp, class_name(class), v) != 0 {
            value_type_destroy(v);
            // TODO: Should return error
        }
    };
}
