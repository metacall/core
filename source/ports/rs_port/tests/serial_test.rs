use metacall::{deserialize, serialize, MetaCall, SerialError, Value, ValueType, ValueView};

const TEMPLATES: &str = r#"{ "templates": [ { "identity": [ "i64" ] }, { "identity": [ "i32" ] }, { "pair": [ "i32", "i64" ] }, { "Recursive": [ "i32", { "Inner": [ "i64", "i64" ] } ] } ] }"#;

#[test]
fn serialize_and_deserialize_round_trip() {
    let mc = MetaCall::builder().log_null().init().unwrap();

    let value: Value = deserialize(TEMPLATES).unwrap();
    let json = value.serialize().unwrap();
    let round_trip: Value = deserialize(&json).unwrap();

    for v in [&value, &round_trip] {
        let templates = v.get("templates").unwrap().as_array().unwrap();
        assert_eq!(templates.len(), 4);
        assert_eq!(
            templates
                .get(0)
                .unwrap()
                .get("identity")
                .unwrap()
                .at(0)
                .unwrap()
                .as_str(),
            Some("i64")
        );
        assert_eq!(
            templates
                .get(1)
                .unwrap()
                .get("identity")
                .unwrap()
                .at(0)
                .unwrap()
                .as_str(),
            Some("i32")
        );
        assert_eq!(
            templates
                .get(2)
                .unwrap()
                .get("pair")
                .unwrap()
                .at(1)
                .unwrap()
                .as_str(),
            Some("i64")
        );
        let inner = templates
            .get(3)
            .unwrap()
            .get("Recursive")
            .unwrap()
            .at(1)
            .unwrap()
            .get("Inner")
            .unwrap();
        assert_eq!(inner.at(0).unwrap().as_str(), Some("i64"));
        assert_eq!(inner.at(1).unwrap().as_str(), Some("i64"));
    }

    // nested nulls inside arrays and maps stay intact and do not double-free.
    let nulls: Value = deserialize(r#"{ "a": [null, "x"], "b": null }"#).unwrap();
    assert!(matches!(
        nulls.get("a").unwrap().at(0).unwrap().view(),
        ValueView::Null
    ));
    assert_eq!(nulls.get("a").unwrap().at(1).unwrap().as_str(), Some("x"));
    assert_eq!(nulls.get("b").unwrap().kind(), Some(ValueType::Null));

    // direct Rust -> JSON -> Rust round trip.
    let vec_json = serialize(vec![1_i32, 2, 3]).unwrap();
    assert_eq!(vec_json, "[1,2,3]");
    let parsed: Vec<i32> = deserialize(&vec_json).unwrap();
    assert_eq!(parsed, vec![1, 2, 3]);

    // NUL byte rejected.
    assert!(matches!(
        deserialize::<Value>("{\"a\":\0}"),
        Err(SerialError::NulByte)
    ));

    drop(value);
    drop(round_trip);
    drop(nulls);
    mc.try_destroy().unwrap();
}
