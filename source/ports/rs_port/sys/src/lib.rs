//! raw C FFI bindings for MetaCall (`libmetacall`).

#[cfg(feature = "bindgen")]
#[allow(warnings, non_camel_case_types, non_snake_case, non_upper_case_globals)]
mod generated {
    include!(concat!(env!("OUT_DIR"), "/bindings.rs"));
}

#[cfg(feature = "bindgen")]
pub use generated::*;

#[cfg(not(feature = "bindgen"))]
#[allow(non_camel_case_types, non_snake_case, non_upper_case_globals)]
mod bindings;

#[cfg(not(feature = "bindgen"))]
pub use bindings::*;

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CStr;

    #[test]
    fn links_and_reads_version_and_metadata() {
        assert_eq!(unsafe { metacall_version_hex_make(1, 2, 3) }, 0x01020003);
        assert!(unsafe { metacall_args_size() } > 0);
        assert_eq!(METACALL_FLAGS_FORK_SAFE, 1);

        let serial = unsafe { CStr::from_ptr(metacall_serial()) };
        assert!(!serial.to_bytes().is_empty());

        let version = unsafe { &*metacall_version() };
        assert!(!version.revision.is_null());
        assert!(!version.str_.is_null());
        assert!(!version.name.is_null());
    }

    #[test]
    fn value_id_enum_matches_core_names() {
        let cases = [
            (metacall_value_id::METACALL_BOOL, "Boolean"),
            (metacall_value_id::METACALL_CHAR, "Char"),
            (metacall_value_id::METACALL_SHORT, "Short"),
            (metacall_value_id::METACALL_INT, "Int"),
            (metacall_value_id::METACALL_LONG, "Long"),
            (metacall_value_id::METACALL_FLOAT, "Float"),
            (metacall_value_id::METACALL_DOUBLE, "Double"),
            (metacall_value_id::METACALL_STRING, "String"),
            (metacall_value_id::METACALL_BUFFER, "Buffer"),
            (metacall_value_id::METACALL_ARRAY, "Array"),
            (metacall_value_id::METACALL_MAP, "Map"),
            (metacall_value_id::METACALL_PTR, "Pointer"),
            (metacall_value_id::METACALL_FUTURE, "Future"),
            (metacall_value_id::METACALL_FUNCTION, "Function"),
            (metacall_value_id::METACALL_NULL, "Null"),
            (metacall_value_id::METACALL_CLASS, "Class"),
            (metacall_value_id::METACALL_OBJECT, "Object"),
            (metacall_value_id::METACALL_EXCEPTION, "Exception"),
            (metacall_value_id::METACALL_THROWABLE, "Throwable"),
            (metacall_value_id::METACALL_TYPE, "Type"),
            (metacall_value_id::METACALL_TEMPLATE, "Template"),
        ];

        for (id, expected) in cases {
            let actual = unsafe { CStr::from_ptr(metacall_value_id_name(id)) };
            assert_eq!(actual.to_str().unwrap(), expected);
        }
    }
}
