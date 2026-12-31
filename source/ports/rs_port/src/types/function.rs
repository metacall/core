//! MetaCall function handles, signatures, and compile-time typed function wrappers.

use crate::{
    call::{call_fn_raw, call_fn_typed, IntoArgs},
    error::{ConversionError, Error},
    handle::HandleInner,
    runtime::active_runtime_rc,
    types::future::{
        call_fn_async_local, call_fn_async_typed, call_fn_await_with, Future, IntoCallbackReturn,
        LocalFuture, MetaCallFuture,
    },
    value::{FromValue, FromValueOwned, Value, ValueRef, ValueType},
};
use metacall_sys::{
    metacall_function_async, metacall_function_parameter_type, metacall_function_return_type,
    metacall_function_size, metacall_function_t, metacall_value_id, metacall_value_to_function,
};
use std::{
    fmt::{self, Debug, Formatter},
    marker::PhantomData,
    rc::Rc,
};

/// reflected signature metadata of a MetaCall function.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signature {
    pub arity: usize,
    pub param_types: Vec<Option<ValueType>>,
    pub return_type: Option<ValueType>,
    pub is_async: bool,
}

/// zero-copy borrowed reference to a `METACALL_FUNCTION` value.
#[derive(Clone, Copy)]
pub struct FunctionRef<'a> {
    value: ValueRef<'a>,
}

impl<'a> FunctionRef<'a> {
    pub(crate) fn from_checked_value(value: ValueRef<'a>) -> Self {
        Self { value }
    }

    pub fn as_value_ref(self) -> ValueRef<'a> {
        self.value
    }

    pub fn as_raw_function(self) -> *mut metacall_function_t {
        // SAFETY: `self.value` is a live `METACALL_FUNCTION`.
        unsafe { metacall_value_to_function(self.value.as_raw()) }
    }

    /// number of declared parameters.
    pub fn arity(self) -> usize {
        // SAFETY: raw function pointer is valid for `'a`.
        unsafe { metacall_function_size(self.as_raw_function()) }
    }

    /// reflected type of parameter `index`, or `None` if dynamic or out of range.
    pub fn param_type(self, index: usize) -> Option<ValueType> {
        let mut id = metacall_value_id::METACALL_INVALID;
        // SAFETY: raw function pointer is valid and `id` is writable.
        let status =
            unsafe { metacall_function_parameter_type(self.as_raw_function(), index, &mut id) };
        if status == 0 {
            ValueType::from_raw(id)
        } else {
            None
        }
    }

    /// reflected return type, or `None` if dynamic/untyped.
    pub fn return_type(self) -> Option<ValueType> {
        let mut id = metacall_value_id::METACALL_INVALID;
        // SAFETY: raw function pointer is valid and `id` is writable.
        let status = unsafe { metacall_function_return_type(self.as_raw_function(), &mut id) };
        if status == 0 {
            ValueType::from_raw(id)
        } else {
            None
        }
    }

    /// returns `true` when MetaCall reports this function as asynchronous.
    pub fn is_async(self) -> bool {
        // `function_async_id`: 0 = sync, 1 = async, -1 = error.
        unsafe { metacall_function_async(self.as_raw_function()) == 1 }
    }

    /// collects full signature metadata into a [`Signature`].
    pub fn signature(self) -> Signature {
        let arity = self.arity();
        let param_types = (0..arity).map(|i| self.param_type(i)).collect();
        Signature {
            arity,
            param_types,
            return_type: self.return_type(),
            is_async: self.is_async(),
        }
    }

    /// invokes this function and converts its return value to `R`.
    pub fn call<R: FromValueOwned>(self, args: impl IntoArgs) -> Result<R, Error> {
        call_fn_typed(
            self.as_raw_function(),
            "<function>",
            args,
            active_runtime_rc(),
        )
    }

    /// invokes this function and returns the raw MetaCall [`Value`].
    pub fn call_raw(self, args: impl IntoArgs) -> Result<Value, Error> {
        call_fn_raw(
            self.as_raw_function(),
            "<function>",
            args,
            active_runtime_rc(),
        )
    }

    /// invokes this function asynchronously in one `metacallfv_await_s` call, returning a `Send`
    /// [`MetaCallFuture`] decoding into `T`.
    pub fn call_async<T>(self, args: impl IntoArgs) -> Result<MetaCallFuture<T>, Error>
    where
        T: for<'v> FromValue<'v> + Send + 'static,
    {
        let counter = active_runtime_rc().map(|rt| rt.live_send_futures());
        call_fn_async_typed(self.as_raw_function(), args, counter)
    }

    /// invokes this function asynchronously in one `metacallfv_await_s` call, returning a `!Send`
    /// [`LocalFuture`] supporting any [`FromValueOwned`] return type.
    pub fn call_async_local<R: FromValueOwned>(
        self,
        args: impl IntoArgs,
    ) -> Result<LocalFuture<R>, Error> {
        call_fn_async_local(self.as_raw_function(), args, active_runtime_rc())
    }

    /// invokes this function asynchronously with explicit resolve and reject callbacks, returning
    /// the chained [`Future`].
    ///
    /// note: in `node_loader`, if a non-async JS function throws synchronously, `bootstrap.js`
    /// invokes `on_reject` synchronously and returns its plain value rather than a `Promise`,
    /// which surfaces here as `ConversionError::TypeMismatch`.
    pub fn await_with<R1, M1, R2, M2, F1, F2>(
        self,
        args: impl IntoArgs,
        on_resolve: F1,
        on_reject: F2,
    ) -> Result<Future, Error>
    where
        R1: IntoCallbackReturn<M1>,
        R2: IntoCallbackReturn<M2>,
        F1: FnOnce(ValueRef<'_>) -> R1 + Send + 'static,
        F2: FnOnce(ValueRef<'_>) -> R2 + Send + 'static,
    {
        call_fn_await_with(
            self.as_raw_function(),
            args,
            on_resolve,
            on_reject,
            active_runtime_rc(),
        )
    }

    /// clones into an owned [`Function`].
    pub fn to_owned(self) -> Result<Function, ConversionError> {
        Ok(Function::from_checked_value(self.value.to_owned()?))
    }
}

impl Debug for FunctionRef<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("FunctionRef")
            .field("arity", &self.arity())
            .field("is_async", &self.is_async())
            .finish()
    }
}

