use super::{define_type, get_loader_type, type_index, OpaqueType, PrimitiveMetacallProtocolTypes};
use crate::{FunctionParameter, FunctionType};
use std::os::raw::c_int;

/// Resolves the type of a parameter of a signature, the signatures of the instantiations of the
/// templates are obtained from the compiler, so they have no generics, it returns null if the
/// type is not registered
///
/// # Safety
/// `loader_impl` must be a valid loader implementation.
pub unsafe fn resolve_type(loader_impl: OpaqueType, param: &FunctionParameter) -> OpaqueType {
    match &param.ty {
        // Containers (i.e: std::vec::Vec<i32>) are created the first time they are needed, only
        // the instances are stored in the loader, by the name printed by the compiler
        FunctionType::Array => unsafe {
            get_or_define_type(
                loader_impl,
                &param.rust_type,
                PrimitiveMetacallProtocolTypes::Array.into(),
            )
        },
        FunctionType::Map => unsafe {
            get_or_define_type(
                loader_impl,
                &param.rust_type,
                PrimitiveMetacallProtocolTypes::Map.into(),
            )
        },
        // Pointers (i.e: *mut i32) are created the first time they are needed like the containers,
        // so the type of the pointee is kept
        FunctionType::Ptr => unsafe {
            get_or_define_type(
                loader_impl,
                &param.rust_type,
                PrimitiveMetacallProtocolTypes::Pointer.into(),
            )
        },
        // Optional values (i.e: std::option::Option<i32>) have the type of their value, the null
        // value is None, they are created the first time they are needed like the containers
        FunctionType::Option => {
            let value = match param.type_args.as_slice() {
                [value] => unsafe { resolve_type(loader_impl, value) },
                _ => return std::ptr::null_mut(),
            };

            if value.is_null() {
                return std::ptr::null_mut();
            }

            unsafe { get_or_define_type(loader_impl, &param.rust_type, type_index(value)) }
        }
        // Structs (i.e: Inner) are classes, the values are objects
        FunctionType::Class(name) => unsafe { class_type(loader_impl, name) },
        ty => unsafe { get_loader_type(loader_impl, &ty.to_string()) },
    }
}

/// Type of the objects of a class (i.e: Inner), it has the name of the class and it is created
/// the first time it is needed like the containers
///
/// # Safety
/// `loader_impl` must be a valid loader implementation.
pub unsafe fn class_type(loader_impl: OpaqueType, name: &str) -> OpaqueType {
    unsafe {
        get_or_define_type(
            loader_impl,
            name,
            PrimitiveMetacallProtocolTypes::Object.into(),
        )
    }
}

/// Gets the type stored in the loader with this name, or creates it the first time
unsafe fn get_or_define_type(loader_impl: OpaqueType, name: &str, id: c_int) -> OpaqueType {
    let t = unsafe { get_loader_type(loader_impl, name) };

    if !t.is_null() {
        return t;
    }

    unsafe {
        define_type(
            loader_impl,
            name,
            id,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    }
}

/// Resolves the return type of a signature, the signatures without return type return the unit type
///
/// # Safety
/// `loader_impl` must be a valid loader implementation.
pub unsafe fn resolve_return_type(
    loader_impl: OpaqueType,
    ret: Option<&FunctionParameter>,
) -> OpaqueType {
    match ret {
        Some(ret) => unsafe { resolve_type(loader_impl, ret) },
        None => unsafe { get_loader_type(loader_impl, "()") },
    }
}
