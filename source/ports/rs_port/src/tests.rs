//! unconditional core unit tests (no optional language loaders required).

use crate::{
    call::{hlist::ArgBuf, ArgsGuard, IntoArgs},
    error::{CallError, ConversionError, DestroyError, Error, InitError, LoadError, SerialError},
    Args, Bytes, BytesRef, Exception, FromValueOwned, IntoValue, MetaCall, Pointer, StrRef, Tag,
    Throwable, Value, ValueRef, ValueType, ValueView, MIN_CORE_VERSION,
};
use metacall_sys::{
    metacall_value_create_array, metacall_value_create_double, metacall_value_create_int,
    metacall_value_create_map, metacall_value_create_string, metacall_value_t,
};
use std::{
    collections::{BTreeMap, HashMap},
    ffi::{c_char, CStr, CString},
    ptr,
};

#[test]
fn scalar_round_trips_and_views() {
    let null_v = Value::null().unwrap();
    assert!(null_v.is_null());
    assert!(matches!(null_v.view(), ValueView::Null));
    assert_eq!(null_v.try_as::<()>().unwrap(), ());

    let bool_v = true.into_value().unwrap();
    assert!(matches!(bool_v.view(), ValueView::Bool(true)));
    assert!(bool_v.try_as::<bool>().unwrap());

    let char_v = 'Z'.into_value().unwrap();
    assert!(matches!(char_v.view(), ValueView::Char(90)));
    assert_eq!(char_v.try_as::<char>().unwrap(), 'Z');

    let i8_v = (-42_i8).into_value().unwrap();
    assert!(matches!(i8_v.view(), ValueView::Char(-42)));
    assert_eq!(i8_v.try_as::<i8>().unwrap(), -42);

    let i16_v = (-1234_i16).into_value().unwrap();
    assert!(matches!(i16_v.view(), ValueView::Short(-1234)));
    assert_eq!(i16_v.try_as::<i16>().unwrap(), -1234);

    let i32_v = 987_654_i32.into_value().unwrap();
    assert!(matches!(i32_v.view(), ValueView::Int(987_654)));
    assert_eq!(i32_v.try_as::<i32>().unwrap(), 987_654);

    let i64_v = 123_456_789_i64.into_value().unwrap();
    assert!(matches!(i64_v.view(), ValueView::Long(123_456_789)));
    assert_eq!(i64_v.try_as::<i64>().unwrap(), 123_456_789);

    let f32_v = 1.5_f32.into_value().unwrap();
    assert!(matches!(f32_v.view(), ValueView::Float(v) if (v - 1.5).abs() < f32::EPSILON));
    assert!((f32_v.try_as::<f32>().unwrap() - 1.5).abs() < f32::EPSILON);

    let f64_v = 3.25_f64.into_value().unwrap();
    assert!(matches!(f64_v.view(), ValueView::Double(v) if (v - 3.25).abs() < f64::EPSILON));
    assert!((f64_v.try_as::<f64>().unwrap() - 3.25).abs() < f64::EPSILON);
}

#[test]
fn strict_unit_and_option_semantics() {
    let int_v = 42_i32.into_value().unwrap();
    assert!(matches!(
        int_v.try_as::<()>(),
        Err(ConversionError::TypeMismatch {
            expected: "null",
            actual: Some(ValueType::Int),
        })
    ));

    let none_v = Option::<i32>::None.into_value().unwrap();
    assert_eq!(none_v.try_as::<Option<i32>>().unwrap(), None);
    assert_eq!(none_v.try_as::<Option<()>>().unwrap(), None);

    let some_v = Some(7_i32).into_value().unwrap();
    assert_eq!(some_v.try_as::<Option<i32>>().unwrap(), Some(7));

    // verify ACCEPTS_THROWABLE propagation at compile time.
    const {
        assert!(!<i32 as FromValueOwned>::ACCEPTS_THROWABLE);
        assert!(!<Option<i32> as FromValueOwned>::ACCEPTS_THROWABLE);
        assert!(<Throwable as FromValueOwned>::ACCEPTS_THROWABLE);
        assert!(<Option<Throwable> as FromValueOwned>::ACCEPTS_THROWABLE);
        assert!(<Result<i32, Throwable> as FromValueOwned>::ACCEPTS_THROWABLE);
        assert!(<Value as FromValueOwned>::ACCEPTS_THROWABLE);
    }
}

