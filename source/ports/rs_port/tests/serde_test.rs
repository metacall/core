#![cfg(feature = "serde")]

mod common;

use metacall::{MetaCall, Serde, Tag};
use serde::{Deserialize, Serialize};

#[test]
fn serde_nodejs_struct_round_trip() {
    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    struct Request {
        name: String,
        scores: Vec<u32>,
        active: bool,
        tag: Option<String>,
    }

    #[derive(Debug, PartialEq, Deserialize)]
    struct Response {
        greeting: String,
        total: u32,
        count: usize,
        active: bool,
        tag: Option<String>,
    }

    let mc = MetaCall::builder().log_null().init().unwrap();
    let script = r#"
        function process(req) {
            const total = req.scores.reduce((a, b) => a + b, 0);
            return {
                greeting: `hi ${req.name}`,
                total,
                count: req.scores.length,
                active: req.active,
                tag: req.tag,
                extra_ignored_fn: () => 123,
            };
        }
        module.exports = { process };
    "#;

    if !common::ensure_loader(&mc, Tag::NodeJS, |mc| mc.load(Tag::NodeJS).memory(script)) {
        mc.try_destroy().unwrap();
        return;
    }

    let req = Request {
        name: "metacall".to_owned(),
        scores: vec![10, 20, 12],
        active: true,
        tag: Some("v0.6".to_owned()),
    };

    let resp: Serde<Response> = mc.call("process", (Serde(&req),)).unwrap();
    assert_eq!(resp.greeting, "hi metacall");
    assert_eq!(resp.total, 42);
    assert_eq!(
        resp.into_inner(),
        Response {
            greeting: "hi metacall".to_owned(),
            total: 42,
            count: 3,
            active: true,
            tag: Some("v0.6".to_owned()),
        }
    );

    // direct `serde::to_value` + `serde::from_value(&val)` (zero-copy via `From<&Value> for ValueRef`).
    let val = metacall::serde::to_value(&req).unwrap();
    let decoded: Request = metacall::serde::from_value(&val).unwrap();
    assert_eq!(decoded, req);
    drop(val);

    mc.try_destroy().unwrap();
}
