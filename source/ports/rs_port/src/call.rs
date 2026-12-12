use crate::{
    bindings::{
        metacall_function, metacall_handle_function, metacall_value_destroy, metacall_value_t,
        metacallfv_s,
    },
    convert::{FromValue, IntoValue},
    error::{MetaCallError, Result},
    load::Handle,
    value::{Value, ValueType},
};
use std::ffi::CString;

/// Empty list of arguments, see [hlist](crate::hlist).
#[derive(Debug, Clone, Copy, Default)]
pub struct HNil;

/// List of arguments with a head and the rest of the arguments, see [hlist](crate::hlist).
/// Each argument keeps its own type, so a call can have arguments of different types
/// without converting them before.
#[derive(Debug, Clone, Copy, Default)]
pub struct HCons<H, T>(pub H, pub T);

/// Arguments of a call. It is implemented for the lists built with [hlist](crate::hlist)
/// (used by [metacall!](crate::metacall!)), and for vectors and arrays of the same type.
pub trait Args {
    /// Converts each argument into a value and appends it to `values`.
    fn into_values(self, values: &mut Vec<Value>) -> Result<()>;
}

impl Args for HNil {
    fn into_values(self, _: &mut Vec<Value>) -> Result<()> {
        Ok(())
    }
}

impl<H: IntoValue, T: Args> Args for HCons<H, T> {
    fn into_values(self, values: &mut Vec<Value>) -> Result<()> {
        values.push(self.0.into_value()?);
        self.1.into_values(values)
    }
}

/// No arguments.
impl Args for () {
    fn into_values(self, _: &mut Vec<Value>) -> Result<()> {
        Ok(())
    }
}

impl<T: IntoValue> Args for Vec<T> {
    fn into_values(self, values: &mut Vec<Value>) -> Result<()> {
        for arg in self {
            values.push(arg.into_value()?);
        }

        Ok(())
    }
}

impl<T: IntoValue, const N: usize> Args for [T; N] {
    fn into_values(self, values: &mut Vec<Value>) -> Result<()> {
        Vec::from(self).into_values(values)
    }
}

/// Builds a list of arguments of different types.
/// ```
/// use metacall::{hlist, HCons, HNil};
///
/// let args: HCons<i32, HCons<&str, HNil>> = hlist![1, "a"];
/// ```
#[macro_export]
macro_rules! hlist {
    () => { $crate::HNil };
    ($head:expr $(, $tail:expr)* $(,)?) => {
        $crate::HCons($head, $crate::hlist!($($tail),*))
    };
}

/// Calls a function by its name with any number of arguments of any type. The type of the
/// result is inferred or it can be given with [metacall](fn@crate::metacall). For example:
/// ```
/// use metacall::metacall;
///
/// // Arguments of different types
/// let sum: f64 = metacall!("sum", 1, 2.5).unwrap();
/// // No arguments
/// let greeting: String = metacall!("greet").unwrap();
/// ```
#[macro_export]
macro_rules! metacall {
    ($name:expr $(, $arg:expr)* $(,)?) => {
        $crate::metacall($name, $crate::hlist!($($arg),*))
    };
}

/// Same as [metacall!](crate::metacall!) but the function is searched in a [Handle]. For example:
/// ```
/// use metacall::metacall_handle;
///
/// let sum: i64 = metacall_handle!(&handle, "sum", 1, 2).unwrap();
/// ```
#[macro_export]
macro_rules! metacall_handle {
    ($handle:expr, $name:expr $(, $arg:expr)* $(,)?) => {
        $crate::metacall_handle($handle, $name, $crate::hlist!($($arg),*))
    };
}

/// Calls a MetaCall function that receives an array of arguments. The arguments are owned by
/// Rust, but MetaCall may cast an argument into the type of its parameter: then it destroys the
/// original value and writes the cast one into the array. So the arguments are destroyed as
/// they are in the array after the call, not as they were before.
pub(crate) fn call_raw(
    args: impl Args,
    call: impl FnOnce(*mut *mut metacall_value_t, usize) -> *mut metacall_value_t,
) -> Result<Value> {
    let mut values = Vec::new();

    args.into_values(&mut values)?;

    let mut raw: Vec<*mut metacall_value_t> = values.into_iter().map(Value::into_raw).collect();
    let result = call(raw.as_mut_ptr(), raw.len());

    for arg in raw {
        unsafe { metacall_value_destroy(arg) };
    }

    // A function without return value may return null
    Ok(unsafe { Value::from_raw(result) }.unwrap_or_else(Value::null))
}

/// Converts the result of a call, a throwable is an error unless it is requested.
pub(crate) fn call_result<R: FromValue>(result: Value) -> Result<R> {
    if result.ty() == ValueType::Throwable && !R::ACCEPTS_THROWABLE {
        return Err(MetaCallError::thrown(result.view()));
    }

    R::from_owned(result)
}

/// Calls a function by its name. The generic parameter is the type of the result, the
/// arguments can be a [hlist](crate::hlist), a vector or an array. A throwable returned by
/// the function is returned as [MetaCallError::Thrown]. Prefer [metacall!](crate::metacall!)
/// for passing arguments of different types. For example:
/// ```
/// let sum = metacall::metacall::<i32>("sum", [1, 2]).unwrap();
/// let concat = metacall::metacall::<String>("concat", metacall::hlist!["a", 'b', 3]).unwrap();
/// ```
pub fn metacall<R: FromValue>(name: impl AsRef<str>, args: impl Args) -> Result<R> {
    let name = name.as_ref();
    let c_name = CString::new(name)?;
    let function = unsafe { metacall_function(c_name.as_ptr()) };

    if function.is_null() {
        return Err(MetaCallError::FunctionNotFound(name.to_owned()));
    }

    call_result(call_raw(args, |args, size| unsafe {
        metacallfv_s(function, args, size)
    })?)
}

/// Same as [metacall](fn@metacall) but the function is searched in a [Handle].
pub fn metacall_handle<R: FromValue>(
    handle: &Handle,
    name: impl AsRef<str>,
    args: impl Args,
) -> Result<R> {
    let name = name.as_ref();
    let c_name = CString::new(name)?;
    let raw_handle = handle.as_raw();
    let function = if raw_handle.is_null() {
        std::ptr::null_mut()
    } else {
        unsafe { metacall_handle_function(raw_handle, c_name.as_ptr()) }
    };

    if function.is_null() {
        return Err(MetaCallError::FunctionNotFound(name.to_owned()));
    }

    call_result(call_raw(args, |args, size| unsafe {
        metacallfv_s(function, args, size)
    })?)
}