#[test]
fn numeric_coercion_and_saturation_edges() {
    // exact whole double -> integer succeeds (JS interop).
    let d42 = 42.0_f64.into_value().unwrap();
    assert_eq!(d42.try_as::<i32>().unwrap(), 42);
    assert_eq!(d42.try_as::<u64>().unwrap(), 42);

    // fractional and non-finite floats must fail, never truncate.
    let frac = 42.5_f64.into_value().unwrap();
    assert!(matches!(
        frac.try_as::<i32>(),
        Err(ConversionError::NotAnInteger { .. })
    ));

    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let v = bad.into_value().unwrap();
        assert!(matches!(
            v.try_as::<i64>(),
            Err(ConversionError::NotAnInteger { .. })
        ));
    }

    // 2^63 is exact in f64 and equals `i64::MAX as f64`: must NOT saturate to `i64::MAX`.
    let two_pow_63 = (2.0_f64).powi(63).into_value().unwrap();
    assert!(matches!(
        two_pow_63.try_as::<i64>(),
        Err(ConversionError::IntOverflow { .. })
    ));
    // but 2^63 fits in u64 cleanly.
    assert_eq!(two_pow_63.try_as::<u64>().unwrap(), 1_u64 << 63);

    // -2^63 is exact i64::MIN.
    let neg_two_pow_63 = (-(2.0_f64).powi(63)).into_value().unwrap();
    assert_eq!(neg_two_pow_63.try_as::<i64>().unwrap(), i64::MIN);

    // 2^64 overflows u64.
    let two_pow_64 = (2.0_f64).powi(64).into_value().unwrap();
    assert!(matches!(
        two_pow_64.try_as::<u64>(),
        Err(ConversionError::IntOverflow { .. })
    ));

    // signed/unsigned bounds.
    let neg = (-1_i32).into_value().unwrap();
    assert!(matches!(
        neg.try_as::<u32>(),
        Err(ConversionError::IntOverflow { .. })
    ));

    let big = 100_000_i32.into_value().unwrap();
    assert!(matches!(
        big.try_as::<i16>(),
        Err(ConversionError::IntOverflow { .. })
    ));

    // non-ASCII char must fail cleanly instead of truncating.
    assert!(matches!(
        '😀'.into_value(),
        Err(ConversionError::InvalidChar('😀'))
    ));

    // int -> float widening works.
    let i = 7_i32.into_value().unwrap();
    assert_eq!(i.try_as::<f64>().unwrap(), 7.0);
    assert_eq!(i.try_as::<f32>().unwrap(), 7.0);
}

