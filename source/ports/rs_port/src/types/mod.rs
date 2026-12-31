//! first-class MetaCall reflection wrappers (`Function`, `Class`, `Object`, `Exception`,
//! `Throwable`, `Pointer`, `Future`, `Type`, `LoaderType`, and `Template`).

mod class;
mod exception;
mod function;
pub(crate) mod future;
mod pointer;
pub(crate) mod template;

pub use class::{Class, ClassRef, Object, ObjectRef};
pub use exception::{Exception, ExceptionRef, Throwable, ThrowableRef};
pub use function::{Function, FunctionRef, Signature, TypedFunction};
pub use future::{Future, FutureRef, IntoCallbackReturn, LocalFuture, MetaCallFuture};
pub use pointer::Pointer;
pub use template::{LoaderType, Template, TemplateRef, Type, TypeRef};
