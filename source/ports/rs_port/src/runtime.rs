//! process-singleton runtime lifecycle guard (`MetaCall`) and configuration builder.

use crate::{
    call::{call_global_raw, call_global_typed, IntoArgs},
    error::{CallError, ConversionError, DestroyError, Error, InitError, LoadError, SerialError},
    ffi::{cstr_opt, with_cstr, Allocator},
    handle::{GlobalScope, Handle, LoadBuilder, Tag},
    register::{
        create_closure, create_closure_raw, register_global, register_global_raw, RegisterFn,
        RegisteredClosure,
    },
    types::{
        future::{call_global_async_local, call_global_async_typed, IntoCallbackReturn},
        template::{lookup_global_template, query_loader_type, query_loader_types},
        Class, Function, LoaderType, LocalFuture, MetaCallFuture, Template,
    },
    value::{FromValue, FromValueOwned, IntoValue, Value, ValueRef},
};
use metacall_sys::{
    metacall_class, metacall_destroy, metacall_flags, metacall_function, metacall_initialize,
    metacall_initialize_args, metacall_initialize_configuration_type, metacall_initialize_ex,
    metacall_inspect, metacall_inspect_value, metacall_is_initialized, metacall_log_null,
    metacall_value_create_class, metacall_value_create_function, metacall_version,
    metacall_version_hex, METACALL_FLAGS_FORK_SAFE,
};
use std::{
    cell::RefCell,
    ffi::{c_char, c_int, CString},
    path::Path,
    ptr::{self, NonNull},
    rc::{Rc, Weak},
    sync::{
        atomic::{AtomicU8, AtomicUsize, Ordering},
        Arc,
    },
};

/// minimum linked `libmetacall` version (`0.9.0`, guaranteeing `metacall_error_exception` and the
/// 21-variant `metacall_value_id` table).
pub const MIN_CORE_VERSION: u32 = 0x0009_0000;

const STATE_UNINIT: u8 = 0;
const STATE_INITIALIZING: u8 = 1;
const STATE_ACTIVE: u8 = 2;
const STATE_DESTROYING: u8 = 3;

static STATE: AtomicU8 = AtomicU8::new(STATE_UNINIT);

thread_local! {
    static ACTIVE_RUNTIME: RefCell<Weak<RuntimeInner>> = const { RefCell::new(Weak::new()) };
}

/// owns process-level MetaCall lifetime and backing allocations held by C.
///
/// `!Send` and `!Sync` through `Rc<RuntimeInner>` so `metacall_initialize` and
/// `metacall_destroy` always run on the same thread.
pub(crate) struct RuntimeInner {
    // keeps `char **` passed to `metacall_initialize_args` alive until after teardown reset.
    _argv_strings: Vec<CString>,
    _argv_ptrs: Vec<*mut c_char>,
    // keeps registered closure boxes and scope key `CString`s alive until after `metacall_destroy()`.
    registered: RefCell<Vec<RegisteredClosure>>,
    // counts live `Send` `MetaCallFuture` handles so `MetaCall::try_destroy()` refuses teardown
    // while a cross-thread future is still held alive.
    live_send_futures: Arc<AtomicUsize>,
}

impl RuntimeInner {
    pub(crate) fn push_registered(&self, entry: RegisteredClosure) {
        self.registered.borrow_mut().push(entry);
    }

    pub(crate) fn live_send_futures(&self) -> Arc<AtomicUsize> {
        Arc::clone(&self.live_send_futures)
    }
}

impl Drop for RuntimeInner {
    fn drop(&mut self) {
        ACTIVE_RUNTIME.with(|cell| {
            *cell.borrow_mut() = Weak::new();
        });

        STATE.store(STATE_DESTROYING, Ordering::Release);

        // SAFETY: MetaCall was initialized on this thread and all owned Values/Handles
        // holding `Rc<RuntimeInner>` have already run their `Drop` before this point.
        unsafe {
            metacall_destroy();
            // clear global argv pointer before `_argv_strings` and `_argv_ptrs` drop.
            metacall_initialize_args(0, ptr::null_mut());
        }

        STATE.store(STATE_UNINIT, Ordering::Release);
    }
}

