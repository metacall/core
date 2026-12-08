use metacall::{
    hlist, initialize, is_initialized,
    load::{self, Tag},
    metacall, Buffer, FromValue, IntoValue, MetaCallClass, MetaCallError, MetaCallException,
    MetaCallFunction, MetaCallFuture, MetaCallObject, MetaCallPointer, MetaCallThrowable, Value,
    ValueType,
};
use std::{collections::HashMap, env, fmt::Debug, sync::mpsc, time::Duration};

/// Calls a function that returns its argument and checks that the result is the argument.
fn round_trip<T: IntoValue + FromValue + PartialEq + Debug + Clone>(name: &str, expected: T) {
    let result: T = metacall!(name, expected.clone()).unwrap();

    assert_eq!(result, expected, "Testing {}", name);
}

fn test_bool() {
    round_trip("return_the_argument_py", false);
    round_trip("return_the_argument_py", true);
}

fn test_char() {
    round_trip("test_char", 'A');
    round_trip("test_char", 'Z');
}

fn test_numbers() {
    round_trip("test_short", 12345_i16);
    round_trip("test_int", 12345_i32);
    round_trip("test_long", 12345_i64);
    round_trip("test_float", 1.2345_f32);
    round_trip("test_double", 1.2345_f64);
}

fn test_mixed_numbers() {
    // Each argument keeps its own type
    let result: i64 = metacall!("test_mixed_numbers", 1_i16, 2_i32, 3_i64).unwrap();

    assert_eq!(result, 6);
}

fn test_string() {
    round_trip("return_the_argument_py", String::from("hi there!"));

    let result: String = metacall!("return_the_argument_py", "hi there!").unwrap();

    assert_eq!(result, "hi there!");
}

fn test_buffer() {
    round_trip("return_the_argument_py", Buffer(b"hi there!".to_vec()));
}

fn test_map() {
    let mut expected = HashMap::new();
    expected.insert(String::from("hi"), String::from("there!"));
    expected.insert(String::from("hello"), String::from("world"));

    round_trip("return_the_argument_py", expected);
}

fn test_array() {
    round_trip(
        "return_the_argument_py",
        vec![String::from("hi"), String::from("there!")],
    );
}

fn test_pointer() {
    // The pointer is passed through without being dereferenced or freed by MetaCall
    let mut data = String::from("hi there!");
    let pointer = MetaCallPointer((&mut data as *mut String).cast());
    let result: MetaCallPointer = metacall!("return_the_argument_py", pointer).unwrap();

    assert_eq!(result, pointer);
    assert_eq!(unsafe { &*result.0.cast::<String>() }, "hi there!");
}

fn test_null() {
    let result: () = metacall!("return_the_argument_py", ()).unwrap();
    let option: Option<i32> = metacall!("return_the_argument_py", None::<i32>).unwrap();

    assert_eq!(result, ());
    assert_eq!(option, None);
}

fn test_function_with_args() {
    let function: MetaCallFunction = metacall!("test_function_with_args").unwrap();
    let result: String = function.call(hlist!["hi ", "there!"]).unwrap();

    assert_eq!(result, "hi there!");
}

fn test_function_by_name() {
    let concat = MetaCallFunction::from_name("concat").unwrap();
    let result: String = concat.call(["a", "b"]).unwrap();

    assert_eq!(result, "ab");
    assert!(matches!(
        MetaCallFunction::from_name("does_not_exist"),
        Err(MetaCallError::FunctionNotFound(_))
    ));
}

fn test_class_inner(class: &MetaCallClass) {
    assert_eq!(class.get_attribute::<String>("hi").unwrap(), "there!");

    class.set_attribute("hi2", "there!2!").unwrap();
    assert_eq!(class.get_attribute::<String>("hi2").unwrap(), "there!2!");

    let result: String = class.call_method("hi_function", ()).unwrap();
    assert_eq!(result, "there!");

    let object = class.create_object("test_class_obj", ()).unwrap();
    test_object_inner(&object);
}

fn test_class() {
    let class: MetaCallClass = metacall!("test_class").unwrap();
    test_class_inner(&class);

    // A class passed as argument and returned
    let class: MetaCallClass = metacall!("return_the_argument_py", class).unwrap();
    test_class_inner(&class);

    test_class_inner(&MetaCallClass::from_name("TestClass").unwrap());

    // A class found by name passed as argument
    let class = MetaCallClass::from_name("TestClass").unwrap();
    let class: MetaCallClass = metacall!("return_the_argument_py", &class).unwrap();
    test_class_inner(&class);
}

