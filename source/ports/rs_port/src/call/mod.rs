//! zero-allocation stack-buffered argument passing and foreign call dispatch.

pub(crate) mod hlist;
mod macros;

use crate::{
    error::{CallError, ConversionError, Error},
    ffi::with_cstr,
    runtime::RuntimeInner,
    value::{FromValueOwned, IntoValue, Value, ValueType, ValueView},
};
use metacall_sys::{
    metacall_function, metacall_function_t, metacall_handle_t, metacall_value_destroy,
    metacall_value_t, metacallfv_s, metacallhv_s,
};
use std::{ptr, rc::Rc};

/// destroys every non-null raw argument pointer in `ptrs[..initialized]` on scope exit.
///
/// reading the slice *after* the C call handles `metacallfv_s` and `metacallv_method` in-place
/// argument casting, where C destroys the original value and overwrites `args[i]` with the cast
/// value. also prevents leaks if a mid-tuple conversion returns `Err` or if a callback unwinds.
pub(crate) struct ArgsGuard<'a> {
    pub(crate) ptrs: &'a mut [*mut metacall_value_t],
    pub(crate) initialized: usize,
}

impl<'a> ArgsGuard<'a> {
    pub(crate) fn new(ptrs: &'a mut [*mut metacall_value_t]) -> Self {
        Self {
            ptrs,
            initialized: 0,
        }
    }

    pub(crate) fn push(&mut self, ptr: *mut metacall_value_t) {
        self.ptrs[self.initialized] = ptr;
        self.initialized += 1;
    }

    pub(crate) fn as_mut_slice(&mut self) -> &mut [*mut metacall_value_t] {
        &mut self.ptrs[..self.initialized]
    }
}

impl Drop for ArgsGuard<'_> {
    fn drop(&mut self) {
        for &ptr in &self.ptrs[..self.initialized] {
            if !ptr.is_null() {
                // SAFETY: each slot holds either our original converted arg or the replacement
                // written in place by `metacallfv_s` / `metacallv_method`.
                unsafe { metacall_value_destroy(ptr) };
            }
        }
    }
}

/// passes converted argument pointers to a MetaCall C call with zero heap allocation for tuples.
///
/// implemented for `()` and tuples up to 16 elements on the stack, for [`Args`] (runtime-sized
/// iterators), and for internal heterogeneous lists expanded by [`metacall!`](crate::metacall!).
pub trait IntoArgs: Sized {
    fn with_raw_args<R, F>(self, f: F) -> Result<R, ConversionError>
    where
        F: FnOnce(&mut [*mut metacall_value_t]) -> R;
}

impl IntoArgs for () {
    fn with_raw_args<R, F>(self, f: F) -> Result<R, ConversionError>
    where
        F: FnOnce(&mut [*mut metacall_value_t]) -> R,
    {
        Ok(f(&mut []))
    }
}

macro_rules! impl_into_args_tuple {
    ($count:expr => $(($idx:tt, $ty:ident)),+ $(,)?) => {
        impl<$($ty: IntoValue),+> IntoArgs for ($($ty,)+) {
            fn with_raw_args<R, F>(self, f: F) -> Result<R, ConversionError>
            where
                F: FnOnce(&mut [*mut metacall_value_t]) -> R,
            {
                let mut buf = [ptr::null_mut::<metacall_value_t>(); $count];
                let mut guard = ArgsGuard::new(&mut buf);
                $(
                    guard.push(self.$idx.into_raw_value()?);
                )+
                Ok(f(guard.as_mut_slice()))
            }
        }
    };
}

