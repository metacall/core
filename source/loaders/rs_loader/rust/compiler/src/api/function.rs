use std::{ffi::CString, os::raw::c_int};

use super::*;
use crate::wrapper::class;
#[repr(C)]
pub struct FunctionInterface {
    create: extern "C" fn(OpaqueType, OpaqueType) -> c_int,
    invoke: extern "C" fn(OpaqueType, OpaqueType, OpaqueTypeList, usize) -> OpaqueType,
    r#await: extern "C" fn(
        OpaqueType,
        OpaqueType,
        OpaqueTypeList,
        usize,
        extern "C" fn(OpaqueType, OpaqueType) -> OpaqueType,
        extern "C" fn(OpaqueType, OpaqueType) -> OpaqueType,
        OpaqueType,
    ) -> OpaqueType,
    destroy: extern "C" fn(OpaqueType, OpaqueType),
}

/// Implementation of a function, the function built by the wrapper of its crate and the loader
/// where it is loaded
struct FunctionImpl {
    loader_impl: OpaqueType,
    function: *mut class::Function,
}

#[no_mangle]
extern "C" fn function_rs_interface_create(_func: OpaqueType, _func_impl: OpaqueType) -> c_int {
    0
}

#[no_mangle]
extern "C" fn function_rs_interface_invoke(
    _func: OpaqueType,
    func_impl: OpaqueType,
    args_p: OpaqueTypeList,
    size: usize,
) -> OpaqueType {
    unsafe {
        let args = object::object_args(std::slice::from_raw_parts(args_p, size));
        let function = &*(*(func_impl as *const FunctionImpl)).function;
        let res = function.invoke(args);

        // TODO: Return the error as a MetaCall exception (throwable)
        match res {
            Ok(res) => object::return_value(res),
            Err(_) => {
                eprintln!("Rust Loader: Invalid arguments when calling a function");
                std::ptr::null_mut()
            }
        }
    }
}

#[no_mangle]
extern "C" fn function_rs_interface_await(
    _func: OpaqueType,
    _func_impl: OpaqueType,
    _args: OpaqueTypeList,
    _size: usize,
    _resolve: extern "C" fn(OpaqueType, OpaqueType) -> OpaqueType,
    _reject: extern "C" fn(OpaqueType, OpaqueType) -> OpaqueType,
    _data: OpaqueType,
) -> OpaqueType {
    eprintln!("Rust Loader: Function await not implemented");
    0 as OpaqueType
}

#[no_mangle]
extern "C" fn function_rs_interface_destroy(_func: OpaqueType, func_impl: OpaqueType) {
    if func_impl.is_null() {
        return;
    }

    let function_impl = unsafe { Box::from_raw(func_impl as *mut FunctionImpl) };

    if !rs_loader_destroyed(function_impl.loader_impl) {
        drop(unsafe { Box::from_raw(function_impl.function) });
    }
}

#[no_mangle]
pub extern "C" fn function_rs_singleton() -> *const FunctionInterface {
    static SINGLETON: FunctionInterface = FunctionInterface {
        create: function_rs_interface_create,
        invoke: function_rs_interface_invoke,
        r#await: function_rs_interface_await,
        destroy: function_rs_interface_destroy,
    };

    &SINGLETON
}

pub struct FunctionCreate {
    pub name: String,
    pub args_count: usize,
    pub singleton: OpaqueType,
    // Function built by the wrapper of the crate (class::Function)
    pub function_impl: OpaqueType,
    pub loader_impl: OpaqueType,
}
pub struct FunctionInputSignature {
    pub name: String,
    pub t: OpaqueType,
}
pub struct FunctionRegistration {
    pub ctx: OpaqueType,
    pub function_create: FunctionCreate,
    pub ret: OpaqueType,
    pub input: Vec<FunctionInputSignature>,
    pub template: Option<OpaqueType>,
}

/// Creates a MetaCall function and sets its signature from the types
/// of its arguments and return value.
///
/// # Safety
/// The implementation and singleton of `create` and the types of the
/// signature must be valid MetaCall pointers.
pub unsafe fn create_function_with_signature(
    create: FunctionCreate,
    ret: OpaqueType,
    input: &[FunctionInputSignature],
) -> OpaqueType {
    let FunctionCreate {
        name,
        args_count,
        function_impl,
        singleton,
        loader_impl,
    } = create;
    let name = CString::new(name).expect("Failed to convert function name to C string");
    let function_impl = Box::into_raw(Box::new(FunctionImpl {
        loader_impl,
        function: function_impl as *mut class::Function,
    }));
    let f = unsafe {
        function_create(
            name.as_ptr(),
            args_count,
            function_impl as OpaqueType,
            singleton,
        )
    };

    if f.is_null() {
        // The function interface is not called if the creation fails, so the implementation must be released here
        drop(unsafe { Box::from_raw(function_impl) });
        return f;
    }

    let s = unsafe { function_signature(f) };

    unsafe {
        signature_set_return(s, ret);
    };

    for (index, param) in input.iter().enumerate() {
        let name = CString::new(param.name.clone())
            .expect("Failed to convert function parameter name to C string");

        unsafe { signature_set(s, index, name.as_ptr(), param.t) };
    }

    f
}

pub fn register_function(function_registration: FunctionRegistration) {
    unsafe {
        let f = create_function_with_signature(
            function_registration.function_create,
            function_registration.ret,
            &function_registration.input,
        );

        register_existing_function(function_registration.ctx, f);
    }
}

/// # Safety
/// `ctx` must be a valid MetaCall context and `function` must be a valid
/// MetaCall function.
pub unsafe fn register_existing_function(ctx: OpaqueType, function: OpaqueType) {
    let sp = context_scope(ctx);
    let name = function_name(function);

    let v = value_create_function(function);

    let result = scope_define(sp, name, v);

    if result != 0 {
        value_type_destroy(v);
    }
}