/// owned RAII handle to a MetaCall function (`METACALL_FUNCTION`).
///
/// `!Send` and `!Sync`.
///
/// # Examples
///
/// ```compile_fail
/// fn assert_send<T: Send>() {}
/// assert_send::<metacall::Function>();
/// ```
#[derive(Clone)]
pub struct Function {
    // field order matters: `value` drops before `_handle` so the function refcount decrements
    // before its originating scoped `Handle` can call `metacall_clear`.
    value: Value,
    _handle: Option<Rc<HandleInner>>,
}

impl Function {
    pub(crate) fn from_checked_value(value: Value) -> Self {
        Self {
            value,
            _handle: None,
        }
    }

    pub(crate) fn from_checked_value_with_handle(value: Value, handle: Rc<HandleInner>) -> Self {
        Self {
            value,
            _handle: Some(handle),
        }
    }

    pub fn as_ref(&self) -> FunctionRef<'_> {
        FunctionRef::from_checked_value(self.value.as_ref())
    }

    pub fn as_value_ref(&self) -> ValueRef<'_> {
        self.value.as_ref()
    }

    /// unwraps the inner [`Value`], releasing any scoped [`Handle`](crate::Handle) keepalive.
    pub fn into_value(self) -> Value {
        self.value
    }

    pub fn as_raw_function(&self) -> *mut metacall_function_t {
        self.as_ref().as_raw_function()
    }

    pub fn arity(&self) -> usize {
        self.as_ref().arity()
    }

    pub fn param_type(&self, index: usize) -> Option<ValueType> {
        self.as_ref().param_type(index)
    }

    pub fn return_type(&self) -> Option<ValueType> {
        self.as_ref().return_type()
    }

    pub fn is_async(&self) -> bool {
        self.as_ref().is_async()
    }

    pub fn signature(&self) -> Signature {
        self.as_ref().signature()
    }

    /// calls this function and converts its return value to `R`.
    pub fn call<R: FromValueOwned>(&self, args: impl IntoArgs) -> Result<R, Error> {
        call_fn_typed(
            self.as_raw_function(),
            "<function>",
            args,
            self.value.runtime_rc(),
        )
    }

    /// calls this function and returns the raw MetaCall [`Value`].
    pub fn call_raw(&self, args: impl IntoArgs) -> Result<Value, Error> {
        call_fn_raw(
            self.as_raw_function(),
            "<function>",
            args,
            self.value.runtime_rc(),
        )
    }

    /// calls this function asynchronously in one `metacallfv_await_s` call, returning a `Send`
    /// [`MetaCallFuture`] decoding into `T`.
    pub fn call_async<T>(&self, args: impl IntoArgs) -> Result<MetaCallFuture<T>, Error>
    where
        T: for<'v> FromValue<'v> + Send + 'static,
    {
        let counter = self.value.runtime_rc().map(|rt| rt.live_send_futures());
        call_fn_async_typed(self.as_raw_function(), args, counter)
    }

    /// calls this function asynchronously in one `metacallfv_await_s` call, returning a `!Send`
    /// [`LocalFuture`] supporting any [`FromValueOwned`] return type.
    pub fn call_async_local<R: FromValueOwned>(
        &self,
        args: impl IntoArgs,
    ) -> Result<LocalFuture<R>, Error> {
        call_fn_async_local(self.as_raw_function(), args, self.value.runtime_rc())
    }

    /// calls this function asynchronously with explicit resolve and reject callbacks, returning
    /// the chained [`Future`].
    pub fn await_with<R1, M1, R2, M2, F1, F2>(
        &self,
        args: impl IntoArgs,
        on_resolve: F1,
        on_reject: F2,
    ) -> Result<Future, Error>
    where
        R1: IntoCallbackReturn<M1>,
        R2: IntoCallbackReturn<M2>,
        F1: FnOnce(ValueRef<'_>) -> R1 + Send + 'static,
        F2: FnOnce(ValueRef<'_>) -> R2 + Send + 'static,
    {
        call_fn_await_with(
            self.as_raw_function(),
            args,
            on_resolve,
            on_reject,
            self.value.runtime_rc(),
        )
    }

    /// binds compile-time argument and return types to this function handle.
    pub fn typed<Args: IntoArgs, Ret: FromValueOwned>(self) -> TypedFunction<Args, Ret> {
        TypedFunction {
            inner: self,
            _marker: PhantomData,
        }
    }
}

impl Debug for Function {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("Function")
            .field("arity", &self.arity())
            .field("is_async", &self.is_async())
            .finish()
    }
}

impl From<Function> for Value {
    fn from(func: Function) -> Self {
        func.into_value()
    }
}

/// compile-time typed wrapper around [`Function`].
pub struct TypedFunction<Args, Ret> {
    inner: Function,
    _marker: PhantomData<fn(Args) -> Ret>,
}

impl<Args, Ret> Clone for TypedFunction<Args, Ret> {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
            _marker: PhantomData,
        }
    }
}

impl<Args, Ret> Debug for TypedFunction<Args, Ret> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        Debug::fmt(&self.inner, f)
    }
}

impl<Args: IntoArgs, Ret: FromValueOwned> TypedFunction<Args, Ret> {
    /// invokes the wrapped function with compile-time checked `Args` and `Ret`.
    pub fn call(&self, args: Args) -> Result<Ret, Error> {
        self.inner.call::<Ret>(args)
    }

    pub fn as_function(&self) -> &Function {
        &self.inner
    }

    pub fn into_inner(self) -> Function {
        self.inner
    }
}