impl_into_args_tuple!(1 => (0, T0));
impl_into_args_tuple!(2 => (0, T0), (1, T1));
impl_into_args_tuple!(3 => (0, T0), (1, T1), (2, T2));
impl_into_args_tuple!(4 => (0, T0), (1, T1), (2, T2), (3, T3));
impl_into_args_tuple!(5 => (0, T0), (1, T1), (2, T2), (3, T3), (4, T4));
impl_into_args_tuple!(6 => (0, T0), (1, T1), (2, T2), (3, T3), (4, T4), (5, T5));
impl_into_args_tuple!(7 => (0, T0), (1, T1), (2, T2), (3, T3), (4, T4), (5, T5), (6, T6));
impl_into_args_tuple!(8 => (0, T0), (1, T1), (2, T2), (3, T3), (4, T4), (5, T5), (6, T6), (7, T7));
impl_into_args_tuple!(9 => (0, T0), (1, T1), (2, T2), (3, T3), (4, T4), (5, T5), (6, T6), (7, T7), (8, T8));
impl_into_args_tuple!(10 => (0, T0), (1, T1), (2, T2), (3, T3), (4, T4), (5, T5), (6, T6), (7, T7), (8, T8), (9, T9));
impl_into_args_tuple!(11 => (0, T0), (1, T1), (2, T2), (3, T3), (4, T4), (5, T5), (6, T6), (7, T7), (8, T8), (9, T9), (10, T10));
impl_into_args_tuple!(12 => (0, T0), (1, T1), (2, T2), (3, T3), (4, T4), (5, T5), (6, T6), (7, T7), (8, T8), (9, T9), (10, T10), (11, T11));
impl_into_args_tuple!(13 => (0, T0), (1, T1), (2, T2), (3, T3), (4, T4), (5, T5), (6, T6), (7, T7), (8, T8), (9, T9), (10, T10), (11, T11), (12, T12));
impl_into_args_tuple!(14 => (0, T0), (1, T1), (2, T2), (3, T3), (4, T4), (5, T5), (6, T6), (7, T7), (8, T8), (9, T9), (10, T10), (11, T11), (12, T12), (13, T13));
impl_into_args_tuple!(15 => (0, T0), (1, T1), (2, T2), (3, T3), (4, T4), (5, T5), (6, T6), (7, T7), (8, T8), (9, T9), (10, T10), (11, T11), (12, T12), (13, T13), (14, T14));
impl_into_args_tuple!(16 => (0, T0), (1, T1), (2, T2), (3, T3), (4, T4), (5, T5), (6, T6), (7, T7), (8, T8), (9, T9), (10, T10), (11, T11), (12, T12), (13, T13), (14, T14), (15, T15));

/// explicit adapter for passing a runtime-sized iterator of homogeneous arguments.
///
/// keeping this distinct from `IntoValue` ensures `(vec,)` always passes a single `METACALL_ARRAY`
/// argument while `Args::new(vec)` spreads each element as a separate positional argument.
#[derive(Debug, Clone)]
pub struct Args<I>(I);

impl<I> Args<I> {
    pub fn new<T>(iter: I) -> Self
    where
        I: IntoIterator<Item = T>,
        T: IntoValue,
    {
        Self(iter)
    }
}

impl<I, T> IntoArgs for Args<I>
where
    I: IntoIterator<Item = T>,
    T: IntoValue,
{
    fn with_raw_args<R, F>(self, f: F) -> Result<R, ConversionError>
    where
        F: FnOnce(&mut [*mut metacall_value_t]) -> R,
    {
        let mut buf = hlist::ArgBuf::new();
        for item in self.0 {
            buf.push(item.into_raw_value()?);
        }
        Ok(f(buf.as_mut_slice()))
    }
}

/// returns a valid non-null C `args` pointer for `slice`.
///
/// uses a local static empty slot instead of importing C's `metacall_null_args` data symbol
/// across the DLL boundary, which avoids MSVC `dllimport` LNK2019 link failures. C core only
/// checks `args != NULL` when `size == 0` and never dereferences or compares the pointer.
pub(crate) fn raw_args_ptr(slice: &mut [*mut metacall_value_t]) -> *mut *mut metacall_value_t {
    static mut EMPTY_ARGS: [*mut metacall_value_t; 1] = [ptr::null_mut()];
    if slice.is_empty() {
        ptr::addr_of_mut!(EMPTY_ARGS).cast::<*mut metacall_value_t>()
    } else {
        slice.as_mut_ptr()
    }
}

/// wraps a raw C call return pointer into `Value`, rejecting `NULL` as `CallError::NullReturn`.
pub(crate) fn wrap_call_return(
    raw: *mut metacall_value_t,
    name: &str,
    runtime: Option<Rc<RuntimeInner>>,
) -> Result<Value, Error> {
    Value::from_raw_with_runtime(raw, runtime).ok_or_else(|| {
        CallError::NullReturn {
            name: name.to_owned(),
        }
        .into()
    })
}

