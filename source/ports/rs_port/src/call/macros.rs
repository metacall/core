//! variadic ambient `metacall!` macro.

/// builds an internal heterogeneous list from comma-separated expressions.
#[doc(hidden)]
#[macro_export]
macro_rules! __metacall_hlist {
    () => {
        $crate::__private::HNil
    };
    ($head:expr $(, $tail:expr)* $(,)?) => {
        $crate::__private::HCons($head, $crate::__metacall_hlist!($($tail),*))
    };
}

/// calls a MetaCall function with variadic heterogeneous arguments.
///
/// supports both the ambient active runtime (`metacall!("add", 20, 22 => i64)`) and an explicit
/// target (`metacall!(in mc, "add", 20, 22 => i64)` for [`MetaCall`](crate::MetaCall),
/// [`Handle`](crate::Handle), or [`Object`](crate::Object)). unlike tuple [`IntoArgs`](crate::IntoArgs)
/// (up to 16 elements), `metacall!` buffers arguments in an internal stack-first `ArgBuf` and
/// handles arbitrary arity.
///
/// # Examples
///
/// ```no_run
/// use metacall::{metacall, MetaCall, Tag};
///
/// let mc = MetaCall::init()?;
/// mc.load(Tag::NodeJS).memory("module.exports = { add: (a, b) => a + b };")?;
///
/// let sum: i64 = metacall!("add", 20, 22)?;
/// let typed = metacall!("add", 20, 22 => i64)?;
/// let explicit = metacall!(in mc, "add", 20, 22 => i64)?;
/// assert_eq!(sum, typed);
/// assert_eq!(sum, explicit);
/// # Ok::<(), metacall::Error>(())
/// ```
#[macro_export]
macro_rules! metacall {
    (in $target:expr, $name:expr => $ret:ty $(,)?) => {
        ($target).call::<$ret>($name, ())
    };
    (in $target:expr, $name:expr, $($arg:expr),+ $(,)? => $ret:ty $(,)?) => {
        ($target).call::<$ret>($name, $crate::__metacall_hlist!($($arg),+))
    };
    (in $target:expr, $name:expr $(,)?) => {
        ($target).call($name, ())
    };
    (in $target:expr, $name:expr, $($arg:expr),+ $(,)?) => {
        ($target).call($name, $crate::__metacall_hlist!($($arg),+))
    };
    ($name:expr => $ret:ty $(,)?) => {
        $crate::call::<$ret>($name, ())
    };
    ($name:expr, $($arg:expr),+ $(,)? => $ret:ty $(,)?) => {
        $crate::call::<$ret>($name, $crate::__metacall_hlist!($($arg),+))
    };
    ($name:expr $(,)?) => {
        $crate::call($name, ())
    };
    ($name:expr, $($arg:expr),+ $(,)?) => {
        $crate::call($name, $crate::__metacall_hlist!($($arg),+))
    };
}
