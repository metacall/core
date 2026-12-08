//! Regression tests for the ownership of values: each case crashed or lost data with the
//! previous value system of the port (`leak: bool` wrappers).

use metacall::{
    initialize,
    load::{self, Tag},
    metacall, MetaCallError, MetaCallFunction, MetaCallPointer, MetaCallThrowable, Value,
    ValueType,
};
use std::{collections::HashMap, env};

/// Functions inside a returned array: the elements were wrappers pointing into the array,
/// which was destroyed right after the conversion.
fn functions_in_array() {
    let functions: Vec<MetaCallFunction> = metacall!("returns_fn_in_array").unwrap();

    for function in &functions {
        let result: String = function.call(()).unwrap();
        assert_eq!(result, "hi there!");
    }

    // The elements can also be borrowed from the array while it is alive
    let array: Value = metacall!("returns_fn_in_array").unwrap();
    let elements = array.view().as_array().unwrap();

    assert_eq!(elements.len(), 2);

    for element in elements.iter() {
        let function: MetaCallFunction = element.get().unwrap();
        let result: String = function.call(()).unwrap();
        assert_eq!(result, "hi there!");
    }
}

/// A function returned as an untyped value: it was a wrapper over a destroyed value.
fn untyped_function() {
    let value: Value = metacall!("test_function_with_args").unwrap();

    assert_eq!(value.ty(), ValueType::Function);

    let function: MetaCallFunction = value.convert().unwrap();
    let result: String = function.call(["a", "b"]).unwrap();

    assert_eq!(result, "ab");
}

/// A clone passed as argument: the clone was an alias of the same value, so the value was
/// destroyed by the call and again by the original.
fn clone_as_argument() {
    let function = MetaCallFunction::from_name("concat").unwrap();

    for _ in 0..3 {
        let returned: MetaCallFunction =
            metacall!("return_the_argument_py", function.clone()).unwrap();
        let result: String = returned.call(["a", "b"]).unwrap();

        assert_eq!(result, "ab");
    }

    let result: String = function.call(["c", "d"]).unwrap();
    assert_eq!(result, "cd");
}

/// Vectors and maps of any type: only vectors and maps of trait objects were converted,
/// the rest arrived as null.
fn vectors_and_maps() {
    let list: String = metacall!("type_name", vec![1_i32, 2]).unwrap();
    let sum: i64 = metacall!("sum_list", vec![1_i32, 2, 3]).unwrap();

    assert_eq!(list, "list");
    assert_eq!(sum, 6);

    let mut map = HashMap::new();
    map.insert("a", 1_i32);
    map.insert("b", 2_i32);

    let dict: String = metacall!("type_name", map.clone()).unwrap();
    let sum: i64 = metacall!("sum_dict_values", map).unwrap();

    assert_eq!(dict, "dict");
    assert_eq!(sum, 3);
}

/// A pointer returned by C: it was freed as if it was a Rust box.
fn foreign_pointer() {
    let pointer: MetaCallPointer = metacall!("foreign_ptr").unwrap();

    assert_eq!(unsafe { *pointer.0.cast::<i32>() }, 5);

    let value: i32 = metacall!("read_ptr", pointer).unwrap();
    assert_eq!(value, 5);

    // Destroying the value does not free the memory, which is still owned by C
    let value: Value = metacall!("foreign_ptr").unwrap();
    let pointer: MetaCallPointer = value.get().unwrap();
    drop(value);
    assert_eq!(unsafe { *pointer.0.cast::<i32>() }, 5);
}

/// Arguments cast by MetaCall: when the type of an argument is not the type of its parameter,
/// MetaCall destroys the argument and replaces it with the cast one in the array of arguments.
fn cast_arguments() {
    for number in 0..100 {
        // An int and a short passed to long parameters
        let result: i64 = metacall!("test_long", number).unwrap();
        assert_eq!(result, i64::from(number));

        let result: i64 = metacall!("test_mixed_numbers", 1_i32, 2_i16, 3_i32).unwrap();
        assert_eq!(result, 6);
    }
}

/// A throwable whose value is not an exception: printing it destroyed the thrown value, which
/// was destroyed again by the throwable.
fn throwable_with_string() {
    let throwable: MetaCallThrowable = metacall!("throw_string").unwrap();

    assert_eq!(throwable.value().as_str(), Some("thrown string"));
    assert_eq!(format!("{}", throwable), "thrown string");
    assert_eq!(format!("{}", throwable), "thrown string");
    assert!(throwable.exception().is_none());

    let copy = throwable.clone();
    drop(throwable);
    assert_eq!(copy.value().as_str(), Some("thrown string"));

    let result: Result<i32, _> = metacall!("throw_string");

    match result {
        Err(MetaCallError::Thrown { message, .. }) => assert_eq!(message, "thrown string"),
        other => panic!("Expected a thrown error, received {:?}", other),
    }
}

#[test]
fn ownership() {
    let _d = initialize().unwrap();

    let tests_dir = env::current_dir().unwrap().join("tests/scripts");

    if load::from_single_file(Tag::Python, tests_dir.join("script.py"), None).is_ok() {
        functions_in_array();
        untyped_function();
        clone_as_argument();
        vectors_and_maps();
    }

    if load::from_single_file(Tag::C, tests_dir.join("script.c"), None).is_ok() {
        foreign_pointer();
        cast_arguments();
    }

    if load::from_single_file(Tag::NodeJS, tests_dir.join("script.js"), None).is_ok() {
        throwable_with_string();
    }
}
