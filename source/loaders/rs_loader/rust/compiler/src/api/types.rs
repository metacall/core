use super::{define_type, get_loader_type, OpaqueType, PrimitiveMetacallProtocolTypes};
use crate::{FunctionParameter, FunctionType};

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
        FunctionType::Array | FunctionType::Map => {
            let t = unsafe { get_loader_type(loader_impl, &param.rust_type) };

            if !t.is_null() {
                return t;
            }

            let id = match param.ty {
                FunctionType::Array => PrimitiveMetacallProtocolTypes::Array,
                _ => PrimitiveMetacallProtocolTypes::Map,
            };

            unsafe {
                define_type(
                    loader_impl,
                    &param.rust_type,
                    id,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                )
            }
        }
        ty => unsafe { get_loader_type(loader_impl, &ty.to_string()) },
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
