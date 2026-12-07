use metacall::{
    initialize,
    inline::{node, py, ts},
    is_initialized,
    load::{self, Tag},
};

#[test]
fn inlines() {
    let _d = initialize().unwrap();

    assert!(is_initialized());

    // Load each inline script only once per language. Identical contents are
    // not guaranteed to load twice: `metacall_load_from_memory` derives the
    // handle name from the buffer address, so a second load can fail when the
    // allocator reuses that address (observed on macOS).
    if load::from_memory(Tag::Python, "", None).is_ok() {
        py! {
            print("hello world")
        }
        py! {print("hello world again")}
    }

    if load::from_memory(Tag::NodeJS, "", None).is_ok() {
        node! {
            console.log("hello world");
        }
        node! {console.log("hello world again");}
    }

    if load::from_memory(Tag::TypeScript, "", None).is_ok() {
        ts! {
            console.log("hello world");
        }
        ts! {console.log("hello world again");}
    }
}
