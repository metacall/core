mod common;

use metacall::{MetaCall, Tag, ValueType};

#[test]
fn scoped_handles_isolation_append_export_and_populate() {
    let mc = MetaCall::builder().log_null().init().unwrap();

    const SCRIPT1: &str = "function greet() { return 1; }\nmodule.exports = { greet };";
    const SCRIPT2: &str = "function greet() { return 2; }\nmodule.exports = { greet };";
    const SCRIPT3: &str = "function yeet() { return 3; }\nmodule.exports = { yeet };";
    const SCRIPT4: &str = "function bonus(x) { return x * 10; }\nmodule.exports = { bonus };";

    let mut handle1_opt = None;
    if !common::ensure_loader(&mc, Tag::NodeJS, |mc| {
        handle1_opt = Some(mc.load(Tag::NodeJS).scoped().memory(SCRIPT1)?);
        Ok(())
    }) {
        return;
    }

    let handle1 = handle1_opt.unwrap();
    let mut handle2 = mc.load(Tag::NodeJS).scoped().memory(SCRIPT2).unwrap();

    assert!(handle1.id().is_some());
    assert!(handle1.has_function("greet"));
    assert!(!handle1.has_function("yeet"));
    assert_eq!(handle1.call::<i64>("greet", ()).unwrap(), 1);
    assert_eq!(handle2.call::<i64>("greet", ()).unwrap(), 2);

    // append a second module into existing handle2.
    handle2.load(Tag::NodeJS).memory(SCRIPT3).unwrap();
    assert!(handle2.has_function("greet"));
    assert!(handle2.has_function("yeet"));
    assert_eq!(handle2.call::<i64>("greet", ()).unwrap(), 2);
    assert_eq!(handle2.call::<i64>("yeet", ()).unwrap(), 3);

    // export scope as Value map.
    let exported = handle2.export().unwrap();
    assert_eq!(exported.kind(), Some(ValueType::Map));
    assert!(exported.get("greet").is_some());
    assert!(exported.get("yeet").is_some());
    drop(exported);

    // populate symbols from handle3 into handle2, then verify cycle rejection and safe clear.
    let mut handle3 = mc.load(Tag::NodeJS).scoped().memory(SCRIPT4).unwrap();
    handle2.populate(&handle3).unwrap();
    // cycles (`handle3.populate(&handle2)`) and self-population must fail cleanly.
    assert!(matches!(
        handle3.populate(&handle2),
        Err(metacall::LoadError::HandlePopulate)
    ));

    let bonus_fn = handle2.function("bonus").unwrap().typed::<(i64,), i64>();
    assert_eq!(bonus_fn.call((4,)).unwrap(), 40);

    // clearing handle2 while `bonus_fn` and `handle3` hold references returns `handle2` intact.
    let handle2 = match handle2.clear() {
        Err((Some(h), metacall::LoadError::HandleInUse)) => h,
        other => panic!("expected HandleInUse returning Handle, got {other:?}"),
    };
    drop(bonus_fn);

    // still in use while `handle3` is populated into `handle2`.
    let handle2 = match handle2.clear() {
        Err((Some(h), metacall::LoadError::HandleInUse)) => h,
        other => panic!("expected HandleInUse returning Handle, got {other:?}"),
    };

    handle1.clear().unwrap();
    handle3.clear().unwrap();
    // once `handle3` is cleared, `handle2` can clear deterministically (along with SCRIPT3 child).
    handle2.clear().unwrap();
    mc.try_destroy().unwrap();
}