/// converts a raw call return [`Value`] into `R`, turning uncaught `METACALL_THROWABLE` values
/// into `CallError::Thrown` unless `R::ACCEPTS_THROWABLE` is `true`.
pub(crate) fn decode_call_return<R: FromValueOwned>(value: Value) -> Result<R, Error> {
    if !R::ACCEPTS_THROWABLE && value.kind() == Some(ValueType::Throwable) {
        if let ValueView::Throwable(th) = value.view() {
            return Err(CallError::Thrown(Box::new(th.to_thrown_error())).into());
        }
    }
    R::from_value_owned(value).map_err(Error::Conversion)
}

/// extracts a [`CallError::Thrown`] if `value` is a throwable, otherwise returns `Ok(value)`.
pub(crate) fn check_not_throwable(value: Value) -> Result<Value, Error> {
    if value.kind() == Some(ValueType::Throwable) {
        if let ValueView::Throwable(th) = value.view() {
            return Err(CallError::Thrown(Box::new(th.to_thrown_error())).into());
        }
    }
    Ok(value)
}

pub(crate) fn call_global_raw(
    name: &str,
    args: impl IntoArgs,
    runtime: Option<Rc<RuntimeInner>>,
) -> Result<Value, Error> {
    let raw_fn = with_cstr(name, |c_name| {
        // SAFETY: `c_name` is NUL-terminated and runtime is initialized.
        unsafe { metacall_function(c_name) }
    })?;

    if raw_fn.is_null() {
        return Err(CallError::NotFound {
            name: name.to_owned(),
        }
        .into());
    }

    call_fn_raw(raw_fn, name, args, runtime)
}

pub(crate) fn call_global_typed<R: FromValueOwned>(
    name: &str,
    args: impl IntoArgs,
    runtime: Option<Rc<RuntimeInner>>,
) -> Result<R, Error> {
    let val = call_global_raw(name, args, runtime)?;
    decode_call_return(val)
}

pub(crate) fn call_handle_raw(
    handle: *mut metacall_handle_t,
    name: &str,
    args: impl IntoArgs,
    runtime: Option<Rc<RuntimeInner>>,
) -> Result<Value, Error> {
    let ret = with_cstr(name, |c_name| {
        args.with_raw_args(|raw_args| {
            let ptr = raw_args_ptr(raw_args);
            let len = raw_args.len();
            // SAFETY: `handle` is live, `c_name` is NUL-terminated, and `ArgsGuard` destroys
            // the post-call `raw_args` slice after `metacallhv_s` returns.
            unsafe { metacallhv_s(handle, c_name, ptr, len) }
        })
    })??;

    wrap_call_return(ret, name, runtime)
}

pub(crate) fn call_handle_typed<R: FromValueOwned>(
    handle: *mut metacall_handle_t,
    name: &str,
    args: impl IntoArgs,
    runtime: Option<Rc<RuntimeInner>>,
) -> Result<R, Error> {
    let val = call_handle_raw(handle, name, args, runtime)?;
    decode_call_return(val)
}

pub(crate) fn call_fn_raw(
    func: *mut metacall_function_t,
    name: &str,
    args: impl IntoArgs,
    runtime: Option<Rc<RuntimeInner>>,
) -> Result<Value, Error> {
    let ret = args.with_raw_args(|raw_args| {
        let ptr = raw_args_ptr(raw_args);
        let len = raw_args.len();
        // SAFETY: `func` is a valid function pointer and `ArgsGuard` destroys the post-call
        // `raw_args` entries (including any in-place casts performed by `metacallfv_s`).
        unsafe { metacallfv_s(func, ptr, len) }
    })?;

    wrap_call_return(ret, name, runtime)
}

pub(crate) fn call_fn_typed<R: FromValueOwned>(
    func: *mut metacall_function_t,
    name: &str,
    args: impl IntoArgs,
    runtime: Option<Rc<RuntimeInner>>,
) -> Result<R, Error> {
    let val = call_fn_raw(func, name, args, runtime)?;
    decode_call_return(val)
}
