use compiler::api::{self, PrimitiveMetacallProtocolTypes};

use std::os::raw::c_void;

#[no_mangle]
/// # Safety
/// `loader_impl` must be a valid pointer supplied by MetaCall.
pub unsafe extern "C" fn rs_loader_impl_initialize(
    loader_impl: *mut c_void,
    _config: *mut c_void,
) -> *mut c_void {
    // Add current_dir to execution path to allow relative search path
    let search_paths = vec![std::env::current_dir().expect("Unable to get current dir")];
    let boxed_loader_lifecycle_state = Box::new(api::LoaderLifecycleState::new(search_paths));

    compiler::initialize();

    unsafe {
        api::define_type(
            loader_impl,
            "bool",
            PrimitiveMetacallProtocolTypes::Bool,
            std::ptr::null_mut::<c_void>(),
            std::ptr::null_mut::<c_void>(),
        );
        api::define_type(
            loader_impl,
            "i8",
            PrimitiveMetacallProtocolTypes::Char,
            std::ptr::null_mut::<c_void>(),
            std::ptr::null_mut::<c_void>(),
        );
        api::define_type(
            loader_impl,
            "i16",
            PrimitiveMetacallProtocolTypes::Short,
            std::ptr::null_mut::<c_void>(),
            std::ptr::null_mut::<c_void>(),
        );
        api::define_type(
            loader_impl,
            "i32",
            PrimitiveMetacallProtocolTypes::Int,
            std::ptr::null_mut::<c_void>(),
            std::ptr::null_mut::<c_void>(),
        );
        api::define_type(
            loader_impl,
            "i64",
            PrimitiveMetacallProtocolTypes::Long,
            std::ptr::null_mut::<c_void>(),
            std::ptr::null_mut::<c_void>(),
        );
        // The integers without an equivalent in MetaCall use the type that contains them,
        // the conversion panics if a value does not fit (i.e: a negative value into an unsigned)
        api::define_type(
            loader_impl,
            "isize",
            PrimitiveMetacallProtocolTypes::Long,
            std::ptr::null_mut::<c_void>(),
            std::ptr::null_mut::<c_void>(),
        );
        api::define_type(
            loader_impl,
            "i128",
            PrimitiveMetacallProtocolTypes::Long,
            std::ptr::null_mut::<c_void>(),
            std::ptr::null_mut::<c_void>(),
        );
        api::define_type(
            loader_impl,
            "u8",
            PrimitiveMetacallProtocolTypes::Short,
            std::ptr::null_mut::<c_void>(),
            std::ptr::null_mut::<c_void>(),
        );
        api::define_type(
            loader_impl,
            "u16",
            PrimitiveMetacallProtocolTypes::Int,
            std::ptr::null_mut::<c_void>(),
            std::ptr::null_mut::<c_void>(),
        );
        api::define_type(
            loader_impl,
            "u32",
            PrimitiveMetacallProtocolTypes::Long,
            std::ptr::null_mut::<c_void>(),
            std::ptr::null_mut::<c_void>(),
        );
        api::define_type(
            loader_impl,
            "u64",
            PrimitiveMetacallProtocolTypes::Long,
            std::ptr::null_mut::<c_void>(),
            std::ptr::null_mut::<c_void>(),
        );
        api::define_type(
            loader_impl,
            "u128",
            PrimitiveMetacallProtocolTypes::Long,
            std::ptr::null_mut::<c_void>(),
            std::ptr::null_mut::<c_void>(),
        );
        api::define_type(
            loader_impl,
            "usize",
            PrimitiveMetacallProtocolTypes::Long,
            std::ptr::null_mut::<c_void>(),
            std::ptr::null_mut::<c_void>(),
        );
        // A char is a Unicode scalar value (code point)
        api::define_type(
            loader_impl,
            "char",
            PrimitiveMetacallProtocolTypes::Int,
            std::ptr::null_mut::<c_void>(),
            std::ptr::null_mut::<c_void>(),
        );
        api::define_type(
            loader_impl,
            "f32",
            PrimitiveMetacallProtocolTypes::Float,
            std::ptr::null_mut::<c_void>(),
            std::ptr::null_mut::<c_void>(),
        );
        api::define_type(
            loader_impl,
            "f64",
            PrimitiveMetacallProtocolTypes::Double,
            std::ptr::null_mut::<c_void>(),
            std::ptr::null_mut::<c_void>(),
        );
        api::define_type(
            loader_impl,
            "Ptr",
            PrimitiveMetacallProtocolTypes::Pointer,
            std::ptr::null_mut::<c_void>(),
            std::ptr::null_mut::<c_void>(),
        );
        api::define_type(
            loader_impl,
            "String",
            PrimitiveMetacallProtocolTypes::String,
            std::ptr::null_mut::<c_void>(),
            std::ptr::null_mut::<c_void>(),
        );
        // The null type of Rust is the unit type
        api::define_type(
            loader_impl,
            "()",
            PrimitiveMetacallProtocolTypes::Null,
            std::ptr::null_mut::<c_void>(),
            std::ptr::null_mut::<c_void>(),
        );
    }

    // Register initialization
    unsafe {
        api::loader_lifecycle_register(loader_impl);
    }

    Box::into_raw(boxed_loader_lifecycle_state) as *mut c_void
}