fn test_object_inner(object: &MetaCallObject) {
    object.set_attribute("hi2", "there!2!").unwrap();
    assert_eq!(object.get_attribute::<String>("hi2").unwrap(), "there!2!");

    let result: String = object.call_method("get_hi", ()).unwrap();
    assert_eq!(result, "there!");
}

fn test_object() {
    let object: MetaCallObject = metacall!("test_object").unwrap();
    test_object_inner(&object);

    let object: MetaCallObject = metacall!("return_the_argument_py", object).unwrap();
    test_object_inner(&object);
}

fn test_exception() {
    let exception: MetaCallException = metacall!("test_exception").unwrap();
    let exception: MetaCallException = metacall!("return_the_argument_js", exception).unwrap();

    assert_eq!(exception.message(), "hi there!");
}

fn test_throwable() {
    // A throw is an error unless the throwable is requested
    let result: Result<(), _> = metacall!("test_throwable");

    match result {
        Err(MetaCallError::Thrown { message, .. }) => assert_eq!(message, "hi there!"),
        other => panic!("Expected a thrown error, received {:?}", other),
    }

    let throwable: MetaCallThrowable = metacall!("test_throwable").unwrap();
    let exception = throwable.exception().unwrap();

    assert_eq!(exception.message(), "hi there!");

    // The value of the throwable can be borrowed as many times as needed
    assert_eq!(throwable.value().ty(), ValueType::Exception);
    assert_eq!(throwable.value().ty(), ValueType::Exception);
}

fn test_future() {
    let (sender, receiver) = mpsc::channel();
    let future: MetaCallFuture = metacall!("test_future_resolve").unwrap();
    let resolve_sender = sender.clone();

    future
        .then(move |result| {
            resolve_sender
                .send(Ok(result.get::<String>().unwrap()))
                .unwrap();
        })
        .catch(move |error| {
            sender.send(Err(format!("{:?}", error))).unwrap();
        })
        .await_fut()
        .unwrap();

    assert_eq!(
        receiver.recv_timeout(Duration::from_secs(30)).unwrap(),
        Ok(String::from("hi there!"))
    );

    let (sender, receiver) = mpsc::channel();
    let future: MetaCallFuture = metacall!("test_future_reject_later").unwrap();

    future
        .catch(move |error| {
            sender.send(error.get::<String>().unwrap()).unwrap();
        })
        .await_fut()
        .unwrap();

    assert_eq!(
        receiver.recv_timeout(Duration::from_secs(30)).unwrap(),
        "hi there!"
    );
}

fn test_function() {
    // A NodeJS function passed to Python and returned
    let function: MetaCallFunction = metacall!("test_function").unwrap();
    let function: MetaCallFunction = metacall!("return_the_argument_py", function).unwrap();
    let result: String = function.call(()).unwrap();

    assert_eq!(result, "hi there!");
}

fn test_errors() {
    let result: Result<i32, _> = metacall!("return_the_argument_py", "x");

    match result {
        Err(MetaCallError::TypeMismatch { expected, found }) => {
            assert_eq!(expected, "i32");
            assert_eq!(found, ValueType::String);
        }
        other => panic!("Expected a type mismatch, received {:?}", other),
    }

    let result: Result<Value, _> = metacall!("does_not_exist");

    assert!(matches!(result, Err(MetaCallError::FunctionNotFound(_))));
}

#[test]
fn calls() {
    let _d = initialize().unwrap();

    assert!(is_initialized());

    let tests_dir = env::current_dir().unwrap().join("tests/scripts");
    let js_test_file = tests_dir.join("script.js");
    let c_test_file = tests_dir.join("script.c");
    let py_test_file = tests_dir.join("script.py");
    let py_loaded = load::from_single_file(Tag::Python, py_test_file, None).is_ok();

    if py_loaded {
        test_buffer();
        test_class();
        test_object();
        test_pointer();
        test_array();
        test_bool();
        test_map();
        test_string();
        test_null();
        test_function_with_args();
        test_function_by_name();
        test_errors();
    }
    if load::from_single_file(Tag::C, c_test_file, None).is_ok() {
        test_char();
        test_numbers();
        test_mixed_numbers();
    }
    if load::from_single_file(Tag::NodeJS, js_test_file, None).is_ok() {
        test_exception();
        test_throwable();
        test_future();
        if py_loaded {
            test_function();
        }
    }
}
