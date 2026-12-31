use metacall::{
    deserialize, initialize, is_initialized, serialize, serialize_ref, Value, ValueRef,
};

const TEMPLATES: &str = r#"{ "templates": [ { "identity": [ "i64" ] }, { "identity": [ "i32" ] }, { "pair": [ "i32", "i64" ] }, { "Recursive": [ "i32", { "Inner": [ "i64", "i64" ] } ] } ] }"#;

/// Borrows the element `index` of the array in the entry `key` of a map.
fn entry<'a>(value: ValueRef<'a>, key: &str, index: usize) -> ValueRef<'a> {
    value
        .as_map()
        .unwrap()
        .get(key)
        .unwrap()
        .as_array()
        .unwrap()
        .get(index)
        .unwrap()
}

#[test]
fn metacall_serial() {
    let _d = initialize().unwrap();

    assert!(is_initialized());

    let value = deserialize::<Value>(TEMPLATES).unwrap();
    let json = serialize_ref(value.view()).unwrap();
    let round_trip = deserialize::<Value>(&json).unwrap();

    for value in [&value, &round_trip] {
        let templates = value.view().as_map().unwrap().get("templates").unwrap();
        let templates = templates.as_array().unwrap();

        assert_eq!(templates.len(), 4);

        let template = |index: usize| templates.get(index).unwrap();
        let string = |value: ValueRef<'_>| value.as_str().unwrap().to_owned();

        assert_eq!(string(entry(template(0), "identity", 0)), "i64");
        assert_eq!(string(entry(template(1), "identity", 0)), "i32");
        assert_eq!(string(entry(template(2), "pair", 0)), "i32");
        assert_eq!(string(entry(template(2), "pair", 1)), "i64");
        assert_eq!(string(entry(template(3), "Recursive", 0)), "i32");

        let inner = entry(template(3), "Recursive", 1);

        assert_eq!(string(entry(inner, "Inner", 0)), "i64");
        assert_eq!(string(entry(inner, "Inner", 1)), "i64");
    }

    // Null values nested in arrays and maps must not be destroyed before their parent
    let nulls = deserialize::<Value>(r#"{ "a": [null, "x"], "b": null }"#).unwrap();
    let map = nulls.view().as_map().unwrap();
    let a = map.get("a").unwrap().get::<Vec<Option<String>>>().unwrap();

    assert_eq!(a, vec![None, Some(String::from("x"))]);
    assert_eq!(map.get("b").unwrap().get::<Option<i32>>().unwrap(), None);

    // Values that are not handles can be serialized directly
    assert_eq!(serialize(vec![1, 2, 3]).unwrap(), "[1,2,3]");
}
