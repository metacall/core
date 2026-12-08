use metacall::{
    initialize, is_initialized,
    load::{self, Tag},
    metacall, MetaCallException,
};
use std::env;

#[test]
fn metacall_exception() {
    let _d = initialize().unwrap();

    assert!(is_initialized());

    let val = MetaCallException::new("message", "label", 123, "stacktrace").unwrap();

    assert_eq!(val.message(), "message");
    assert_eq!(val.label(), "label");
    assert_eq!(val.stacktrace(), "stacktrace");
    assert_eq!(val.code(), 123);

    // Clones share the exception, so dropping them in any order is fine
    let cloned_val = val.clone();

    drop(val);
    assert_eq!(cloned_val.message(), "message");
    drop(cloned_val);

    let tests_dir = env::current_dir().unwrap().join("tests/scripts");
    let js_test_file = tests_dir.join("script.js");

    if load::from_single_file(Tag::NodeJS, js_test_file, None).is_ok() {
        let val: MetaCallException = metacall!("test_exception").unwrap();

        let cloned_val_1 = val.clone();
        let cloned_val_2 = val.clone();
        let cloned_val_3 = val.clone();

        drop(cloned_val_1);
        drop(cloned_val_2);
        drop(cloned_val_3);

        assert_eq!(val.message(), "hi there!");
        drop(val);

        let val: MetaCallException = metacall!("test_exception").unwrap();

        let cloned_val_1 = val.clone();
        let cloned_val_2 = val.clone();
        let cloned_val_3 = val.clone();

        drop(val);

        drop(cloned_val_1);
        drop(cloned_val_2);
        assert_eq!(cloned_val_3.message(), "hi there!");
        drop(cloned_val_3);
    }
}
