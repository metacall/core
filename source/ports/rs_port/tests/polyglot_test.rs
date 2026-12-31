mod common;

use metacall::{
    metacall, Args, Bytes, CallError, Class, Error, Exception, Function, Future, MetaCall, Object,
    Pointer, Tag, Throwable, Value,
};
use std::{collections::HashMap, env, path::PathBuf};

fn test_python_suite(mc: &MetaCall) {
    assert!(!mc.call::<bool>("return_the_argument_py", (false,)).unwrap());
    assert!(mc.call::<bool>("return_the_argument_py", (true,)).unwrap());

    assert_eq!(
        mc.call::<String>("return_the_argument_py", ("hi there!",))
            .unwrap(),
        "hi there!"
    );

    let buf = Bytes(b"hi there!".to_vec());
    assert_eq!(
        mc.call::<Bytes>("return_the_argument_py", (&buf,)).unwrap(),
        buf
    );

    let mut map = HashMap::new();
    map.insert("hi".to_owned(), "there!".to_owned());
    map.insert("hello".to_owned(), "world".to_owned());
    assert_eq!(
        mc.call::<HashMap<String, String>>("return_the_argument_py", (&map,))
            .unwrap(),
        map
    );

    let arr = vec!["hi".to_owned(), "there!".to_owned()];
    assert_eq!(
        mc.call::<Vec<String>>("return_the_argument_py", (&arr,))
            .unwrap(),
        arr
    );

    let dummy: u64 = 0xDEAD_BEEF;
    let ptr = Pointer::new((&dummy as *const u64).cast_mut().cast());
    assert_eq!(
        mc.call::<Pointer>("return_the_argument_py", (ptr,))
            .unwrap(),
        ptr
    );

    mc.call::<()>("return_the_argument_py", ((),)).unwrap();

    let func: Function = mc.call("test_function_with_args", ()).unwrap();
    assert_eq!(func.call::<String>(("hi ", "there!")).unwrap(), "hi there!");
    let typed = func.typed::<(&str, &str), String>();
    assert_eq!(typed.call(("hi ", "there!")).unwrap(), "hi there!");

    let verify_object = |obj: &Object| {
        obj.set("hi2", "there!2!").unwrap();
        assert_eq!(obj.get::<String>("hi2").unwrap(), "there!2!");
        assert_eq!(obj.call::<String>("get_hi", ()).unwrap(), "there!");
    };

    let verify_class = |cls: &Class| {
        assert_eq!(cls.static_get::<String>("hi").unwrap(), "there!");
        cls.static_set("hi2", "there!2!").unwrap();
        assert_eq!(cls.static_get::<String>("hi2").unwrap(), "there!2!");
        assert_eq!(
            cls.call_static::<String>("hi_function", ()).unwrap(),
            "there!"
        );
        let obj = cls.new_object("test_class_obj", ()).unwrap();
        verify_object(&obj);
    };

    let cls: Class = mc.call("test_class", ()).unwrap();
    let cls_rt: Class = mc.call("return_the_argument_py", (cls,)).unwrap();
    verify_class(&cls_rt);

    let cls_by_name = mc.class("TestClass").unwrap();
    verify_class(&cls_by_name);

    let obj: Object = mc.call("test_object", ()).unwrap();
    let obj_rt: Object = mc.call("return_the_argument_py", (obj,)).unwrap();
    verify_object(&obj_rt);
}

fn test_c_suite(mc: &MetaCall) {
    assert_eq!(mc.call::<char>("test_char", ('A',)).unwrap(), 'A');
    assert_eq!(mc.call::<char>("test_char", ('Z',)).unwrap(), 'Z');
    assert_eq!(mc.call::<i16>("test_short", (12345_i16,)).unwrap(), 12345);
    assert_eq!(mc.call::<i32>("test_int", (12345_i32,)).unwrap(), 12345);
    assert_eq!(mc.call::<i64>("test_long", (12345_i64,)).unwrap(), 12345);
    assert!((mc.call::<f32>("test_float", (1.2345_f32,)).unwrap() - 1.2345).abs() < 1e-5);
    assert!((mc.call::<f64>("test_double", (1.2345_f64,)).unwrap() - 1.2345).abs() < 1e-9);
    assert_eq!(
        mc.call::<i64>("test_mixed_numbers", (1_i16, 2_i32, 3_i64))
            .unwrap(),
        6
    );
    assert_eq!(
        metacall!("test_mixed_numbers", 1_i16, 2_i32, 3_i64 => i64).unwrap(),
        6
    );
}

