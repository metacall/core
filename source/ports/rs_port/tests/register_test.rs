mod common;

use metacall::{CallError, Error, MetaCall, RegisterError, Tag, ValueRef};
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};

struct DropCounter(Arc<AtomicUsize>);

impl Drop for DropCounter {
    fn drop(&mut self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

#[test]
fn register_closures_typed_raw_anonymous_and_js_interop() {
    let drops = Arc::new(AtomicUsize::new(0));

    {
        let mc = MetaCall::builder().log_null().init().unwrap();

        // 1. Global typed closures (0-arg, 2-arg, Option<T> dynamic arg, fallible Result, panic).
        let drop_guard = DropCounter(Arc::clone(&drops));
        mc.register("rust_const", move || {
            let _keep = &drop_guard;
            42_i64
        })
        .unwrap();

        mc.register("rust_add", |a: i64, b: i64| a + b).unwrap();

        mc.register("rust_opt", |x: Option<i64>| x.unwrap_or(-1))
            .unwrap();

        // `()` parameter stays strict null-only (C must not coerce `42` into `METACALL_NULL`).
        mc.register("rust_unit_param", |_: ()| 99_i64).unwrap();
        assert_eq!(mc.call::<i64>("rust_unit_param", ((),)).unwrap(), 99);
        assert!(matches!(
            mc.call::<i64>("rust_unit_param", (42_i64,)),
            Err(Error::Call(CallError::Thrown(thrown))) if thrown.message.contains("expected null")
        ));

        // ambient `metacall::{register, register_raw, closure, closure_raw}` helpers.
        metacall::register("ambient_inc", |x: i64| x + 1).unwrap();
        assert_eq!(metacall::call::<i64>("ambient_inc", (41_i64,)).unwrap(), 42);
        metacall::register_raw("ambient_len", |args: &[ValueRef<'_>]| args.len() as i64).unwrap();
        assert_eq!(
            metacall::call::<i64>("ambient_len", (1_i64, 2_i64, 3_i64)).unwrap(),
            3
        );
        let amb_cb = metacall::closure(|x: i64| x * 3).unwrap();
        assert_eq!(amb_cb.call::<i64>((7_i64,)).unwrap(), 21);
        drop(amb_cb);
        let amb_raw = metacall::closure_raw(|args: &[ValueRef<'_>]| args.len() as i64).unwrap();
        assert_eq!(amb_raw.call::<i64>((1_i64, 2_i64)).unwrap(), 2);
        drop(amb_raw);

        mc.register("rust_div", |a: i64, b: i64| -> Result<i64, &'static str> {
            if b == 0 {
                Err("division by zero")
            } else {
                Ok(a / b)
            }
        })
        .unwrap();

        mc.register("rust_panic", || -> i64 {
            panic!("intentional rust panic %s %n");
        })
        .unwrap();

        // Invoke registered closures from Rust through MetaCall.
        assert_eq!(mc.call::<i64>("rust_const", ()).unwrap(), 42);
        assert_eq!(mc.call::<i64>("rust_add", (19_i64, 23_i64)).unwrap(), 42);
        assert_eq!(
            mc.call::<i64>("rust_opt", (Option::<i64>::None,)).unwrap(),
            -1
        );
        assert_eq!(mc.call::<i64>("rust_opt", (Some(7_i64),)).unwrap(), 7);
        assert_eq!(mc.call::<i64>("rust_div", (10_i64, 2_i64)).unwrap(), 5);

        // Fallible `Err` turns into `CallError::Thrown`.
        assert!(matches!(
            mc.call::<i64>("rust_div", (10_i64, 0_i64)),
            Err(Error::Call(CallError::Thrown(thrown))) if thrown.message.contains("division by zero")
        ));

        // Panic inside closure is caught by `catch_unwind` and turned into `CallError::Thrown`.
        assert!(matches!(
            mc.call::<i64>("rust_panic", ()),
            Err(Error::Call(CallError::Thrown(thrown)))
                if thrown.message.contains("intentional rust panic %s %n")
        ));

        // Wrong arity returns `CallError::Thrown` without panicking.
        assert!(matches!(
            mc.call::<i64>("rust_add", (1_i64,)),
            Err(Error::Call(CallError::Thrown(thrown))) if thrown.message.contains("expected 2")
        ));

        // Duplicate name fails cleanly without leaking the rejected closure.
        let dup_drops = Arc::new(AtomicUsize::new(0));
        let dup_guard = DropCounter(Arc::clone(&dup_drops));
        assert!(matches!(
            mc.register("rust_add", move || {
                let _keep = &dup_guard;
                0_i64
            }),
            Err(Error::Register(RegisterError::AlreadyExistsOrFailed { .. }))
        ));
        assert_eq!(dup_drops.load(Ordering::SeqCst), 1);

        // 2. Dynamic / variadic `register_raw` (0 args, 3 args, and 20 args spilling off stack).
        mc.register_raw(
            "rust_sum_all",
            |args: &[ValueRef<'_>]| -> Result<i64, Error> {
                let mut sum = 0_i64;
                for arg in args {
                    sum += arg.try_as::<i64>()?;
                }
                Ok(sum)
            },
        )
        .unwrap();
        assert_eq!(mc.call::<i64>("rust_sum_all", ()).unwrap(), 0);
        assert_eq!(
            mc.call::<i64>("rust_sum_all", (10_i64, 20_i64, 30_i64))
                .unwrap(),
            60
        );
        assert_eq!(
            mc.call::<i64>("rust_sum_all", metacall::Args::new(1..=20_i64))
                .unwrap(),
            210
        );

        // 3. Anonymous first-class closures passed directly into NodeJS.
        let js_script = r#"
            function apply2(cb, a, b) {
                return cb(a, b);
            }
            function map_with(cb, arr) {
                return arr.map(x => cb(x));
            }
            function catch_err(cb) {
                try {
                    cb();
                    return "no-error";
                } catch (e) {
                    return String(e && e.message ? e.message : e);
                }
            }
            module.exports = { apply2, map_with, catch_err };
        "#;

        if common::ensure_loader(&mc, Tag::NodeJS, |mc| {
            mc.load(Tag::NodeJS).memory(js_script)
        }) {
            let add_cb = mc.closure(|a: i64, b: i64| a * 10 + b).unwrap();
            let res: i64 = mc.call("apply2", (&add_cb, 4_i64, 2_i64)).unwrap();
            assert_eq!(res, 42);

            let sq_cb = mc.closure(|x: i64| x * x).unwrap();
            let mapped: Vec<i64> = mc.call("map_with", (&sq_cb, vec![2_i64, 3, 4])).unwrap();
            assert_eq!(mapped, vec![4, 9, 16]);

            // Fallible Rust closure error is catchable as a JS Error in `try/catch`.
            let err_cb = mc
                .closure(|| -> Result<i64, &'static str> { Err("from-rust-err") })
                .unwrap();
            let caught: String = mc.call("catch_err", (&err_cb,)).unwrap();
            assert!(
                caught.contains("from-rust-err"),
                "expected JS catch to see Rust error, got: {caught}"
            );

            // Panicking Rust closure is also catchable in JS `try/catch`.
            let panic_cb = mc.closure(|| -> i64 { panic!("from-rust-panic") }).unwrap();
            let caught_panic: String = mc.call("catch_err", (&panic_cb,)).unwrap();
            assert!(
                caught_panic.contains("from-rust-panic"),
                "expected JS catch to see Rust panic, got: {caught_panic}"
            );

            // Scoped handle registration (`handle.register` and `handle.register_raw`) + tag mismatch guard.
            let h = mc
                .load(Tag::NodeJS)
                .scoped()
                .memory("module.exports = { js_one: () => 1 };")
                .unwrap();
            assert!(matches!(
                h.register(Tag::Python, "wrong_loader", |x: i64| x),
                Err(Error::Register(RegisterError::LoaderMismatch { .. }))
            ));
            h.register(Tag::NodeJS, "handle_double", |x: i64| x * 2)
                .unwrap();
            assert_eq!(h.call::<i64>("handle_double", (21_i64,)).unwrap(), 42);
            h.register_raw(Tag::NodeJS, "handle_count", |args: &[ValueRef<'_>]| {
                args.len() as i64
            })
            .unwrap();
            assert_eq!(h.call::<i64>("handle_count", (1_i64, 2_i64)).unwrap(), 2);
            drop(h);

            drop(add_cb);
            drop(sq_cb);
            drop(err_cb);
            drop(panic_cb);
        }

        // Registered closure must still be alive before teardown.
        assert_eq!(drops.load(Ordering::SeqCst), 0);
        mc.try_destroy().unwrap();
    }

    // Registered closure must be dropped cleanly after `metacall_destroy()`.
    assert_eq!(drops.load(Ordering::SeqCst), 1);
}
