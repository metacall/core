mod common;

use metacall::{
    inline::{node, py, try_node, try_py, ts},
    MetaCall, Tag,
};

#[test]
fn inlines() {
    let mc = MetaCall::builder().log_null().init().unwrap();

    if common::ensure_loader(&mc, Tag::Python, |mc| mc.load(Tag::Python).memory("")) {
        py! {
            print("hello world 1")
        }
        py! {print("hello world 2")}
        try_py!(
            r#"
def py_inline_add(a, b):
    return a + b
"#
        )
        .unwrap();
        assert_eq!(mc.call::<i64>("py_inline_add", (19, 23)).unwrap(), 42);
    }

    if common::ensure_loader(&mc, Tag::NodeJS, |mc| mc.load(Tag::NodeJS).memory("")) {
        node! {
            function inline_add(a, b) { return a + b; }
            module.exports = { inline_add };
        }
        assert_eq!(mc.call::<i64>("inline_add", (20, 22)).unwrap(), 42);

        // raw string literal preserves JS strict equality, template literals, and single quotes.
        try_node!(
            r#"
module.exports = {
    strict_eq: (a, b) => a === b,
    greet_tpl: (who) => `hi '${who}'`,
};
"#
        )
        .unwrap();
        assert!(mc.call::<bool>("strict_eq", (5, 5)).unwrap());
        assert_eq!(
            mc.call::<String>("greet_tpl", ("rust",)).unwrap(),
            "hi 'rust'"
        );
    }

    if common::ensure_loader(&mc, Tag::TypeScript, |mc| {
        mc.load(Tag::TypeScript).memory("")
    }) {
        ts! {
            console.log("hello world 1");
        }
        ts! {console.log("hello world 2")}
    }

    mc.try_destroy().unwrap();
}