fn test_node_suite(mc: &MetaCall, py_loaded: bool) {
    // exception round-trip.
    let ex: Exception = mc.call("test_exception", ()).unwrap();
    let ex_rt: Exception = mc.call("return_the_argument_js", (ex,)).unwrap();
    assert_eq!(ex_rt.message().unwrap(), "hi there!");

    // uncaught throwable -> CallError::Thrown(Box<ThrownError>).
    let err = mc.call::<String>("test_throwable", ()).unwrap_err();
    match err {
        Error::Call(CallError::Thrown(thrown)) => {
            assert_eq!(thrown.message, "hi there!");
        }
        other => panic!("expected CallError::Thrown, got {other:?}"),
    }

    // opt-in live Throwable via Result<T, Throwable> (both Err and Ok paths) + direct Throwable.
    let caught: Result<String, Throwable> = mc.call("test_throwable", ()).unwrap();
    let th = caught.unwrap_err();
    assert_eq!(th.as_exception().unwrap().message().unwrap(), "hi there!");
    drop(th);

    let ok_res: Result<String, Throwable> =
        mc.call("return_the_argument_js", ("not-thrown",)).unwrap();
    assert_eq!(ok_res.unwrap(), "not-thrown");

    let th_direct: Throwable = mc.call("test_throwable", ()).unwrap();
    assert_eq!(
        th_direct.as_exception().unwrap().message().unwrap(),
        "hi there!"
    );
    drop(th_direct);

    // non-Exception JS throwable (`throw "raw-error"`) maps cleanly to ThrownError without quotes.
    mc.load(Tag::NodeJS)
        .memory("module.exports = { throw_raw_str: () => { throw 'raw-error'; } };")
        .unwrap();
    let raw_err = mc.call::<String>("throw_raw_str", ()).unwrap_err();
    match raw_err {
        Error::Call(CallError::Thrown(thrown)) => {
            assert_eq!(thrown.message, "raw-error");
        }
        other => panic!("expected CallError::Thrown, got {other:?}"),
    }

    // Future opaque RAII handle round-trip.
    let fut: Future = mc.call("test_future_resolve", ()).unwrap();
    let fut_clone = fut.clone();
    drop(fut);
    drop(fut_clone);

    // ambient + explicit variadic macro (including trailing comma before `=>`) + dynamic Args.
    assert!(mc.has_function("return_the_argument_js"));
    assert!(metacall::has_function("return_the_argument_js"));
    assert!(!mc.has_function("definitely_missing_fn"));
    assert_eq!(
        metacall!("return_the_argument_js", "macro-ok", => String).unwrap(),
        "macro-ok"
    );
    assert_eq!(
        metacall!(in mc, "return_the_argument_js", "explicit-ok" => String).unwrap(),
        "explicit-ok"
    );
    let dyn_val: Value = mc
        .call("return_the_argument_js", Args::new(["dynamic-args"]))
        .unwrap();
    assert_eq!(dyn_val.as_str(), Some("dynamic-args"));

    // cross-language JS function passed through Python and invoked from Rust.
    if py_loaded {
        let js_fn: Function = mc.call("test_function", ()).unwrap();
        let js_fn_rt: Function = mc.call("return_the_argument_py", (js_fn,)).unwrap();
        assert_eq!(js_fn_rt.call::<String>(()).unwrap(), "hi there!");
    }
}

#[test]
fn polyglot_loaders_suite() {
    let mc = MetaCall::builder().log_null().init().unwrap();
    let scripts_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join("tests/scripts");

    let py_loaded = common::ensure_loader(&mc, Tag::Python, |mc| {
        mc.load(Tag::Python).file(scripts_dir.join("script.py"))
    });
    if py_loaded {
        test_python_suite(&mc);
    }

    let c_loaded = common::ensure_loader(&mc, Tag::C, |mc| {
        mc.load(Tag::C).file(scripts_dir.join("script.c"))
    });
    if c_loaded {
        test_c_suite(&mc);
    }

    let node_loaded = common::ensure_loader(&mc, Tag::NodeJS, |mc| {
        mc.load(Tag::NodeJS).file(scripts_dir.join("script.js"))
    });
    if node_loaded {
        test_node_suite(&mc, py_loaded);
    }

    mc.try_destroy().unwrap();
}
