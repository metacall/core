mod common;

use metacall::{metacall, MetaCall, Pointer, Tag, ValueType};

#[test]
fn mock_loader_full_surface() {
    let mc = MetaCall::builder().log_null().init().unwrap();

    // `empty.mock` is a virtual file name handled by mock_loader (no disk file exists).
    if !common::ensure_loader(&mc, Tag::Mock, |mc| mc.load(Tag::Mock).file("empty.mock")) {
        return;
    }

    assert!(MetaCall::is_initialized(Some(&Tag::Mock)));

    // 0-arg calls (explicit + ambient macro).
    assert_eq!(mc.call::<i32>("my_empty_func_int", ()).unwrap(), 1234);
    assert_eq!(metacall!("my_empty_func_int" => i32).unwrap(), 1234);
    assert_eq!(
        mc.call::<String>("my_empty_func_str", ()).unwrap(),
        "Hello World"
    );
    assert_eq!(
        metacall!("my_empty_func_str" => String).unwrap(),
        "Hello World"
    );

    // typed & multi-arg calls (`mock_loader_impl.c` returns literal `3.1416`).
    #[allow(clippy::approx_constant)]
    const MOCK_DOUBLE: f64 = 3.1416;
    let d: f64 = mc.call("two_doubles", (1.25_f64, 2.75_f64)).unwrap();
    assert!((d - MOCK_DOUBLE).abs() < 1e-6);

    let s: String = metacall!("three_str", "a", "b", "c").unwrap();
    assert_eq!(s, "Hello World");

    // mixed args including non-owning Pointer.
    let dummy: i32 = 77;
    let ptr = Pointer::new((&dummy as *const i32).cast_mut().cast());
    let ch: char = mc
        .call("mixed_args", ('X', 1_i32, 2_i64, 3.5_f64, ptr))
        .unwrap();
    assert_eq!(ch, 'A');

    // Function reflection + Signature + TypedFunction.
    let f = mc.function("two_doubles").unwrap();
    let sig = f.signature();
    assert_eq!(sig.arity, 2);
    assert_eq!(sig.return_type, Some(ValueType::Double));
    assert_eq!(
        sig.param_types,
        vec![Some(ValueType::Double), Some(ValueType::Double)]
    );
    assert!(!sig.is_async);

    let typed = f.typed::<(f64, f64), f64>();
    let d2 = typed.call((10.0, 20.0)).unwrap();
    assert!((d2 - MOCK_DOUBLE).abs() < 1e-6);

    // scoped mock handle + export + inspect.
    let handle = mc
        .load(Tag::Mock)
        .scoped()
        .memory("mock_scoped_module")
        .unwrap();
    assert!(handle.has_function("my_empty_func_int"));
    assert!(!handle.has_function("nonexistent"));
    assert_eq!(handle.call::<i32>("my_empty_func_int", ()).unwrap(), 1234);

    let exported = handle.export().unwrap();
    assert_eq!(exported.kind(), Some(ValueType::Map));
    assert!(exported.get("my_empty_func_int").is_some());

    let inspected_json = mc.inspect().unwrap();
    assert!(inspected_json.contains("mock"));
    let inspected_val = mc.inspect_value().unwrap();
    assert_eq!(inspected_val.kind(), Some(ValueType::Map));

    drop(exported);
    drop(inspected_val);
    drop(typed);
    handle.clear().unwrap();
    mc.try_destroy().unwrap();
}
