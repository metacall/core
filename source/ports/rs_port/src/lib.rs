#![warn(clippy::all)]
/*
 *	MetaCall Library by Parra Studios
 *	A library for providing a foreign function interface calls.
 *
 *	Copyright (C) 2016 - 2026 Vicente Eduardo Ferrer Garcia <vic798@gmail.com>
 *
 *	Licensed under the Apache License, Version 2.0 (the "License");
 *	you may not use this file except in compliance with the License.
 *	You may obtain a copy of the License at
 *
 *		http://www.apache.org/licenses/LICENSE-2.0
 *
 *	Unless required by applicable law or agreed to in writing, software
 *	distributed under the License is distributed on an "AS IS" BASIS,
 *	WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
 *	See the License for the specific language governing permissions and
 *	limitations under the License.
 *
 */

//! idiomatic Rust bindings for [MetaCall](https://github.com/metacall/core), a polyglot runtime
//! for calling functions, classes, and objects across Python, NodeJS, TypeScript, C, C#, Ruby,
//! Rust, WebAssembly, and more.
//!
//! # Quick Start
//!
//! ```no_run
//! use metacall::{metacall, MetaCall, Tag};
//!
//! let mc = MetaCall::init()?;
//! mc.load(Tag::NodeJS)
//!     .memory("module.exports = { add: (a, b) => a + b };")?;
//!
//! // explicit runtime call
//! let sum: i64 = mc.call("add", (20, 22))?;
//! assert_eq!(sum, 42);
//!
//! // ambient variadic macro
//! let same = metacall!("add", 20, 22 => i64)?;
//! assert_eq!(same, 42);
//! # Ok::<(), metacall::Error>(())
//! ```

mod call;
mod error;
mod ffi;
mod handle;
mod runtime;
mod serial;
mod types;
mod value;

pub use call::{Args, IntoArgs};
pub use error::{
    CallError, ConversionError, DestroyError, Error, InitError, LoadError, SerialError, ThrownError,
};
pub use handle::{GlobalScope, Handle, IntoHandleScope, LoadBuilder, ScopedScope, Tag};
pub use runtime::{MetaCall, MetaCallBuilder, Version, MIN_CORE_VERSION};
pub use serial::{deserialize, deserialize_with, serialize, serialize_with};
pub use types::{
    Class, ClassRef, Exception, ExceptionRef, Function, FunctionRef, Future, FutureRef, Object,
    ObjectRef, Pointer, Signature, Template, TemplateRef, Throwable, ThrowableRef, Type, TypeRef,
    TypedFunction,
};
pub use value::{
    ArrayIter, ArrayRef, Bytes, BytesRef, FromValue, FromValueOwned, IntoValue, MapIter, MapRef,
    MapTryIter, StrRef, Value, ValueRef, ValueType, ValueView,
};

/// inline language loader macros (`py!`, `node!`, `ts!`, ...).
pub mod inline {
    pub use metacall_inline::*;
}

/// internal support types expanded by [`metacall!`]. not part of the public API.
#[doc(hidden)]
pub mod __private {
    pub use crate::call::hlist::{HCons, HNil};
}

use std::path::Path;

// ---------------------------------------------------------------------------
// Ambient runtime helpers (zero-overhead duality with explicit `MetaCall`)
// ---------------------------------------------------------------------------

/// starts loading scripts, buffers, or packages against the active runtime.
pub fn load(tag: Tag) -> LoadBuilder<'static, GlobalScope> {
    handle::ambient_load(tag)
}

/// sets the execution search path for loader `tag` on the active runtime.
pub fn execution_path(tag: Tag, path: impl AsRef<Path>) -> Result<(), LoadError> {
    runtime::require_initialized_runtime().map_err(|()| LoadError::NotInitialized)?;
    handle::set_execution_path(tag, path.as_ref())
}

/// loads a MetaCall configuration file into the global scope of the active runtime.
pub fn load_configuration(path: impl AsRef<Path>) -> Result<(), LoadError> {
    runtime::require_initialized_runtime().map_err(|()| LoadError::NotInitialized)?;
    handle::load_configuration_global(path.as_ref())
}

/// loads a MetaCall configuration file into a private [`Handle`] on the active runtime.
pub fn load_configuration_scoped(path: impl AsRef<Path>) -> Result<Handle, LoadError> {
    let rt = runtime::require_initialized_runtime().map_err(|()| LoadError::NotInitialized)?;
    handle::load_configuration_scoped_opt(path.as_ref(), rt)
}

/// looks up a global function on the active runtime.
pub fn function(name: &str) -> Result<Function, Error> {
    let rt = runtime::require_initialized_runtime().map_err(|()| CallError::NotInitialized)?;
    runtime::lookup_global_function(name, rt)
}

/// returns `true` if a global function named `name` exists on the active runtime.
pub fn has_function(name: &str) -> bool {
    runtime::require_initialized_runtime().is_ok() && runtime::has_global_function(name)
}

/// looks up a global class on the active runtime.
pub fn class(name: &str) -> Result<Class, Error> {
    let rt = runtime::require_initialized_runtime().map_err(|()| CallError::NotInitialized)?;
    runtime::lookup_global_class(name, rt)
}

/// calls a global function on the active runtime and converts the return value to `R`.
pub fn call<R: FromValueOwned>(name: &str, args: impl IntoArgs) -> Result<R, Error> {
    let rt = runtime::require_initialized_runtime().map_err(|()| CallError::NotInitialized)?;
    call::call_global_typed(name, args, rt)
}

/// calls a global function on the active runtime and returns the raw MetaCall [`Value`].
pub fn call_raw(name: &str, args: impl IntoArgs) -> Result<Value, Error> {
    let rt = runtime::require_initialized_runtime().map_err(|()| CallError::NotInitialized)?;
    call::call_global_raw(name, args, rt)
}

/// returns JSON introspection metadata for all loaded modules on the active runtime.
pub fn inspect() -> Result<String, SerialError> {
    runtime::inspect_json()
}

/// returns introspection metadata as a MetaCall [`Value`] on the active runtime.
pub fn inspect_value() -> Result<Value, Error> {
    let rt = runtime::require_initialized_runtime().map_err(|()| CallError::NotInitialized)?;
    runtime::inspect_as_value(rt)
}

/// returns `true` when MetaCall core (`tag == None`) or a specific loader is initialized.
pub fn is_initialized(tag: Option<&Tag>) -> bool {
    MetaCall::is_initialized(tag)
}

/// returns version information for the linked `libmetacall`.
pub fn version() -> Version {
    MetaCall::version()
}

#[cfg(test)]
mod tests;