/// returns a clone of the active Rust runtime handle on this thread, if any.
pub(crate) fn active_runtime_rc() -> Option<Rc<RuntimeInner>> {
    ACTIVE_RUNTIME.with(|cell| cell.borrow().upgrade())
}

/// verifies that MetaCall is initialized and returns the active Rust runtime token if Rust
/// owns the runtime.
///
/// returns `Ok(None)` when MetaCall was initialized externally by C (for example inside
/// `rs_loader`).
pub(crate) fn require_initialized_runtime() -> Result<Option<Rc<RuntimeInner>>, ()> {
    if let Some(rc) = active_runtime_rc() {
        return Ok(Some(rc));
    }

    // FIXME: remove this C-hosted fallback once `rs_loader` is refactored to pass an explicit
    // host runtime handle instead of relying on ambient C initialization.
    // SAFETY: `metacall_is_initialized(NULL)` returns 0 when core is initialized.
    if unsafe { metacall_is_initialized(ptr::null()) } == 0 {
        return Ok(None);
    }

    Err(())
}

/// version metadata reported by the linked `libmetacall` library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
    pub hex: u32,
    pub revision: &'static str,
    pub version_str: &'static str,
    pub name: &'static str,
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if !self.version_str.is_empty() {
            f.write_str(self.version_str)
        } else {
            write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
        }
    }
}

/// handle to the process-singleton MetaCall runtime.
///
/// dropping `MetaCall` shuts down the runtime once all owned [`Value`], [`Handle`], and
/// [`LocalFuture`] instances created from it have also been dropped. note that `drop(mc)` does
/// not wait for detached `Send` [`MetaCallFuture`] handles; use [`MetaCall::try_destroy`] when
/// you want deterministic shutdown that reports lingering references (including live
/// `MetaCallFuture`s) instead of deferring teardown.
///
/// `MetaCall` is `!Send` and `!Sync` because MetaCall requires `metacall_initialize` and
/// `metacall_destroy` to run on the same thread.
///
/// # Examples
///
/// ```compile_fail
/// fn assert_send<T: Send>() {}
/// assert_send::<metacall::MetaCall>();
/// ```
///
/// ```compile_fail
/// fn assert_sync<T: Sync>() {}
/// assert_sync::<metacall::MetaCall>();
/// ```
pub struct MetaCall {
    inner: Rc<RuntimeInner>,
}

impl std::fmt::Debug for MetaCall {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let active_refs = (Rc::strong_count(&self.inner) - 1)
            + self.inner.live_send_futures.load(Ordering::Acquire);
        f.debug_struct("MetaCall")
            .field("active_refs", &active_refs)
            .finish()
    }
}

impl MetaCall {
    /// initializes MetaCall with default settings.
    pub fn init() -> Result<Self, InitError> {
        Self::builder().init()
    }

    /// returns a builder for configuring logging, flags, argv, and per-loader options before init.
    pub fn builder() -> MetaCallBuilder {
        MetaCallBuilder::default()
    }

    /// attempts to shut down MetaCall immediately.
    ///
    /// fails and returns `(self, DestroyError::ActiveReferences { count })` if any [`Handle`],
    /// runtime-bound [`Value`], [`LocalFuture`], or live [`MetaCallFuture`] is still alive,
    /// preventing use-after-free during teardown.
    pub fn try_destroy(self) -> Result<(), (Self, DestroyError)> {
        let send_futures = self.inner.live_send_futures.load(Ordering::Acquire);
        if send_futures > 0 {
            let count = Rc::strong_count(&self.inner).saturating_sub(1) + send_futures;
            return Err((self, DestroyError::ActiveReferences { count }));
        }
        match Rc::try_unwrap(self.inner) {
            Ok(inner) => {
                drop(inner);
                Ok(())
            }
            Err(inner) => {
                let count = Rc::strong_count(&inner).saturating_sub(1)
                    + inner.live_send_futures.load(Ordering::Acquire);
                Err((Self { inner }, DestroyError::ActiveReferences { count }))
            }
        }
    }

