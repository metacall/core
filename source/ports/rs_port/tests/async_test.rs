mod common;

use metacall::{AsyncError, Error, Function, Future, MetaCall, Tag, Value};
use std::{
    future::Future as StdFuture,
    pin::Pin,
    sync::{
        atomic::{AtomicBool, AtomicI64, Ordering},
        Arc, Condvar, Mutex,
    },
    task::{Context, Poll, Wake, Waker},
    time::Duration,
};

/// minimal std-only executor for exercising `std::future::Future` + `Waker` without external deps.
fn run_future<F: StdFuture>(fut: F) -> F::Output {
    struct Parker {
        ready: Mutex<bool>,
        cv: Condvar,
    }

    impl Wake for Parker {
        fn wake(self: Arc<Self>) {
            let mut g = self.ready.lock().unwrap();
            *g = true;
            drop(g);
            self.cv.notify_one();
        }
    }

    let parker = Arc::new(Parker {
        ready: Mutex::new(false),
        cv: Condvar::new(),
    });
    let waker = Waker::from(Arc::clone(&parker));
    let mut cx = Context::from_waker(&waker);
    let mut fut = Box::pin(fut);

    loop {
        match Pin::as_mut(&mut fut).poll(&mut cx) {
            Poll::Ready(out) => return out,
            Poll::Pending => {
                let mut g = parker.ready.lock().unwrap();
                while !*g {
                    g = parker.cv.wait(g).unwrap();
                }
                *g = false;
            }
        }
    }
}

