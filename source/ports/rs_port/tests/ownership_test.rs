mod common;

use metacall::{DestroyError, Exception, Function, MetaCall, Tag};

/// regression test for #1006 and #809:
/// values and handles keep `RuntimeInner` alive so `metacall_value_destroy` always runs before
/// `metacall_destroy()`, and cloning refcounted exceptions/functions never double-frees.
#[test]
fn values_outliving_runtime_handle_teardown_cleanly() {
    let mc = MetaCall::builder().log_null().init().unwrap();

    // Exception clone/drop stress (issue #809).
    let ex = Exception::new("message", Some("label"), 123, Some("stacktrace")).unwrap();
    assert_eq!(ex.message().unwrap(), "message");
    assert_eq!(ex.label().unwrap(), "label");
    assert_eq!(ex.stacktrace().unwrap(), "stacktrace");
    assert_eq!(ex.code(), 123);
    let ex_clones = [ex.clone(), ex.clone(), ex.clone()];
    drop(ex);
    drop(ex_clones);

    let node_ok = common::ensure_loader(&mc, Tag::NodeJS, |mc| {
        mc.load(Tag::NodeJS).memory(
            "function mkFn() { return () => 'alive'; } \
             function mkEx() { return new Error('hi there!'); } \
             module.exports = { mkFn, mkEx };",
        )
    });

    if !node_ok {
        // still test drop-order deferral with a pure core value.
        let ex_survivor = Exception::new("survives", None, 1, None).unwrap();
        let mc = match mc.try_destroy() {
            Err((mc, DestroyError::ActiveReferences { count })) => {
                assert_eq!(count, 1);
                mc
            }
            Ok(()) => panic!("expected ActiveReferences"),
            Err((_, e)) => panic!("unexpected error: {e}"),
        };
        drop(mc);
        // runtime is kept alive by `ex_survivor` until this drop runs.
        assert!(MetaCall::is_initialized(None));
        drop(ex_survivor);
        assert!(!MetaCall::is_initialized(None));
        return;
    }

    // clone/drop foreign JS exceptions in arbitrary order.
    let js_ex: Exception = mc.call("mkEx", ()).unwrap();
    let c1 = js_ex.clone();
    let c2 = js_ex.clone();
    drop(js_ex);
    assert_eq!(c1.message().unwrap(), "hi there!");
    drop(c1);
    drop(c2);

    // drop `MetaCall` before a live foreign `Function` (issue #1006).
    let func: Function = mc.call("mkFn", ()).unwrap();
    let func_clone = func.clone();
    let mc = match mc.try_destroy() {
        Err((mc, DestroyError::ActiveReferences { count })) => {
            assert_eq!(count, 2);
            mc
        }
        Ok(()) => panic!("expected ActiveReferences while Function handles live"),
        Err((_, e)) => panic!("unexpected error: {e}"),
    };
    drop(mc);

    // runtime stays alive and callable until the last Function drops.
    assert!(MetaCall::is_initialized(None));
    assert_eq!(func.call::<String>(()).unwrap(), "alive");
    drop(func);
    assert_eq!(func_clone.call::<String>(()).unwrap(), "alive");
    drop(func_clone);

    assert!(!MetaCall::is_initialized(None));
}