    /// returns `true` if MetaCall core (when `tag` is `None`) or a specific loader is initialized.
    pub fn is_initialized(tag: Option<&Tag>) -> bool {
        match tag {
            None => {
                // SAFETY: `NULL` queries core initialization state.
                unsafe { metacall_is_initialized(ptr::null()) == 0 }
            }
            Some(tag) => match tag.as_cstr() {
                Ok(c_tag) => {
                    // SAFETY: `c_tag` is NUL-terminated.
                    unsafe { metacall_is_initialized(c_tag.as_ptr()) == 0 }
                }
                Err(_) => false,
            },
        }
    }

    /// returns version information for the linked `libmetacall`.
    pub fn version() -> Version {
        // SAFETY: `metacall_version` returns a pointer to static constant storage.
        let v = unsafe { &*metacall_version() };
        let hex = unsafe { metacall_version_hex() };
        let to_static = |ptr: *const c_char| -> &'static str {
            // SAFETY: fields in `metacall_version()` point to static C string literals.
            unsafe { cstr_opt(ptr) }
                .and_then(|c| c.to_str().ok())
                .unwrap_or("")
        };
        Version {
            major: v.major,
            minor: v.minor,
            patch: v.patch,
            hex,
            revision: to_static(v.revision),
            version_str: to_static(v.str_),
            name: to_static(v.name),
        }
    }

    pub(crate) fn runtime_rc(&self) -> Rc<RuntimeInner> {
        Rc::clone(&self.inner)
    }

    /// starts loading scripts, memory buffers, or packages using loader `tag`.
    pub fn load(&self, tag: Tag) -> LoadBuilder<'_, GlobalScope> {
        LoadBuilder::new(tag, Some(self.runtime_rc()))
    }

    /// sets the execution search path for loader `tag`.
    pub fn execution_path(&self, tag: Tag, path: impl AsRef<Path>) -> Result<(), LoadError> {
        crate::handle::set_execution_path(tag, path.as_ref())
    }

    /// loads a MetaCall configuration file into the global scope.
    pub fn load_configuration(&self, path: impl AsRef<Path>) -> Result<(), LoadError> {
        crate::handle::load_configuration_global(path.as_ref())
    }

    /// loads a MetaCall configuration file into a private [`Handle`].
    pub fn load_configuration_scoped(&self, path: impl AsRef<Path>) -> Result<Handle, LoadError> {
        crate::handle::load_configuration_scoped(path.as_ref(), self.runtime_rc())
    }

    /// looks up a function by name in the global scope.
    pub fn function(&self, name: &str) -> Result<Function, Error> {
        lookup_global_function(name, Some(self.runtime_rc()))
    }

    /// returns `true` if a function named `name` exists in the global scope.
    pub fn has_function(&self, name: &str) -> bool {
        has_global_function(name)
    }

    /// looks up a class by name in the global scope.
    pub fn class(&self, name: &str) -> Result<Class, Error> {
        lookup_global_class(name, Some(self.runtime_rc()))
    }

    /// looks up a generic template by name in the global scope (`metacall_template`).
    pub fn template(&self, name: &str) -> Result<Template, Error> {
        lookup_global_template(name, Some(self.runtime_rc()))
    }

    /// lists all language-side types registered by loader `tag` (`metacall_loader_types`).
    pub fn loader_types(&self, tag: Tag) -> Result<Vec<LoaderType>, Error> {
        query_loader_types(&tag, Some(self.runtime_rc()))
    }

    /// looks up a single language-side type registered by loader `tag` (`metacall_loader_type`).
    pub fn loader_type(&self, tag: Tag, name: &str) -> Result<LoaderType, Error> {
        query_loader_type(&tag, name, Some(self.runtime_rc()))
    }

    /// calls a function in the global scope and converts its return value to `R`.
    pub fn call<R: FromValueOwned>(&self, name: &str, args: impl IntoArgs) -> Result<R, Error> {
        call_global_typed(name, args, Some(self.runtime_rc()))
    }

    /// calls a function in the global scope and returns the raw MetaCall [`Value`].
    ///
    /// unlike [`Self::call`], this does not intercept `METACALL_THROWABLE` values into
    /// `CallError::Thrown`. a `NULL` return from C still fails with `CallError::NullReturn`.
    pub fn call_raw(&self, name: &str, args: impl IntoArgs) -> Result<Value, Error> {
        call_global_raw(name, args, Some(self.runtime_rc()))
    }

    /// invokes a global async function in one `metacallfv_await_s` call, returning a `Send`
    /// [`MetaCallFuture`] decoding into `T`.
    pub fn call_async<T>(&self, name: &str, args: impl IntoArgs) -> Result<MetaCallFuture<T>, Error>
    where
        T: for<'a> FromValue<'a> + Send + 'static,
    {
        call_global_async_typed(name, args, Some(self.inner.live_send_futures()))
    }

    /// invokes a global async function in one `metacallfv_await_s` call, returning a `!Send`
    /// [`LocalFuture`] supporting any [`FromValueOwned`] return type.
    pub fn call_async_local<R: FromValueOwned>(
        &self,
        name: &str,
        args: impl IntoArgs,
    ) -> Result<LocalFuture<R>, Error> {
        call_global_async_local(name, args, Some(self.runtime_rc()))
    }

    /// registers a typed Rust function or closure (`0..=16` args) into the global host scope.
    ///
    /// registered closures stay alive until after `metacall_destroy()` completes.
    ///
    /// # Examples
    ///
    /// non-`Send` closures are rejected at compile time because foreign runtimes invoke callbacks
    /// from their own threads:
    ///
    /// ```compile_fail
    /// use std::rc::Rc;
    /// fn test(mc: &metacall::MetaCall) {
    ///     let local = Rc::new(1_i64);
    ///     let _ = mc.register("bad", move || *local);
    /// }
    /// ```
    pub fn register<F, Args, Marker>(&self, name: &str, func: F) -> Result<(), Error>
    where
        F: RegisterFn<Args, Marker>,
        Args: 'static,
        Marker: 'static,
    {
        register_global(&self.inner, name, func)
    }

    /// registers a dynamic-arity Rust closure receiving `&[ValueRef<'_>]` into the global host scope.
    pub fn register_raw<F, R, M>(&self, name: &str, func: F) -> Result<(), Error>
    where
        F: Fn(&[ValueRef<'_>]) -> R + Send + Sync + 'static,
        R: IntoCallbackReturn<M> + 'static,
        M: 'static,
    {
        register_global_raw(&self.inner, name, func)
    }

    /// wraps a typed Rust closure (`0..=16` args) as an anonymous first-class MetaCall [`Function`]
    /// that can be passed directly into foreign languages (for example as a JS callback).
    ///
    /// note: because MetaCall's host function interface has no closure destructor, the boxed
    /// closure stays owned by the runtime until `metacall_destroy()` completes even after the
    /// returned `Function` is dropped. avoid calling this in unbounded loops.
    pub fn closure<F, Args, Marker>(&self, func: F) -> Result<Function, Error>
    where
        F: RegisterFn<Args, Marker>,
        Args: 'static,
        Marker: 'static,
    {
        create_closure(&self.inner, func)
    }

    /// wraps a dynamic-arity Rust closure receiving `&[ValueRef<'_>]` as an anonymous [`Function`].
    ///
    /// like [`Self::closure`], the boxed closure remains owned by the runtime until
    /// `metacall_destroy()` completes.
    pub fn closure_raw<F, R, M>(&self, func: F) -> Result<Function, Error>
    where
        F: Fn(&[ValueRef<'_>]) -> R + Send + Sync + 'static,
        R: IntoCallbackReturn<M> + 'static,
        M: 'static,
    {
        create_closure_raw(&self.inner, func)
    }

    /// returns JSON introspection metadata for all loaded modules and symbols.
    pub fn inspect(&self) -> Result<String, SerialError> {
        inspect_json()
    }

    /// returns introspection metadata for all loaded modules and symbols as a MetaCall [`Value`].
    pub fn inspect_value(&self) -> Result<Value, Error> {
        inspect_as_value(Some(self.runtime_rc()))
    }
}

/// builder for configuring MetaCall before initialization.
#[derive(Default)]
pub struct MetaCallBuilder {
    log_null: bool,
    flags: Option<c_int>,
    args: Vec<String>,
    loader_options: Vec<(Tag, Result<Value, ConversionError>)>,
}

impl std::fmt::Debug for MetaCallBuilder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let tags: Vec<&str> = self
            .loader_options
            .iter()
            .map(|(t, _)| t.as_str())
            .collect();
        f.debug_struct("MetaCallBuilder")
            .field("log_null", &self.log_null)
            .field("flags", &self.flags)
            .field("args", &self.args)
            .field("loader_options_tags", &tags)
            .finish()
    }
}

impl MetaCallBuilder {
    /// suppresses default stdout logging (`metacall_log_null`).
    pub fn log_null(mut self) -> Self {
        self.log_null = true;
        self
    }

    /// sets raw runtime flags (`metacall_flags`; see `metacall_sys::METACALL_FLAGS_*`).
    pub fn flags(mut self, flags: c_int) -> Self {
        self.flags = Some(flags);
        self
    }

    /// enables or disables fork-safe runtime hooks (`METACALL_FLAGS_FORK_SAFE`).
    pub fn fork_safe(mut self, enabled: bool) -> Self {
        let current = self.flags.unwrap_or(0);
        self.flags = Some(if enabled {
            current | METACALL_FLAGS_FORK_SAFE
        } else {
            current & !METACALL_FLAGS_FORK_SAFE
        });
        self
    }

    /// sets command-line arguments visible to loaded runtimes (`metacall_initialize_args`).
    pub fn args<I, S>(mut self, args: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.args = args.into_iter().map(Into::into).collect();
        self
    }

    /// attaches configuration options for a specific loader (`metacall_initialize_ex`).
    ///
    /// calling this multiple times for the same tag string (including `Tag::Custom` aliases)
    /// replaces the earlier options so duplicate tags cannot leak inside
    /// `loader_get_impl_plugin_options`. passing [`Tag::Extension`] (`"ext"`) is rejected during
    /// [`init`](Self::init) because C core initializes `"ext"` before options are applied.
    pub fn loader_options(mut self, tag: Tag, options: impl IntoValue) -> Self {
        let value = options.into_value();
        let key = tag.as_str();
        if let Some((_, slot)) = self
            .loader_options
            .iter_mut()
            .find(|(t, _)| t.as_str() == key)
        {
            *slot = value;
        } else {
            self.loader_options.push((tag, value));
        }
        self
    }

    /// initializes MetaCall with the configured settings.
    pub fn init(self) -> Result<MetaCall, InitError> {
        // verify ABI floor before taking the singleton state lock.
        // SAFETY: `metacall_version_hex` reads static compile-time constants.
        let found = unsafe { metacall_version_hex() };
        if found < MIN_CORE_VERSION {
            return Err(InitError::UnsupportedCoreVersion {
                found,
                minimum: MIN_CORE_VERSION,
            });
        }

        // validate args and loader options before transitioning global state.
        let mut argv_strings = Vec::with_capacity(self.args.len());
        for arg in self.args {
            let cstr = CString::new(arg).map_err(|_| ConversionError::NulByte)?;
            argv_strings.push(cstr);
        }

        let argc =
            c_int::try_from(argv_strings.len()).map_err(|_| ConversionError::IntOverflow {
                target: "c_int",
                value: argv_strings.len().to_string(),
            })?;

        // declared BEFORE `InitStateGuard` so if rollback runs on failure or panic, the guard
        // calls `metacall_destroy()` and `metacall_initialize_args(0, NULL)` before these drop.
        let mut argv_ptrs: Vec<*mut c_char> = if argv_strings.is_empty() {
            Vec::new()
        } else {
            argv_strings
                .iter()
                .map(|s| s.as_ptr().cast_mut())
                .chain(std::iter::once(ptr::null_mut()))
                .collect()
        };

        let mut prepared_options = Vec::with_capacity(self.loader_options.len());
        for (tag, opt_res) in self.loader_options {
            let c_tag = tag.as_cstr()?.into_owned();
            // `metacall_initialize()` pre-creates the `"ext"` plugin before `metacall_initialize_ex`
            // runs, so passing options for `"ext"` would hit `if (p != NULL) return p;` in C and
            // silently leak `options`. reject upfront before modifying global state.
            if tag.as_str() == "ext" {
                return Err(InitError::LoaderOptionsFailed {
                    tag: tag.to_string(),
                });
            }
            let val = opt_res?;
            prepared_options.push((tag, c_tag, val));
        }

        match STATE.compare_exchange(
            STATE_UNINIT,
            STATE_INITIALIZING,
            Ordering::AcqRel,
            Ordering::Acquire,
        ) {
            Ok(_) => {}
            Err(STATE_ACTIVE) => return Err(InitError::AlreadyInitialized),
            Err(STATE_INITIALIZING) => return Err(InitError::InProgress),
            Err(STATE_DESTROYING) => return Err(InitError::Destroying),
            Err(_) => return Err(InitError::AlreadyInitialized),
        }

        // guard resets STATE back to UNINIT if anything below returns early or panics.
        struct InitStateGuard {
            initialized_core: bool,
            registered_argv: bool,
            armed: bool,
        }
        impl Drop for InitStateGuard {
            fn drop(&mut self) {
                if self.armed {
                    if self.initialized_core {
                        // SAFETY: core was initialized on this thread during this init call.
                        unsafe {
                            metacall_destroy();
                        }
                    }
                    if self.registered_argv {
                        // SAFETY: clears argv registered by this call before `argv_ptrs` drops.
                        unsafe {
                            metacall_initialize_args(0, ptr::null_mut());
                        }
                    }
                    STATE.store(STATE_UNINIT, Ordering::Release);
                }
            }
        }

        let mut guard = InitStateGuard {
            initialized_core: false,
            registered_argv: false,
            armed: true,
        };

        // refuse to hijack a runtime already initialized externally by C (e.g. `METACALL_HOST`).
        // SAFETY: `metacall_is_initialized(NULL)` returns 0 when core is already initialized.
        if unsafe { metacall_is_initialized(ptr::null()) } == 0 {
            return Err(InitError::AlreadyInitialized);
        }

        if self.log_null {
            // SAFETY: must be called before `metacall_initialize`.
            unsafe { metacall_log_null() };
        }

        if let Some(flags) = self.flags {
            // SAFETY: must be called before `metacall_initialize`.
            unsafe { metacall_flags(flags) };
        }

        if !argv_ptrs.is_empty() {
            // SAFETY: `argv_strings` and `argv_ptrs` outlive `guard` on rollback and are moved
            // into `RuntimeInner` on success until `metacall_initialize_args(0, NULL)` runs.
            unsafe { metacall_initialize_args(argc, argv_ptrs.as_mut_ptr()) };
            guard.registered_argv = true;
        }

        // SAFETY: serialized via `STATE` CAS to run once while `STATE_INITIALIZING`.
        let code = unsafe { metacall_initialize() };
        if code != 0 {
            return Err(InitError::CoreInitFailed(code));
        }
        guard.initialized_core = true;

        // apply loader options one entry at a time: `metacall_initialize_ex` calls
        // `metacall_initialize()` (a no-op once initialized) and then `loader_set_options`
        // for that single tag, so a failure on entry `k` never leaks unvisited entries `k+1..`.
        for (tag, c_tag, val) in prepared_options {
            if unsafe { metacall_is_initialized(c_tag.as_ptr()) } == 0 {
                return Err(InitError::LoaderOptionsFailed {
                    tag: tag.to_string(),
                });
            }
            let raw_opt = val.into_raw();
            let mut entries = [
                metacall_initialize_configuration_type {
                    tag: c_tag.as_ptr(),
                    options: raw_opt,
                },
                metacall_initialize_configuration_type {
                    tag: ptr::null(),
                    options: ptr::null_mut(),
                },
            ];
            // SAFETY: `entries` is NULL-terminated and `raw_opt` transfers ownership to
            // `loader_get_impl_plugin_options` (which destroys it on error or keeps it on the
            // loader until `metacall_destroy`).
            let status = unsafe { metacall_initialize_ex(entries.as_mut_ptr()) };
            if status != 0 {
                return Err(InitError::LoaderOptionsFailed {
                    tag: tag.to_string(),
                });
            }
        }

        let inner = Rc::new(RuntimeInner {
            _argv_strings: argv_strings,
            _argv_ptrs: argv_ptrs,
            registered: RefCell::new(Vec::new()),
            live_send_futures: Arc::new(AtomicUsize::new(0)),
        });

        ACTIVE_RUNTIME.with(|cell| {
            *cell.borrow_mut() = Rc::downgrade(&inner);
        });

        guard.armed = false;
        STATE.store(STATE_ACTIVE, Ordering::Release);

        Ok(MetaCall { inner })
    }
}

pub(crate) fn has_global_function(name: &str) -> bool {
    with_cstr(name, |c_name| {
        // SAFETY: `c_name` is NUL-terminated and runtime is initialized.
        unsafe { !metacall_function(c_name).is_null() }
    })
    .unwrap_or(false)
}

pub(crate) fn lookup_global_function(
    name: &str,
    runtime: Option<Rc<RuntimeInner>>,
) -> Result<Function, Error> {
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

    // SAFETY: `metacall_value_create_function` increments the function's atomic refcount so the
    // returned `Value` owns a balanced reference destroyed on drop.
    let raw_val = unsafe { metacall_value_create_function(raw_fn) };
    let val =
        Value::from_raw_with_runtime(raw_val, runtime).ok_or(ConversionError::AllocationFailed)?;
    Ok(Function::from_checked_value(val))
}

pub(crate) fn lookup_global_class(
    name: &str,
    runtime: Option<Rc<RuntimeInner>>,
) -> Result<Class, Error> {
    let raw_cls = with_cstr(name, |c_name| {
        // SAFETY: `c_name` is NUL-terminated and runtime is initialized.
        unsafe { metacall_class(c_name) }
    })?;

    if raw_cls.is_null() {
        return Err(CallError::NotFound {
            name: name.to_owned(),
        }
        .into());
    }

    // SAFETY: `metacall_value_create_class` increments the class's atomic refcount.
    let raw_val = unsafe { metacall_value_create_class(raw_cls) };
    let val =
        Value::from_raw_with_runtime(raw_val, runtime).ok_or(ConversionError::AllocationFailed)?;
    Ok(Class::from_checked_value(val))
}

pub(crate) fn inspect_json() -> Result<String, SerialError> {
    require_initialized_runtime().map_err(|()| SerialError::NotInitialized)?;
    let allocator = Allocator::new()?;
    let mut size: usize = 0;
    // SAFETY: `allocator` is valid and `size` is writable.
    let raw = unsafe { metacall_inspect(&mut size, allocator.as_raw()) };
    let ptr = NonNull::new(raw).ok_or(SerialError::SerializeFailed)?;
    // SAFETY: `ptr` was allocated by `allocator` and has not been freed.
    let guard = unsafe { allocator.guard_buf(ptr) };
    let bytes = if size == 0 {
        &[]
    } else {
        // SAFETY: `metacall_inspect` returns a buffer of `size` bytes (including trailing NUL
        // for JSON serializers).
        let raw_slice = unsafe { std::slice::from_raw_parts(guard.as_ptr().cast::<u8>(), size) };
        raw_slice.strip_suffix(&[0]).unwrap_or(raw_slice)
    };
    Ok(std::str::from_utf8(bytes)?.to_owned())
}

pub(crate) fn inspect_as_value(runtime: Option<Rc<RuntimeInner>>) -> Result<Value, Error> {
    // SAFETY: `metacall_inspect_value` returns a freshly allocated map owned by the caller.
    let raw = unsafe { metacall_inspect_value() };
    Value::from_raw_with_runtime(raw, runtime).ok_or_else(|| SerialError::SerializeFailed.into())
}
