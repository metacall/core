mod common;

use metacall::{CallError, Error, MetaCall, Tag, ValueType};

#[test]
fn loader_types_template_lookup_and_overloaded_dispatch() {
    let mc = MetaCall::builder().log_null().init().unwrap();

    // Missing template reports `CallError::NotFound` (explicit + ambient).
    assert!(matches!(
        mc.template("nonexistent_template_xyz"),
        Err(Error::Call(CallError::NotFound { .. }))
    ));
    assert!(matches!(
        metacall::template("nonexistent_template_xyz"),
        Err(Error::Call(CallError::NotFound { .. }))
    ));

    // Querying types for a nonexistent loader returns `CallError::NotFound` cleanly
    // (avoiding C core's `plugin_impl(NULL)` dereference).
    assert!(matches!(
        mc.loader_types(Tag::Custom("nonexistent_loader_xyz".into())),
        Err(Error::Call(CallError::NotFound { .. }))
    ));
    assert!(matches!(
        metacall::loader_types(Tag::Custom("nonexistent_loader_xyz".into())),
        Err(Error::Call(CallError::NotFound { .. }))
    ));
    assert!(matches!(
        mc.loader_type(Tag::Custom("nonexistent_loader_xyz".into()), "int"),
        Err(Error::Call(CallError::NotFound { .. }))
    ));
    assert!(matches!(
        metacall::loader_type(Tag::Custom("nonexistent_loader_xyz".into()), "int"),
        Err(Error::Call(CallError::NotFound { .. }))
    ));

    // Probe NodeJS loader types.
    if common::ensure_loader(&mc, Tag::NodeJS, |mc| {
        mc.load(Tag::NodeJS)
            .memory("module.exports = { ok: () => 1 };")
    }) {
        let types = mc.loader_types(Tag::NodeJS).unwrap();
        assert!(!types.is_empty(), "node loader should register types");

        // Every returned LoaderType must round-trip via `loader_type` and convert to `Value`.
        for entry in &types {
            let single = mc.loader_type(Tag::NodeJS, entry.name()).unwrap();
            assert_eq!(single.name(), entry.name());
            assert_eq!(single.kind(), entry.kind());
            let as_val = metacall::IntoValue::into_value(entry).unwrap();
            assert_eq!(as_val.kind(), Some(ValueType::Type));
        }

        // Unknown type name in valid loader fails with NotFound.
        assert!(matches!(
            mc.loader_type(Tag::NodeJS, "definitely_no_such_type"),
            Err(Error::Call(CallError::NotFound { .. }))
        ));
    }

    // Probe Mock loader types when available.
    if common::ensure_loader(&mc, Tag::Mock, |mc| mc.load(Tag::Mock).file("empty.mock")) {
        let mock_types = mc.loader_types(Tag::Mock).unwrap();
        assert!(!mock_types.is_empty(), "mock loader should register types");
    }

    // Probe overloaded dispatch (`metacallt_class` / `metacallt_object`) when Python is available.
    if common::ensure_loader(&mc, Tag::Python, |mc| {
        mc.load(Tag::Python).memory(
            "class Counter:\n\
             \tdef __init__(self, v):\n\
             \t\tself.v = v\n\
             \t@staticmethod\n\
             \tdef add_one(n):\n\
             \t\treturn n + 1\n\
             \tdef inc(self, d):\n\
             \t\tself.v += d\n\
             \t\treturn self.v\n",
        )
    }) {
        let cls = mc.class("Counter").unwrap();
        assert!(matches!(
            cls.call_static_typed::<i64>("nonexistent_overload", ValueType::Long, (1_i64,)),
            Err(Error::Call(CallError::NullReturn { .. }))
        ));
        let obj = cls.new_object("c", (10_i64,)).unwrap();
        assert!(matches!(
            obj.call_typed::<i64>("nonexistent_overload", ValueType::Long, (1_i64,)),
            Err(Error::Call(CallError::NullReturn { .. }))
        ));
        drop(obj);
        drop(cls);
    }

    mc.try_destroy().unwrap();
}
