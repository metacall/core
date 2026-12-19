#![warn(clippy::all)]
#![allow(clippy::tabs_in_doc_comments, clippy::needless_doctest_main)]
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

//! [METACALL](https://github.com/metacall/core) is a library that allows calling functions,
//! methods or procedures between programming languages. With METACALL you can transparently
//! execute code from / to any programming language, for example, call TypeScript code from Rust.
//! Click [here](https://github.com/metacall/install) for installation guide.
//!
//! General usage example:
//! Let's consider we have the following Typescript code:
//! `sum.ts`
//! ``` javascript
//! export function sum(a: number, b: number): number {
//!	    return a + b;
//! }
//! ```
//! Now let's jump into Rust:
//!
//! ```
//! use metacall::{initialize, metacall, load};
//!
//! fn main() {
//!     // Initialize MetaCall at the top
//!     let _metacall = initialize().unwrap();
//!
//!     // Load the file (Checkout the loaders module for loading multiple files
//!     // or loading from string)
//!     load::from_single_file(load::Tag::TypeScript, "sum.ts", None).unwrap();
//!
//!     // Call the sum function, the arguments can have different types
//!     let sum: f64 = metacall!("sum", 1.0, 2).unwrap();
//!
//!     assert_eq!(sum, 3.0);
//! }
//! ```
//!
//! # Values and ownership
//!
//! The ownership of the values follows the C++ port (`metacall::value_base`):
//! - [Value] owns a MetaCall value and destroys it when dropped, cloning it copies the value.
//! - [ValueRef] borrows a value from its owner (a [Value], an array or map, a throwable or a
//!   callback argument), it never destroys it and it cannot outlive its owner.
//! - [IntoValue] and [FromValue] convert between Rust and MetaCall values, and the handles
//!   ([MetaCallFunction], [MetaCallClass], [MetaCallObject], [MetaCallFuture],
//!   [MetaCallException], [MetaCallThrowable]) own their value.
//!
//! The arguments of a call are converted into values owned by the call and destroyed after it.
//! A function that throws returns [MetaCallError::Thrown] unless the result requested is a
//! [MetaCallThrowable] or a [Value].
//!
//! Values are neither `Send` nor `Sync`: a value must be used in the thread that created it.

/// Implements the conversions of a handle, a type that owns a value of a single type.
macro_rules! handle_impl {
    ($name:ident, $ty:ident) => {
        handle_impl!($name, $ty, false);
    };
    ($name:ident, $ty:ident, accepts_throwable) => {
        handle_impl!($name, $ty, true);
    };
    ($name:ident, $ty:ident, $accepts_throwable:expr) => {
        impl $crate::convert::FromValue for $name {
            fn from_value(value: $crate::value::ValueRef<'_>) -> $crate::error::Result<Self> {
                match value.ty() {
                    // Copying a handle shares it (reference counting)
                    $crate::value::ValueType::$ty => Ok(Self {
                        value: value.to_value(),
                    }),
                    _ => Err($crate::error::MetaCallError::type_mismatch(
                        stringify!($name),
                        value,
                    )),
                }
            }

            fn from_owned(value: $crate::value::Value) -> $crate::error::Result<Self> {
                match value.ty() {
                    $crate::value::ValueType::$ty => Ok(Self { value }),
                    _ => Err($crate::error::MetaCallError::type_mismatch(
                        stringify!($name),
                        value.view(),
                    )),
                }
            }

            const ACCEPTS_THROWABLE: bool = $accepts_throwable;
        }

        impl $crate::convert::IntoValue for $name {
            fn into_value(self) -> $crate::error::Result<$crate::value::Value> {
                Ok(self.value)
            }
        }

        impl $crate::convert::IntoValue for &$name {
            fn into_value(self) -> $crate::error::Result<$crate::value::Value> {
                Ok(self.value.clone())
            }
        }

        impl From<$name> for $crate::value::Value {
            fn from(handle: $name) -> Self {
                handle.value
            }
        }

        impl $name {
            /// Borrows the value of the handle.
            pub fn as_value(&self) -> &$crate::value::Value {
                &self.value
            }
        }

        impl std::fmt::Debug for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                write!(f, "{}({:?})", stringify!($name), self.value.as_raw())
            }
        }
    };
}

mod allocator;
mod call;
mod class;
mod convert;
mod error;
mod exception;
mod function;
mod future;
mod init;
mod serial;
mod value;

/// Contains MetaCall loaders from file and memory. Usage example: ...
/// ```
/// // Loading a single file with Nodejs.
/// metacall::load::from_single_file(metacall::load::Tag::NodeJS, "index.js", None).unwrap();
///
/// // Loading multiple files with Nodejs.
/// metacall::load::from_file(metacall::load::Tag::NodeJS, ["index.js", "main.js"], None).unwrap();
///
/// // Loading a string with Nodejs.
/// let script = "function greet() { return 'hi there!' }; module.exports = { greet };";
/// metacall::load::from_memory(metacall::load::Tag::NodeJS, script, None).unwrap();
/// ```
pub mod load;

pub use allocator::{MetaCallAllocator, MetaCallAllocatorError};
pub use call::{metacall, metacall_handle, Args, HCons, HNil};
pub use class::{MetaCallClass, MetaCallObject};
pub use convert::{Buffer, FromValue, IntoValue, MetaCallPointer};
pub use error::{MetaCallError, MetaCallInitError, MetaCallLoaderError, Result};
pub use exception::{MetaCallException, MetaCallThrowable};
pub use function::MetaCallFunction;
pub use future::{MetaCallAwait, MetaCallFuture};
pub use init::{initialize, is_initialized, MetaCallDestroy};
pub use serial::{deserialize, serialize, serialize_ref};
pub use value::{ArrayRef, MapRef, Value, ValueRef, ValueType};

/// Contains MetaCall language inliners. Usage example: ...
/// ```
/// // Python
/// py! {
///     print("hello world")
/// }
///
/// // Nodejs
/// node! {
///     console.log("hello world");
/// }
///
/// // Typescript
/// ts! {
///     console.log("hello world");
/// }
/// ```
pub mod inline {
    pub use metacall_inline::*;
}

#[allow(warnings)]
#[doc(hidden)]
pub mod bindings {
    include!(concat!(env!("OUT_DIR"), "/bindings.rs"));
}

pub use bindings::{
    metacall_class_t, metacall_exception_t, metacall_function_t, metacall_future_t,
    metacall_handle_t, metacall_object_t, metacall_throwable_t, metacall_value_t,
};