#[test]
fn node_async_futures_rejections_chaining_and_cancellation() {
    let mc = MetaCall::builder().log_null().init().unwrap();

    let script = r#"
        async function resolve_add(a, b) {
            return a + b;
        }
        async function delayed_double(x, ms) {
            return await new Promise(resolve => setTimeout(() => resolve(x * 2), ms));
        }
        async function immediate_reject(msg) {
            throw new Error(msg);
        }
        async function delayed_reject(msg, ms) {
            return await new Promise((_, reject) => setTimeout(() => reject(new Error(msg)), ms));
        }
        async function make_adder(base) {
            return (x) => base + x;
        }
        module.exports = {
            resolve_add,
            delayed_double,
            immediate_reject,
            delayed_reject,
            make_adder,
        };
    "#;

    if !common::ensure_loader(&mc, Tag::NodeJS, |mc| mc.load(Tag::NodeJS).memory(script)) {
        mc.try_destroy().unwrap();
        return;
    }

    // 1. One-shot `mc.call_async` resolves and is `Send` (pollable on another OS thread).
    let send_fut = mc
        .call_async::<i64>("resolve_add", (20_i64, 22_i64))
        .unwrap();
    let sum = std::thread::spawn(move || run_future(send_fut))
        .join()
        .unwrap()
        .unwrap();
    assert_eq!(sum, 42);

    // 2. Immediate rejection via one-shot `call_async` (no UnhandledPromiseRejection race).
    let rej_fut = mc
        .call_async::<i64>("immediate_reject", ("boom-now",))
        .unwrap();
    match run_future(rej_fut) {
        Err(Error::Async(AsyncError::Rejected(thrown))) => {
            assert!(
                thrown.message.contains("boom-now") || thrown.display.contains("boom-now"),
                "unexpected rejection payload: {thrown:?}"
            );
        }
        other => panic!("expected AsyncError::Rejected, got {other:?}"),
    }

    // 3. Delayed timer resolution + rejection via `Future::into_typed`.
    let delayed: Future = mc.call("delayed_double", (21_i64, 10_i64)).unwrap();
    assert_eq!(
        run_future(delayed.into_typed::<i64>().unwrap()).unwrap(),
        42
    );

    let delayed_err: Future = mc.call("delayed_reject", ("later-fail", 10_i64)).unwrap();
    assert!(matches!(
        run_future(delayed_err.into_typed::<i64>().unwrap()),
        Err(Error::Async(AsyncError::Rejected(thrown)))
            if thrown.message.contains("later-fail") || thrown.display.contains("later-fail")
    ));

    // 4. `!Send` MetaCall handle (`Function` / `Value`) via `call_async_local` and `IntoFuture`.
    let adder: Function = run_future(
        mc.call_async_local::<Function>("make_adder", (70_i64,))
            .unwrap(),
    )
    .unwrap();
    assert_eq!(adder.call::<i64>((7_i64,)).unwrap(), 77);
    drop(adder);

    let raw_fut: Future = mc.call("resolve_add", (3_i64, 4_i64)).unwrap();
    let raw_val: Value = run_future(async move { raw_fut.await }).unwrap();
    assert_eq!(raw_val.try_as::<i64>().unwrap(), 7);
    drop(raw_val);

    // 5. Zero-executor `block_on` and `block_on_timeout`.
    let f_block: Future = mc.call("delayed_double", (15_i64, 10_i64)).unwrap();
    assert_eq!(f_block.block_on::<i64>().unwrap(), 30);

    let f_slow: Future = mc.call("delayed_double", (1_i64, 150_i64)).unwrap();
    assert!(matches!(
        f_slow.block_on_timeout::<i64>(Duration::from_millis(15)),
        Err(Error::Async(AsyncError::Timeout))
    ));

    // 6. Callback chaining (`.then` / `.catch` / `.await_with`) + panic inside callback.
    let observed = Arc::new(AtomicI64::new(0));
    let obs_clone = Arc::clone(&observed);
    let f1: Future = mc.call("delayed_double", (5_i64, 10_i64)).unwrap(); // 10
    let f2 = f1
        .then(|v| v.try_as::<i64>().unwrap() * 2) // 20
        .unwrap();
    let f3 = f2
        .then(move |v| {
            let n = v.try_as::<i64>().unwrap() + 3; // 23
            obs_clone.store(n, Ordering::SeqCst);
            n
        })
        .unwrap();
    assert_eq!(f3.block_on::<i64>().unwrap(), 23);
    assert_eq!(observed.load(Ordering::SeqCst), 23);
    drop(f2);
    drop(f1);

    // `.catch` recovers a rejected promise cleanly.
    let caught: Future = mc
        .call::<Future>("delayed_reject", ("recoverable", 10_i64))
        .unwrap()
        .catch(|_| 999_i64)
        .unwrap();
    assert_eq!(caught.block_on::<i64>().unwrap(), 999);

    // Panic inside `.then` callback must be caught by `catch_unwind` (never abort/UB).
    // note: `node_loader` converts returned `METACALL_THROWABLE` without calling `napi_throw`,
    // so the chained promise settles with an exception/map value carrying the panic message.
    let panicked_ran = Arc::new(AtomicBool::new(false));
    let pr = Arc::clone(&panicked_ran);
    let f_panic: Future = mc
        .call::<Future>("resolve_add", (1_i64, 2_i64))
        .unwrap()
        .then(move |_| -> i64 {
            pr.store(true, Ordering::SeqCst);
            panic!("callback panic must not unwind across FFI");
        })
        .unwrap();
    let panic_val = f_panic.as_ref().block_on::<Value>().unwrap();
    assert!(panicked_ran.load(Ordering::SeqCst));
    assert!(!panic_val.is_null());
    let serialized = panic_val
        .serialize()
        .unwrap_or_else(|_| format!("{panic_val:?}"));
    assert!(
        serialized.contains("callback panic must not unwind across FFI"),
        "expected panic payload in settled value, got: {serialized}"
    );
    drop(panic_val);
    drop(f_panic);

    // 7. `Function::call_async` / `call_async_local` / `await_with`, `Future::into_local`,
    // `Future::await_with`, ambient `metacall::call_async*`, scoped handle `call_async*`,
    // `try_destroy` refusal while `MetaCallFuture` is live, and drop cancellation.
    let add_fn = mc.function("resolve_add").unwrap();
    assert_eq!(
        run_future(add_fn.call_async::<i64>((5_i64, 6_i64)).unwrap()).unwrap(),
        11
    );
    assert_eq!(
        run_future(add_fn.as_ref().call_async::<i64>((7_i64, 8_i64)).unwrap()).unwrap(),
        15
    );
    assert_eq!(
        run_future(add_fn.call_async_local::<i64>((9_i64, 1_i64)).unwrap()).unwrap(),
        10
    );
    let aw_fn = add_fn
        .await_with(
            (3_i64, 4_i64),
            |v| v.try_as::<i64>().unwrap() * 10,
            |_| -1_i64,
        )
        .unwrap();
    assert_eq!(aw_fn.block_on::<i64>().unwrap(), 70);
    drop(add_fn);

    let local_fut: Future = mc.call("resolve_add", (12_i64, 30_i64)).unwrap();
    assert_eq!(
        run_future(local_fut.into_local::<i64>().unwrap()).unwrap(),
        42
    );

    let aw_fut = mc
        .call::<Future>("delayed_reject", ("aw-err", 10_i64))
        .unwrap()
        .await_with(|_| 0_i64, |_| 123_i64)
        .unwrap();
    assert_eq!(aw_fut.block_on::<i64>().unwrap(), 123);

    assert_eq!(
        run_future(metacall::call_async::<i64>("resolve_add", (1_i64, 2_i64)).unwrap()).unwrap(),
        3
    );
    assert_eq!(
        run_future(metacall::call_async_local::<i64>("resolve_add", (4_i64, 5_i64)).unwrap())
            .unwrap(),
        9
    );

    let h = mc
        .load(Tag::NodeJS)
        .scoped()
        .memory("module.exports = { ping: async () => 101 };")
        .unwrap();
    let ping = h.call_async::<i64>("ping", ()).unwrap();
    assert_eq!(run_future(ping).unwrap(), 101);
    let ping_local = h.call_async_local::<i64>("ping", ()).unwrap();
    assert_eq!(run_future(ping_local).unwrap(), 101);
    drop(h);

    let live_send = mc
        .call_async::<i64>("delayed_double", (9_i64, 25_i64))
        .unwrap();
    let mc = match mc.try_destroy() {
        Ok(()) => panic!("expected try_destroy to fail while MetaCallFuture is alive"),
        Err((mc, metacall::DestroyError::ActiveReferences { count })) => {
            assert!(count >= 1);
            mc
        }
        Err((_, other)) => panic!("unexpected DestroyError: {other:?}"),
    };
    drop(live_send);

    mc.try_destroy().unwrap();
}
