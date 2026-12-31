<div align="center">
  <a href="https://metacall.io" target="_blank"><img src="https://raw.githubusercontent.com/metacall/core/master/deploy/images/logo.png" alt="M E T A C A L L" style="max-width:100%; margin: 0 auto;" width="80" height="80">
  <p><b>M E T A C A L L</b></p></a>
  <p>A library for providing inter-language foreign function interface calls</p>
</div>

# Abstract

**[METACALL](https://github.com/metacall/core)** is a library that allows calling functions, methods or procedures between programming languages. With **[METACALL](https://github.com/metacall/core)** you can transparently execute code from / to any programming language, for example, call TypeScript code from Rust.

# Install

MetaCall is a C plugin based library. This crate wraps the C library into Rust, so in order to make it work, you should install MetaCall binaries first ([click here](https://github.com/metacall/install) for installing it on other platforms):
``` sh
curl -sL https://raw.githubusercontent.com/metacall/install/master/install.sh | sh
```

# Linking

`metacall` depends on [`metacall-sys`](https://crates.io/crates/metacall-sys) (`links = "metacall"`), which links `libmetacall` automatically using checked-in portable `core::ffi` bindings. no manual `build.rs` and no `libclang` install are required.

for custom installation layouts, set any of:

- `METACALL_INSTALL_PATH` (prefix directory searched recursively)
- `METACALL_LIB_DIR` (exact library directory)
- `METACALL_LIB_NAME` (explicit library name, e.g. `metacall` or `metacalld`; defaults to matching Cargo's profile)
- `METACALL_INCLUDE_DIR` (exact include root containing `metacall/*.h`, only needed with `--features metacall-sys/bindgen`)

enable `metacall-sys`'s optional `bindgen` feature if you build against custom or patched `<metacall/*.h>` headers (`libclang` required). by default, `metacall-sys` compiles checked-in bindings to avoid requiring `libclang` on user machines, while CI validates `--all-features` against the C headers, unit tests check `metacall_value_id` discriminants against `libmetacall` at runtime, and `MetaCall::init` checks `metacall_version_hex()` against `MIN_CORE_VERSION` (`0.9.0`).

when linking against a non-standard directory (`METACALL_LIB_DIR` or `METACALL_INSTALL_PATH` outside the system linker search path), set `LD_LIBRARY_PATH` (Linux), `DYLD_LIBRARY_PATH` (macOS), or `PATH` (Windows) before running binaries or `cargo test`.

direct `metacall-sys` dependents also receive `DEP_METACALL_{LIB_DIR,RUNTIME_DIR,LIB_NAME}` (and `DEP_METACALL_{INCLUDE_DIR,INCLUDE_DIRS}` with `bindgen`) in their build scripts.

# Example

`sum.ts`
``` javascript
export function sum(a: number, b: number): number {
	return a + b;
}
```

`main.rs`
``` rust
use metacall::{metacall, Error, MetaCall, Tag};

fn main() -> Result<(), Error> {
    let mc = MetaCall::init()?;

    mc.load(Tag::TypeScript).file("sum.ts")?;

    // explicit runtime call with zero-alloc tuple args
    let sum: f64 = mc.call("sum", (1.0, 2.0))?;
    assert_eq!(sum, 3.0);

    // or ambient variadic macro
    let same = metacall!("sum", 1.0, 2.0 => f64)?;
    assert_eq!(same, 3.0);

    Ok(())
}
```
