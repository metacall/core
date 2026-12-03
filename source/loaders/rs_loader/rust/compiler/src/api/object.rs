use crate::wrapper::class::{self, Class, Instance};

use super::*;
use std::{ffi::CStr, os::raw::c_int};
#[repr(C)]
pub struct ObjectInterface {
    create: extern "C" fn(OpaqueType, OpaqueType) -> c_int,
    get: extern "C" fn(OpaqueType, OpaqueType, OpaqueType) -> OpaqueType,
    set: extern "C" fn(OpaqueType, OpaqueType, OpaqueType, OpaqueType) -> c_int,
    method_invoke:
        extern "C" fn(OpaqueType, OpaqueType, OpaqueType, OpaqueTypeList, usize) -> OpaqueType,
    method_await:
        extern "C" fn(OpaqueType, OpaqueType, OpaqueType, OpaqueTypeList, usize) -> OpaqueType,
    destructor: extern "C" fn(OpaqueType, OpaqueType) -> c_int,
    destroy: extern "C" fn(OpaqueType, OpaqueType),
}

#[repr(C)]
pub struct Object {
    pub instance: Instance,
    pub class: *mut Class,
}

#[no_mangle]
extern "C" fn object_rs_interface_create(_object: OpaqueType, _object_impl: OpaqueType) -> c_int {
    0
}

#[no_mangle]
extern "C" fn object_rs_interface_set(
    _object: OpaqueType,
    object_impl: OpaqueType,
    accessor: OpaqueType,
    value: OpaqueType,
) -> c_int {
    unsafe {
        let object_impl_ptr = object_impl as *mut object::Object;
        let mut obj = Box::from_raw(object_impl_ptr);
        let class = Box::from_raw(obj.class);
        let name = CStr::from_ptr(attribute_name(accessor_attribute(accessor)))
            .to_str()
            .expect("Unable to get attr name");
        let ret = obj.instance.set_attr(name, value, &class);

        std::mem::forget(class);
        std::mem::forget(obj);

        match ret {
            Ok(()) => 0,
            Err(error) => {
                // The setter returns a status, so the error cannot be returned
                class::error_print(error);
                1
            }
        }
    }
}

#[no_mangle]
extern "C" fn object_rs_interface_get(
    _object: OpaqueType,
    object_impl: OpaqueType,
    accessor: OpaqueType,
) -> OpaqueType {
    let ret = unsafe {
        let object_impl_ptr = object_impl as *mut object::Object;
        let obj = Box::from_raw(object_impl_ptr);
        let class = Box::from_raw(obj.class);
        let name = CStr::from_ptr(attribute_name(accessor_attribute(accessor)))
            .to_str()
            .expect("Unable to get attr name");
        let ret = obj.instance.get_attr(name, &class);

        std::mem::forget(class);
        std::mem::forget(obj);
        ret
    };

    // The error is a throwable value, so it is returned as the result of the call
    ret.unwrap_or_else(|error| error)
}

#[no_mangle]
extern "C" fn object_rs_interface_method_invoke(
    _object: OpaqueType,
    object_impl: OpaqueType,
    method: OpaqueType,
    args_p: OpaqueTypeList,
    size: usize,
) -> OpaqueType {
    let ret = unsafe {
        let object_impl_ptr = object_impl as *mut object::Object;
        let obj = Box::from_raw(object_impl_ptr);
        let class = Box::from_raw(obj.class);
        let args = std::slice::from_raw_parts(args_p, size).to_vec();
        let name = CStr::from_ptr(method_name(method))
            .to_str()
            .expect("Unable to get method name");
        let ret = obj.instance.call(name, args, &class);

        std::mem::forget(class);
        std::mem::forget(obj);
        ret
    };

    // The error is a throwable value, so it is returned as the result of the call
    ret.unwrap_or_else(|error| error)
}

#[no_mangle]
extern "C" fn object_rs_interface_method_await(
    _object: OpaqueType,
    _object_impl: OpaqueType,
    _method: OpaqueType,
    _args_p: OpaqueTypeList,
    _size: usize,
) -> OpaqueType {
    eprintln!("Rust Loader: Object await not implemented");
    0 as OpaqueType
}
#[no_mangle]
extern "C" fn object_rs_interface_destructor(
    _object: OpaqueType,
    _object_impl: OpaqueType,
) -> c_int {
    eprintln!("Rust Loader: Object destructor not implemented");
    0
}

#[no_mangle]
extern "C" fn object_rs_interface_destroy(_object: OpaqueType, object_impl: OpaqueType) {
    if !rs_loader_destroyed() && !object_impl.is_null() {
        unsafe {
            let object = Box::from_raw(object_impl as *mut Object);
            drop(object);
        }
    }
}

#[no_mangle]
pub extern "C" fn object_rs_singleton() -> *const ObjectInterface {
    static SINGLETON: ObjectInterface = ObjectInterface {
        create: object_rs_interface_create,
        get: object_rs_interface_get,
        set: object_rs_interface_set,
        method_invoke: object_rs_interface_method_invoke,
        method_await: object_rs_interface_method_await,
        destructor: object_rs_interface_destructor,
        destroy: object_rs_interface_destroy,
    };

    &SINGLETON
}