#[test]
fn strings_buffers_and_utf8_edge_cases() {
    // short stack path + empty + long heap path (> 128 bytes).
    for sample in ["", "hello", &"a".repeat(256)] {
        let v = sample.into_value().unwrap();
        assert_eq!(v.try_as::<&str>().unwrap(), sample);
        assert_eq!(v.try_as::<StrRef<'_>>().unwrap(), sample);
        assert_eq!(v.try_as::<String>().unwrap(), sample);
    }

    // CStr / CString direct path.
    let cstr: &CStr = c"direct-cstr";
    let v = cstr.into_value().unwrap();
    assert_eq!(v.try_as::<&str>().unwrap(), "direct-cstr");
    let cstring = CString::new("owned-cstr").unwrap();
    let v = cstring.into_value().unwrap();
    assert_eq!(v.try_as::<&str>().unwrap(), "owned-cstr");

    // embedded NUL rejected.
    assert!(matches!(
        "bad\0str".into_value(),
        Err(ConversionError::NulByte)
    ));

    // invalid UTF-8 bytes from C: view() stays infallible, as_str() reports InvalidUtf8.
    let invalid_c = [0xFF_u8, 0xFE, 0x00];
    let raw = unsafe { metacall_value_create_string(invalid_c.as_ptr().cast::<c_char>(), 2) };
    let val = unsafe { Value::from_raw_owned(raw) }.unwrap();
    match val.view() {
        ValueView::String(s) => {
            assert_eq!(s.as_bytes(), &[0xFF, 0xFE]);
            assert!(s.as_str().is_err());
        }
        other => panic!("expected String view, got {other:?}"),
    }
    assert!(matches!(
        val.try_as::<&str>(),
        Err(ConversionError::InvalidUtf8(_))
    ));

    // Bytes / BytesRef map to METACALL_BUFFER, distinct from Vec<u8> -> METACALL_ARRAY.
    let buf_val = Bytes(vec![0, 1, 2, 255]).into_value().unwrap();
    assert_eq!(buf_val.kind(), Some(ValueType::Buffer));
    assert_eq!(
        buf_val.try_as::<BytesRef<'_>>().unwrap().as_slice(),
        &[0, 1, 2, 255]
    );
    assert_eq!(buf_val.into_rust::<Bytes>().unwrap().0, vec![0, 1, 2, 255]);

    let empty_buf = BytesRef(&[]).into_value().unwrap();
    assert_eq!(empty_buf.try_as::<BytesRef<'_>>().unwrap().as_slice(), &[]);

    let arr_u8 = vec![1_u8, 2, 200].into_value().unwrap();
    assert_eq!(arr_u8.kind(), Some(ValueType::Array));
    assert_eq!(arr_u8.try_as::<Vec<u8>>().unwrap(), vec![1, 2, 200]);
}

#[test]
fn arrays_and_maps_views_and_malformed_entries() {
    // empty array must not create invalid slice over footer.
    let empty_arr = Vec::<i32>::new().into_value().unwrap();
    let arr_ref = empty_arr.as_ref().as_array().unwrap();
    assert!(arr_ref.is_empty());
    assert_eq!(arr_ref.len(), 0);
    assert_eq!(arr_ref.iter().count(), 0);

    // forward + reverse exact-size iteration.
    let arr = vec![10_i32, 20, 30].into_value().unwrap();
    let aref = arr.as_ref().as_array().unwrap();
    assert_eq!(aref.len(), 3);
    let rev: Vec<i32> = aref
        .iter()
        .rev()
        .map(|v| v.try_as::<i32>().unwrap())
        .collect();
    assert_eq!(rev, vec![30, 20, 10]);
    assert_eq!(arr.at(1).unwrap().try_as::<i32>().unwrap(), 20);
    assert!(arr.at(99).is_none());

    // HashMap + BTreeMap round-trips and zero-alloc `get`.
    let mut map = BTreeMap::new();
    map.insert("alpha".to_owned(), 1_i32);
    map.insert("beta".to_owned(), 2_i32);
    let map_val = (&map).into_value().unwrap();
    assert_eq!(map_val.get("beta").unwrap().try_as::<i32>().unwrap(), 2);
    assert!(map_val.get("missing").is_none());
    let roundtrip: HashMap<String, i32> = map_val.try_as().unwrap();
    assert_eq!(roundtrip.get("alpha"), Some(&1));
    assert_eq!(roundtrip.get("beta"), Some(&2));

    // malformed map entry (1-element tuple instead of 2-element pair) rejected by try_iter/FromValue.
    let bad_entry = unsafe {
        let one = metacall_value_create_int(7);
        let pair = [one];
        let bad_tuple = metacall_value_create_array(pair.as_ptr(), 1);
        let entries = [bad_tuple];
        let raw_map = metacall_value_create_map(entries.as_ptr(), 1);
        Value::from_raw_owned(raw_map).unwrap()
    };
    assert!(matches!(
        bad_entry.try_as::<HashMap<String, i32>>(),
        Err(ConversionError::MalformedMapEntry)
    ));
    // convenience iter skips malformed slots without panicking.
    assert_eq!(bad_entry.as_ref().as_map().unwrap().iter().count(), 0);
}

#[test]
fn pointer_is_non_owning_and_copy() {
    let local: i32 = 12345;
    let addr = (&local as *const i32).cast_mut().cast();
    let ptr_val = Pointer::new(addr).into_value().unwrap();
    let cloned = ptr_val.clone();
    assert_eq!(ptr_val.try_as::<Pointer>().unwrap().as_ptr(), addr);
    assert_eq!(cloned.try_as::<Pointer>().unwrap().as_ptr(), addr);
    drop(ptr_val);
    drop(cloned);
    // stack local is still completely untouched.
    assert_eq!(local, 12345);
}

#[test]
fn exception_creation_null_fields_and_clone() {
    let ex = Exception::new("boom", Some("ValueError"), 42, Some("at line 1")).unwrap();
    assert_eq!(ex.message().unwrap(), "boom");
    assert_eq!(ex.label().unwrap(), "ValueError");
    assert_eq!(ex.code(), 42);
    assert_eq!(ex.stacktrace().unwrap(), "at line 1");

    let cloned = ex.clone();
    drop(ex);
    assert_eq!(cloned.message().unwrap(), "boom");
    let snap = cloned.as_ref().to_thrown_error();
    assert_eq!(snap.message, "boom");
    assert_eq!(snap.label.as_deref(), Some("ValueError"));
    assert_eq!(snap.code, 42);

    // optional None label & stacktrace substitute empty strings (avoiding node_loader NULL crash).
    let sparse = Exception::new("only message", None, 0, None).unwrap();
    assert_eq!(sparse.message().unwrap(), "only message");
    assert_eq!(sparse.label().unwrap(), "");
    assert_eq!(sparse.stacktrace().unwrap(), "");
    assert_eq!(sparse.to_thrown_error().message, "only message");
    assert!(sparse.to_string().contains("only message"));
    let sparse_val: Value = sparse.into();
    assert_eq!(sparse_val.kind(), Some(ValueType::Exception));
}

#[test]
fn args_guard_handles_in_place_cast_and_argbuf_spill() {
    // simulate `metacallfv_s` destroying `args[0]` and writing a replacement value in place.
    let mut slots = [ptr::null_mut::<metacall_value_t>(); 2];
    {
        let mut guard = ArgsGuard::new(&mut slots);
        guard.push(unsafe { metacall_value_create_int(1) });
        guard.push(unsafe { metacall_value_create_int(2) });
        let slice = guard.as_mut_slice();
        unsafe {
            metacall_sys::metacall_value_destroy(slice[0]);
            slice[0] = metacall_value_create_double(1.0);
        }
    }

    // ArgBuf spills smoothly past the 16-slot inline buffer and cleans up all 20 entries on drop.
    let mut buf = ArgBuf::new();
    for i in 0..20_i32 {
        buf.push(i.into_raw_value().unwrap());
    }
    assert_eq!(buf.as_mut_slice().len(), 20);
    drop(buf);

    // mid-tuple conversion error destroys earlier args cleanly without leaking.
    let res = (1_i32, "bad\0mid", 3_i32).with_raw_args(|_| ());
    assert!(matches!(res, Err(ConversionError::NulByte)));

    // Args::new with 0 and 20 items works without panic or leak.
    let empty_len = Args::new(std::iter::empty::<i32>())
        .with_raw_args(|slice| slice.len())
        .unwrap();
    assert_eq!(empty_len, 0);
    let many_len = Args::new(0..20_i32)
        .with_raw_args(|slice| slice.len())
        .unwrap();
    assert_eq!(many_len, 20);
}

#[test]
fn tag_extensions_and_custom() {
    assert_eq!(Tag::from_extension("py"), Some(Tag::Python));
    assert_eq!(Tag::from_extension("mjs"), Some(Tag::NodeJS));
    assert_eq!(Tag::from_extension("unknown"), None);
    assert_eq!(Tag::from_package_extension("wasm"), Some(Tag::Wasm));

    let custom = Tag::Custom("zig".into());
    assert_eq!(custom.as_str(), "zig");
    assert_eq!(custom.as_cstr().unwrap().as_ref(), c"zig");

    let bad = Tag::Custom("bad\0tag".into());
    assert!(matches!(bad.as_cstr(), Err(ConversionError::NulByte)));
}

#[test]
fn runtime_singleton_version_and_try_destroy() {
    let ver = MetaCall::version();
    assert!(ver.hex >= MIN_CORE_VERSION);
    assert!(!ver.version_str.is_empty());

    // ambient call, serialize, deserialize, and inspect before init fail cleanly.
    assert!(matches!(
        crate::call::<i32>("anything", ()),
        Err(Error::Call(CallError::NotInitialized))
    ));
    assert!(matches!(
        crate::serialize(1_i32),
        Err(SerialError::NotInitialized)
    ));
    assert!(matches!(
        crate::deserialize::<Value>("1"),
        Err(SerialError::NotInitialized)
    ));
    assert!(matches!(crate::inspect(), Err(SerialError::NotInitialized)));

    // `Tag::Extension` loader options are rejected upfront (avoiding C core's preloaded ext leak).
    assert!(matches!(
        MetaCall::builder()
            .log_null()
            .loader_options(Tag::Extension, ())
            .init(),
        Err(InitError::LoaderOptionsFailed { tag }) if tag == "ext"
    ));

    let mc = MetaCall::builder()
        .log_null()
        .fork_safe(true)
        .args(["rs_port_test", "--mode=unit"])
        .init()
        .unwrap();

    assert!(MetaCall::is_initialized(None));

    // double init is rejected.
    assert!(matches!(
        MetaCall::init(),
        Err(InitError::AlreadyInitialized)
    ));

    // live Value prevents try_destroy until dropped.
    let v = 99_i32.into_value().unwrap();
    let mc = match mc.try_destroy() {
        Ok(()) => panic!("expected try_destroy to fail while Value is alive"),
        Err((mc, DestroyError::ActiveReferences { count })) => {
            assert_eq!(count, 1);
            mc
        }
    };

    drop(v);
    mc.try_destroy()
        .expect("try_destroy should succeed once Value is dropped");
    assert!(!MetaCall::is_initialized(None));

    // ambient call after destroy fails cleanly.
    assert!(matches!(
        crate::call::<i32>("anything", ()),
        Err(Error::Call(CallError::NotInitialized))
    ));

    // verify ValueRef::from_raw(NULL) returns None.
    assert!(unsafe { ValueRef::from_raw(ptr::null_mut()) }.is_none());

    // uninitialized LoadBuilder with invalid options reports NotInitialized, not InvalidOptions.
    assert!(matches!(
        crate::load(Tag::NodeJS).options("bad\0opt").memory("x"),
        Err(LoadError::NotInitialized)
    ));
}

#[test]
fn tag_equality_value_accessors_and_error_helpers() {
    use std::collections::HashSet;

    // Tag equality and hashing normalize on `as_str()`.
    let custom_py = Tag::Custom("py".into());
    assert_eq!(custom_py, Tag::Python);
    assert_eq!(Tag::custom("node"), Tag::NodeJS);
    assert_eq!("py".parse::<Tag>().unwrap(), Tag::Python);
    assert_eq!(Tag::Python, "py");
    let mut set = HashSet::new();
    set.insert(Tag::Python);
    assert!(set.contains(&custom_py));

    // Value convenience accessors + Bytes/StrRef Deref & symmetric PartialEq.
    let s = "hello".into_value().unwrap();
    assert_eq!(s.as_str(), Some("hello"));
    assert_eq!(s.type_name(), "String");
    if let ValueView::String(sr) = s.view() {
        assert_eq!("hello", sr);
        assert_eq!(sr, String::from("hello"));
    } else {
        panic!("expected string");
    }

    let b = Bytes::from(&b"abc"[..]);
    assert_eq!(&*b, b"abc");
    assert_eq!(b, b"abc".as_slice());
    let bv = b.clone().into_value().unwrap();
    assert_eq!(bv.as_bytes(), Some(b"abc".as_slice()));
    let vec_bytes: Vec<u8> = b.into();
    assert_eq!(vec_bytes, b"abc");

    let arr = vec![10_i32, 20, 30].into_value().unwrap();
    let arr_ref = arr.as_array().unwrap();
    assert_eq!(arr_ref.first().unwrap().try_as::<i32>().unwrap(), 10);
    assert_eq!(arr_ref.last().unwrap().try_as::<i32>().unwrap(), 30);

    let mut map = HashMap::new();
    map.insert("k", 7_i32);
    let mv = map.into_value().unwrap();
    assert!(mv.as_map().unwrap().contains_key("k"));
    assert!(!mv.as_map().unwrap().contains_key("missing"));

    // Error query helpers + Clone.
    let nf = Error::Call(CallError::NotFound {
        name: "f".to_owned(),
    });
    assert!(nf.is_not_found());
    assert!(!nf.is_not_initialized());
    assert!(nf.clone().is_not_found());

    let ni = Error::Load(LoadError::NotInitialized);
    assert!(ni.is_not_initialized());

    let ver = crate::version();
    assert!(!ver.to_string().is_empty());
    assert_eq!(ValueType::Int.to_string(), "int");
}

// ---------------------------------------------------------------------------
// Pure-Rust Miri-safe tests for the async state machine (`AwaitCtx`, `FutureSlot`, `BlockSlot`)
// ---------------------------------------------------------------------------

#[test]
fn miri_await_ctx_claim_and_reclaim_invariants() {
    use crate::types::future::AwaitCtx;
    use std::sync::Arc;

    // case 1: normal callback claim drops C ref cleanly.
    let ctx = AwaitCtx::new(42_u32);
    let c_ptr = AwaitCtx::into_c_ptr(&ctx);
    assert_eq!(Arc::strong_count(&ctx), 2);
    let claimed = unsafe { AwaitCtx::<u32>::claim_from_c(c_ptr) }.unwrap();
    assert_eq!(*claimed.state(), 42);
    drop(claimed);
    assert_eq!(Arc::strong_count(&ctx), 1);

    // case 2: pre-attach NULL return without callback invocation reclaims cleanly.
    let ctx2 = AwaitCtx::new(7_u32);
    let c_ptr2 = AwaitCtx::into_c_ptr(&ctx2);
    assert_eq!(Arc::strong_count(&ctx2), 2);
    unsafe { ctx2.reclaim_on_null(c_ptr2) };
    assert_eq!(Arc::strong_count(&ctx2), 1);

    // case 3: callback ran synchronously AND then C returned NULL -> zero double-free.
    let ctx3 = AwaitCtx::new(9_u32);
    let c_ptr3 = AwaitCtx::into_c_ptr(&ctx3);
    let claimed3 = unsafe { AwaitCtx::<u32>::claim_from_c(c_ptr3) }.unwrap();
    drop(claimed3);
    unsafe { ctx3.reclaim_on_null(c_ptr3) };
    assert_eq!(Arc::strong_count(&ctx3), 1);
}

#[test]
fn miri_future_slot_waker_inline_repoll_and_cancel() {
    use crate::types::future::FutureSlot;
    use std::{
        sync::{
            atomic::{AtomicUsize, Ordering},
            Arc,
        },
        task::{Context, Poll, Wake, Waker},
    };

    struct InlineRepollWaker {
        slot: Arc<FutureSlot<i32>>,
        wakes: AtomicUsize,
        polled_ready: AtomicUsize,
    }

    impl Wake for InlineRepollWaker {
        fn wake(self: Arc<Self>) {
            self.wakes.fetch_add(1, Ordering::SeqCst);
            // re-poll synchronously inside `wake()` to prove `complete()` dropped the lock first.
            let w = Waker::from(Arc::clone(&self));
            let mut cx = Context::from_waker(&w);
            if let Poll::Ready(Ok(v)) = self.slot.poll(&mut cx) {
                assert_eq!(v, 123);
                self.polled_ready.fetch_add(1, Ordering::SeqCst);
            }
        }
    }

    let slot = Arc::new(FutureSlot::<i32>::new());
    let waker_state = Arc::new(InlineRepollWaker {
        slot: Arc::clone(&slot),
        wakes: AtomicUsize::new(0),
        polled_ready: AtomicUsize::new(0),
    });
    let waker = Waker::from(Arc::clone(&waker_state));
    let mut cx = Context::from_waker(&waker);

    assert!(matches!(slot.poll(&mut cx), Poll::Pending));
    // second poll with identical waker exercises `will_wake` fast path.
    assert!(matches!(slot.poll(&mut cx), Poll::Pending));

    slot.complete(Ok(123));
    assert_eq!(waker_state.wakes.load(Ordering::SeqCst), 1);
    assert_eq!(waker_state.polled_ready.load(Ordering::SeqCst), 1);

    // drop-cancellation suppresses waking and marks slot cancelled.
    let slot2 = Arc::new(FutureSlot::<String>::new());
    assert!(!slot2.is_cancelled());
    slot2.cancel();
    assert!(slot2.is_cancelled());
    slot2.complete(Ok("dropped".to_owned()));
}

#[test]
#[should_panic(expected = "metacall future polled after completion")]
fn miri_future_slot_repoll_after_ready_panics() {
    use crate::types::future::FutureSlot;
    use std::{
        sync::Arc,
        task::{Context, Poll, Wake, Waker},
    };

    struct NoopWake;
    impl Wake for NoopWake {
        fn wake(self: Arc<Self>) {}
    }

    let slot = FutureSlot::<i32>::new();
    slot.complete(Ok(1));
    let w = Waker::from(Arc::new(NoopWake));
    let mut cx = Context::from_waker(&w);
    assert!(matches!(slot.poll(&mut cx), Poll::Ready(Ok(1))));
    let _ = slot.poll(&mut cx);
}

#[test]
fn miri_block_slot_settle_and_timeout() {
    use crate::{error::AsyncError, types::future::BlockSlot};
    use std::{sync::Arc, time::Duration};

    let slot = Arc::new(BlockSlot::<i32>::new());
    let producer = Arc::clone(&slot);
    let handle = std::thread::spawn(move || {
        producer.complete(Ok(55));
    });
    assert_eq!(slot.wait().unwrap(), 55);
    handle.join().unwrap();

    let stuck = BlockSlot::<i32>::new();
    assert!(matches!(
        stuck.wait_timeout(Duration::from_millis(5)),
        Err(Error::Async(AsyncError::Timeout))
    ));
    assert!(stuck.is_cancelled());

    // Duration::MAX must not overflow Instant::now() + timeout.
    let big_slot = Arc::new(BlockSlot::<i32>::new());
    let big_prod = Arc::clone(&big_slot);
    let big_handle = std::thread::spawn(move || {
        big_prod.complete(Ok(88));
    });
    assert_eq!(big_slot.wait_timeout(Duration::MAX).unwrap(), 88);
    big_handle.join().unwrap();
}

#[cfg(feature = "serde")]
#[test]
fn serde_direct_round_trip_zero_copy_and_edges() {
    use crate::serde::{from_value, to_value, Serde};
    use serde::{Deserialize, Serialize};

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    enum Status {
        Idle,
        Code(u32),
        Pair(i32, String),
        Detail { ok: bool, note: Option<String> },
    }

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    struct Payload {
        flag: bool,
        count: u32,
        big: i64,
        ratio: f64,
        glyph: char,
        ascii: char,
        label: String,
        tags: Vec<String>,
        status: Vec<Status>,
        maybe: Option<i32>,
        none: Option<i32>,
        scores: BTreeMap<String, i32>,
    }

    let mut scores = BTreeMap::new();
    scores.insert("rust".to_owned(), 100);
    scores.insert("node".to_owned(), 95);

    let input = Payload {
        flag: true,
        count: 42,
        big: -987_654_321,
        ratio: 3.5,
        glyph: '🦀',
        ascii: 'A',
        label: "direct-serde".to_owned(),
        tags: vec!["ffi".to_owned(), "zero-json".to_owned()],
        status: vec![
            Status::Idle,
            Status::Code(200),
            Status::Pair(-1, "err".to_owned()),
            Status::Detail {
                ok: true,
                note: Some("done".to_owned()),
            },
        ],
        maybe: Some(7),
        none: None,
        scores,
    };

    let mc_val = to_value(&input).unwrap();
    assert_eq!(mc_val.kind(), Some(ValueType::Map));
    let decoded: Payload = from_value(mc_val.as_ref()).unwrap();
    assert_eq!(decoded, input);

    // Serde<T> IntoValue / FromValueOwned path.
    let wrapped = Serde(&input).into_value().unwrap();
    let Serde(owned_decoded): Serde<Payload> = wrapped.into_rust().unwrap();
    assert_eq!(owned_decoded, input);

    // true zero-copy borrowing of `&'de str` and `&'de [u8]` directly from pinned C storage.
    #[derive(Debug, Deserialize)]
    struct Borrowed<'a> {
        #[serde(borrow)]
        text: &'a str,
    }
    let mut raw_map = BTreeMap::new();
    raw_map.insert("text".to_owned(), "pinned-in-c".to_owned());
    let pinned = raw_map.into_value().unwrap();
    let borrowed: Borrowed<'_> = from_value(pinned.as_ref()).unwrap();
    assert_eq!(borrowed.text, "pinned-in-c");
    assert_eq!(
        borrowed.text.as_ptr(),
        pinned.get("text").unwrap().as_str().unwrap().as_ptr()
    );

    let pinned_buf = Bytes(vec![10, 20, 30, 40]).into_value().unwrap();
    let borrowed_bytes: &[u8] = from_value(pinned_buf.as_ref()).unwrap();
    assert_eq!(borrowed_bytes, &[10, 20, 30, 40]);
    assert_eq!(
        borrowed_bytes.as_ptr(),
        pinned_buf.as_ref().as_bytes().unwrap().as_ptr()
    );

    // METACALL_CHAR decodes into Rust `char` via serde too.
    let mc_char = 'K'.into_value().unwrap();
    assert_eq!(from_value::<char>(mc_char.as_ref()).unwrap(), 'K');

    // JS-style Double(42.0) coerces into u32; fractional 42.5 fails cleanly.
    let d42 = 42.0_f64.into_value().unwrap();
    assert_eq!(from_value::<u32>(d42.as_ref()).unwrap(), 42);
    let dfrac = 42.5_f64.into_value().unwrap();
    assert!(matches!(
        from_value::<u32>(dfrac.as_ref()),
        Err(ConversionError::NotAnInteger { .. })
    ));

    // i128 / u128 rejected explicitly.
    assert!(matches!(to_value(&1_i128), Err(ConversionError::Serde(_))));
    assert!(matches!(to_value(&1_u128), Err(ConversionError::Serde(_))));

    // non-serde MetaCall handle fails via `deserialize_any` (untagged enum) as well as typed paths,
    // but is skipped cleanly when present as an unknown struct field.
    let ptr_v = Pointer::new(ptr::null_mut()).into_value().unwrap();
    assert!(matches!(
        from_value::<i32>(ptr_v.as_ref()),
        Err(ConversionError::TypeMismatch { .. })
    ));
    #[derive(Debug, Deserialize)]
    #[serde(untagged)]
    #[allow(dead_code)]
    enum AnyVal {
        Int(i64),
        Str(String),
    }
    assert!(matches!(
        from_value::<AnyVal>(ptr_v.as_ref()),
        Err(ConversionError::Serde(msg)) if msg.contains("Pointer")
    ));
    assert!(from_value::<serde::de::IgnoredAny>(ptr_v.as_ref()).is_ok());

    // externally-tagged unit variants require a string, not a map `{"Idle": null}`.
    let mut bad_unit = BTreeMap::new();
    bad_unit.insert("Idle".to_owned(), ());
    let bad_unit_val = bad_unit.into_value().unwrap();
    assert!(matches!(
        from_value::<Status>(bad_unit_val.as_ref()),
        Err(ConversionError::TypeMismatch { .. })
    ));

    // dangling serialize_key without value is rejected cleanly (no silent drop).
    struct BadMap;
    impl Serialize for BadMap {
        fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
            use serde::ser::SerializeMap;
            let mut m = serializer.serialize_map(Some(1))?;
            m.serialize_key("orphan")?;
            m.end()
        }
    }
    assert!(matches!(to_value(&BadMap), Err(ConversionError::Serde(_))));
}
