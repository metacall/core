<div align="center">
  <a href="https://metacall.io" target="_blank"><img src="https://raw.githubusercontent.com/metacall/core/master/deploy/images/logo.png" alt="M E T A C A L L" style="max-width:100%; margin: 0 auto;" width="80" height="80">
  <p><b>M E T A C A L L</b></p></a>
  <p>A library for providing inter-language foreign function interface calls</p>
</div>

# Abstract

**[METACALL](https://github.com/metacall/core)** is a library that allows calling functions, methods or procedures between programming languages. With **[METACALL](https://github.com/metacall/core)** you can transparently execute code from / to any programming language, for example, call TypeScript code from Rust.

# Install

MetaCall is a C plugin based library. This crate wraps the C library into Rust, so install MetaCall binaries first ([platform installers](https://github.com/metacall/install)):
```sh
curl -sL https://raw.githubusercontent.com/metacall/install/master/install.sh | sh
```

`metacall` 0.6 requires `libmetacall` >= `0.9.22` (exports `metacall_load_from_*_ex`, `metacall_error_exception`, `metacall_template`, `metacall_loader_type`). linking against older `0.9.x` releases fails at link time.

# Linking

`metacall` depends on [`metacall-sys`](https://crates.io/crates/metacall-sys) (`links = "metacall"`), which links `libmetacall` automatically using checked-in portable `core::ffi` bindings. no manual `build.rs` and no `libclang` install are required.

for custom installation layouts, set any of:

- `METACALL_INSTALL_PATH` (prefix directory searched recursively)
- `METACALL_LIB_DIR` (exact library directory)
- `METACALL_LIB_NAME` (explicit library name, e.g. `metacall` or `metacalld`, defaults to matching Cargo's profile)
- `METACALL_INCLUDE_DIR` (exact include root containing `metacall/*.h`, only needed with `--features metacall-sys/bindgen`)

enable `metacall-sys`'s optional `bindgen` feature if you build against custom or patched `<metacall/*.h>` headers (`libclang` required). by default, `metacall-sys` compiles checked-in bindings to avoid requiring `libclang` on user machines, while CI validates `--all-features` against the C headers, unit tests check `metacall_value_id` discriminants against `libmetacall` at runtime, and `MetaCall::init` checks `metacall_version_hex()` against `MIN_CORE_VERSION`.

when linking against a non-standard directory (`METACALL_LIB_DIR` or `METACALL_INSTALL_PATH` outside the system linker search path), set `LD_LIBRARY_PATH` (Linux), `DYLD_LIBRARY_PATH` (macOS), or `PATH` (Windows) before running binaries or `cargo test`.

direct `metacall-sys` dependents also receive `DEP_METACALL_{LIB_DIR,RUNTIME_DIR,LIB_NAME}` (and `DEP_METACALL_{INCLUDE_DIR,INCLUDE_DIRS}` with `bindgen`) in their build scripts.

# Quick Start

`sum.ts`
```typescript
export function sum(a: number, b: number): number {
	return a + b;
}
```

`main.rs`
```rust
use metacall::{metacall, Error, MetaCall, Tag};

fn main() -> Result<(), Error> {
    let mc = MetaCall::init()?;

    mc.load(Tag::TypeScript).file("sum.ts")?;

    // explicit runtime call with zero-alloc tuple args
    let sum: f64 = mc.call("sum", (1.0, 2.0))?;
    assert_eq!(sum, 3.0);

    // variadic macro (ambient or explicit `in mc` / `in handle` / `in obj`)
    let same = metacall!("sum", 1.0, 2.0 => f64)?;
    let explicit = metacall!(in mc, "sum", 1.0, 2.0 => f64)?;
    assert_eq!(sum, same);
    assert_eq!(sum, explicit);

    // register a Rust closure callable from foreign languages
    mc.register("mul", |a: i64, b: i64| a * b)?;

    // deterministic teardown that checks for lingering handles or values
    mc.try_destroy().map_err(|(_, err)| err)?;
    Ok(())
}
```

# Core Patterns

## Scoped Handles

use `.scoped()` to keep loaded modules isolated from the global scope, `.into(&mut handle)` or `handle.load(...)` to append, `dest.populate(&src)` to merge exports, and `handle.clear()` for explicit unloading:

```rust
let mut h = mc
    .load(Tag::NodeJS)
    .scoped()
    .memory("module.exports = { ping: () => 'pong' };")?;
let reply: String = h.call("ping", ())?;
h.clear().map_err(|(_, err)| err)?;
```

## Dynamic Values

`call_raw` returns an owned `Value`. borrow it cheaply with `as_ref()` / `view()` (`ValueView`), or use direct accessors (`as_str()`, `as_bytes()`, `as_array()`, `as_map()`, `get("key")`, `at(0)`). `Function`, `Class`, `Object`, `Exception`, `Throwable`, `Future`, `Type`, and `Template` all convert into `Value` via `From` / `into_value()`.

## Async and Futures

- `mc.call_async::<T>(name, args)?` returns a `Send + Unpin` `MetaCallFuture<T>` for multi-threaded executors (`tokio`, `async-std`, `smol`). `T` must be `for<'a> FromValue<'a> + Send + 'static`.
- `mc.call_async_local::<R>(name, args)?` returns a `!Send` `LocalFuture<R>` for MetaCall handle return types (`Value`, `Object`, `Function`).
- `fut.block_on::<R>()` and `fut.block_on_timeout::<R>(dur)` block the current thread without an async runtime.
- `fut.then(...)`, `fut.catch(...)`, and `fut.await_with(...)` chain callbacks directly on C promises.

## Callbacks and Closures

- `mc.register("name", |a: i64, b: i64| a + b)?` registers a `Send + Sync + 'static` typed closure (`0..=16` args, infallible `-> R` or fallible `-> Result<R, E>`).
- `mc.register_raw("name", |args: &[ValueRef<'_>]| ...)?` accepts arbitrary arity and zero-copy borrowed arguments.
- `mc.closure(...)` / `mc.closure_raw(...)` wrap a closure as an anonymous first-class `Function` that can be passed into JS/Python/etc.
- `handle.register(tag, name, f)` registers into a scoped handle matching `tag`.

## Classes, Objects, and Templates

- `mc.class("Foo")?.new_object("", args)` instantiates a foreign class into an `Object`, with `.get` / `.set` / `.call` / `.call_typed` (and `.static_get` / `.static_set` / `.call_static` / `.call_static_typed` on `Class`).
- `mc.template("Vec")?.instantiate((ty,))` instantiates generic templates, and `mc.loader_types(tag)` / `mc.loader_type(tag, name)` query language-registered types.

## Inline Macros

`metacall::inline::{py, try_py, node, try_node, ts, try_ts, ...}` load inline buffers into the active runtime. pass a raw string literal (`try_py!(r#"..."#)?`) to preserve indentation, `#` comments, single quotes, JS template literals, and `===`. passing raw tokens falls back to `TokenStream::to_string()`, which flattens whitespace and follows Rust lexer rules.

## Optional `serde` Feature

enable `metacall = { version = "0.6", features = ["serde"] }` for direct `serde::Serialize` / `serde::Deserialize` conversion over MetaCall values without a JSON round-trip:

- `Serde<T>` (`Deref<Target = T>`) works in calls, returns, async futures, and registered closures.
- `metacall::serde::to_value(&x)` and `metacall::serde::from_value(&val)` (or `from_value(val_ref)`) convert directly, with zero-copy `&'de str` and `&'de [u8]` borrowing from MetaCall payloads.

# Caveats and Boundaries

- thread affinity: `MetaCall`, `Handle`, `Value`, and all handle wrappers are `!Send + !Sync` because `metacall_initialize` and `metacall_destroy` must run on the same thread. `Error` and `ThrownError` are `Send + Sync + 'static` (`?` composes with `anyhow`).
- shutdown with `Send` futures: `mc.try_destroy()` refuses shutdown while any `MetaCallFuture` is live. plain `drop(mc)` proceeds with `metacall_destroy()` immediately, so join or cancel spawned tasks before dropping `MetaCall`.
- closure lifetime: MetaCall C does not expose a per-closure destructor, so `register` / `closure` keep closure allocations alive until `metacall_destroy()`. do not create closures in unbounded loops.
- typed closure parameters: `RegisterFn` requires `'static` parameter types (`String`, `Value`, `Vec<T>`, `Serde<T>`), not `&str` or `ValueRef<'_>` (use `register_raw` for borrowed args). concrete `MetaCallType` params run C's `value_type_cast` before Rust's `FromValue` check (so `3.7` casts to `3` for `i32`).
- tuple args: single-argument tuple calls need a trailing comma `(x,)` (or use `metacall!(in mc, "f", x => R)`).
- strict `()`: `call::<()>` and `call_async::<()>` require `METACALL_NULL` (`undefined` / `None` / `null`). use `call_raw` or `Value` to ignore a non-null return.
- buffers vs arrays: `Vec<u8>` and `&[u8]` map to `METACALL_ARRAY` of integers. use `Bytes` / `BytesRef` for `METACALL_BUFFER`.
- `char` and integers: `IntoValue`/`FromValue` for `char` is 7-bit ASCII `METACALL_CHAR`, while `serde` encodes `char` as a 1-char UTF-8 `METACALL_STRING`. `METACALL_LONG` is C `long` (64-bit on Unix LP64, 32-bit on Windows LLP64), so out-of-range integers fail with `ConversionError::IntOverflow`.
- `loader_types` on Windows: `metacall_loader_types` allocates with `libmetacall`'s `malloc` and Rust frees with its CRT `free`, which requires matching CRT heaps on Windows (release UCRT, avoid mixing debug `metacalld.dll` or `+crt-static`).
