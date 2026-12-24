use metacall::{
    initialize, is_initialized,
    load::{self, Handle, Tag},
    metacall_handle, MetaCallError,
};

#[test]
fn handles() {
    let _d = initialize().unwrap();

    assert!(is_initialized());

    const SCRIPT1: &str = "function greet() { return 1 } \nmodule.exports = { greet }";
    const SCRIPT2: &str = "function greet() { return 2 } \nmodule.exports = { greet }";

    // An empty handle is dropped without clearing anything
    drop(Handle::new());

    let mut handle1 = Handle::new();
    let mut handle2 = Handle::new();

    let result1 = load::from_memory(Tag::NodeJS, SCRIPT1, Some(&mut handle1));
    let result2 = load::from_memory(Tag::NodeJS, SCRIPT2, Some(&mut handle2));

    assert!(result1.is_ok());
    assert!(result2.is_ok());

    // Load first handle
    if result1.is_ok() {
        let out: f64 = metacall_handle!(&handle1, "greet").unwrap();
        assert_eq!(out, 1.0, "Testing greet 1");

        assert!(handle1.has_function("greet").unwrap());
        assert!(!handle1.has_function("yeet").unwrap());
    }

    // Load second handle
    if result2.is_ok() {
        let out: f64 = metacall_handle!(&handle2, "greet").unwrap();
        assert_eq!(out, 2.0, "Testing greet 2");
    }

    // Now, testing loading again into an existing handle number 2
    // This should make the handle have greet (2) and yeet functions together
    const SCRIPT3: &str = "function yeet() { return 3 } \nmodule.exports = { yeet }";

    let result3 = load::from_memory(Tag::NodeJS, SCRIPT3, Some(&mut handle2));

    assert!(result3.is_ok());

    if result3.is_ok() {
        let out: f64 = metacall_handle!(&handle2, "greet").unwrap();
        assert_eq!(out, 2.0, "Testing greet 2");

        let out: f64 = metacall_handle!(&handle2, "yeet").unwrap();

        // The function of the other handle is not found in this one
        let result: Result<f64, _> = metacall_handle!(&handle1, "yeet");
        assert!(matches!(result, Err(MetaCallError::FunctionNotFound(_))));
        assert_eq!(out, 3.0, "Testing yeet 2");

        assert!(handle2.has_function("greet").unwrap());
        assert!(handle2.has_function("yeet").unwrap());
    }
}
