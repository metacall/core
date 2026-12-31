#![allow(dead_code)]

use metacall::{MetaCall, Tag};
use std::env;

/// checks whether `tag` is required by `METACALL_REQUIRE_LOADERS` (comma-separated tags or `all`).
pub fn is_loader_required(tag: &Tag) -> bool {
    let Ok(val) = env::var("METACALL_REQUIRE_LOADERS") else {
        return false;
    };
    val.split(',')
        .map(str::trim)
        .any(|item| item.eq_ignore_ascii_case("all") || item.eq_ignore_ascii_case(tag.as_str()))
}

/// tries to run a load probe for `tag`.
///
/// returns `true` if the loader is available, `false` if unavailable and not required, and panics
/// loudly when `METACALL_REQUIRE_LOADERS` requires `tag` so CI never passes with skipped tests.
pub fn ensure_loader(
    mc: &MetaCall,
    tag: Tag,
    probe: impl FnOnce(&MetaCall) -> Result<(), metacall::LoadError>,
) -> bool {
    match probe(mc) {
        Ok(()) => true,
        Err(err) => {
            if is_loader_required(&tag) {
                panic!("required loader '{tag}' failed to load: {err}");
            }
            eprintln!("[skip] loader '{tag}' unavailable in this environment: {err}");
            false
        }
    }
}
