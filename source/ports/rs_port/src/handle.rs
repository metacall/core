//! loader tags, non-null scoped [`Handle`], and typestate [`LoadBuilder`].

use crate::{
    call::{call_handle_raw, call_handle_typed, IntoArgs},
    error::{CallError, ConversionError, Error, LoadError, RegisterError},
    ffi::{cstr_opt, with_cstr, Allocator},
    register::{register_in_handle, register_in_handle_raw, RegisterFn},
    runtime::{require_initialized_runtime, RuntimeInner},
    types::{
        future::{call_handle_async_local, call_handle_async_typed, IntoCallbackReturn},
        template::lookup_handle_template,
        Class, Function, LocalFuture, MetaCallFuture, Template,
    },
    value::{FromValue, FromValueOwned, IntoValue, Value, ValueRef},
};
use metacall_sys::{
    metacall_clear, metacall_execution_path, metacall_handle_class, metacall_handle_export,
    metacall_handle_function, metacall_handle_id, metacall_handle_populate, metacall_handle_t,
    metacall_load_from_configuration, metacall_load_from_file_ex, metacall_load_from_memory_ex,
    metacall_load_from_package_ex, metacall_value_create_class, metacall_value_create_function,
};
use std::{
    borrow::Cow,
    cell::{Cell, RefCell},
    collections::HashSet,
    convert::Infallible,
    ffi::{c_char, CStr, CString},
    fmt::{self, Debug, Display, Formatter},
    hash::{Hash, Hasher},
    path::{Path, PathBuf},
    ptr::{self, NonNull},
    rc::Rc,
    str::FromStr,
};

/// identifies a MetaCall language loader plugin.
///
/// equality and hashing compare [`Tag::as_str`] so `Tag::Custom("py".into()) == Tag::Python`.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum Tag {
    C,
    Cobol,
    Crystal,
    CSharp,
    Dart,
    Deno,
    Extension,
    File,
    Java,
    Julia,
    JavaScript,
    JSM,
    Kind,
    LLVM,
    Lua,
    Mock,
    NodeJS,
    Python,
    Ruby,
    RPC,
    Rust,
    TypeScript,
    Wasm,
    /// custom or out-of-tree loader tag string (for example `Tag::Custom("zig".into())`).
    Custom(Cow<'static, str>),
}

impl Tag {
    /// creates a tag from a loader name string, matching built-in tags when known and falling back
    /// to [`Tag::Custom`] otherwise.
    pub fn custom(name: impl Into<Cow<'static, str>>) -> Self {
        let name = name.into();
        match name.as_ref() {
            "c" => Self::C,
            "cob" => Self::Cobol,
            "cr" => Self::Crystal,
            "cs" => Self::CSharp,
            "dart" => Self::Dart,
            "deno" => Self::Deno,
            "ext" => Self::Extension,
            "file" => Self::File,
            "java" => Self::Java,
            "jl" => Self::Julia,
            "js" => Self::JavaScript,
            "jsm" => Self::JSM,
            "kind" => Self::Kind,
            "llvm" => Self::LLVM,
            "lua" => Self::Lua,
            "mock" => Self::Mock,
            "node" => Self::NodeJS,
            "py" => Self::Python,
            "rb" => Self::Ruby,
            "rpc" => Self::RPC,
            "rs" => Self::Rust,
            "ts" => Self::TypeScript,
            "wasm" => Self::Wasm,
            _ => Self::Custom(name),
        }
    }

    /// returns the matching tag for a source file extension without a leading dot (for example
    /// `"py"`, not `".py"`), or `None` if unrecognized.
    ///
    /// note: `"js"`/`"mjs"`/`"cjs"` map to [`Tag::NodeJS`] (matching MetaCall's NodeJS loader
    /// convention rather than [`Tag::JavaScript`]). use `Tag::Custom` for out-of-tree loaders.
    pub fn from_extension(ext: &str) -> Option<Self> {
        match ext {
            "c" => Some(Self::C),
            "cob" | "cbl" | "cpy" => Some(Self::Cobol),
            "cr" => Some(Self::Crystal),
            "cs" | "vb" => Some(Self::CSharp),
            "dart" => Some(Self::Dart),
            "java" => Some(Self::Java),
            "jl" => Some(Self::Julia),
            "js" | "mjs" | "cjs" | "node" => Some(Self::NodeJS),
            "jsm" => Some(Self::JSM),
            "lua" => Some(Self::Lua),
            "mock" => Some(Self::Mock),
            "py" => Some(Self::Python),
            "rb" => Some(Self::Ruby),
            "rs" => Some(Self::Rust),
            "ts" | "jsx" | "tsx" => Some(Self::TypeScript),
            "wat" | "wasm" => Some(Self::Wasm),
            _ => None,
        }
    }

    /// returns the matching tag for a compiled package extension (`.dll`, `.wasm`, `.rlib`).
    pub fn from_package_extension(ext: &str) -> Option<Self> {
        match ext {
            "dll" => Some(Self::CSharp),
            "wasm" => Some(Self::Wasm),
            "rlib" => Some(Self::Rust),
            _ => None,
        }
    }

    /// returns the tag name as `&str`.
    pub fn as_str(&self) -> &str {
        match self {
            Self::C => "c",
            Self::Cobol => "cob",
            Self::Crystal => "cr",
            Self::CSharp => "cs",
            Self::Dart => "dart",
            Self::Deno => "deno",
            Self::Extension => "ext",
            Self::File => "file",
            Self::Java => "java",
            Self::Julia => "jl",
            Self::JavaScript => "js",
            Self::JSM => "jsm",
            Self::Kind => "kind",
            Self::LLVM => "llvm",
            Self::Lua => "lua",
            Self::Mock => "mock",
            Self::NodeJS => "node",
            Self::Python => "py",
            Self::Ruby => "rb",
            Self::RPC => "rpc",
            Self::Rust => "rs",
            Self::TypeScript => "ts",
            Self::Wasm => "wasm",
            Self::Custom(s) => s.as_ref(),
        }
    }

    /// returns a zero-allocation `CStr` for built-in tags, converting `Tag::Custom` fallibly.
    pub(crate) fn as_cstr(&self) -> Result<Cow<'_, CStr>, ConversionError> {
        let static_cstr: Option<&'static CStr> = match self {
            Self::C => Some(c"c"),
            Self::Cobol => Some(c"cob"),
            Self::Crystal => Some(c"cr"),
            Self::CSharp => Some(c"cs"),
            Self::Dart => Some(c"dart"),
            Self::Deno => Some(c"deno"),
            Self::Extension => Some(c"ext"),
            Self::File => Some(c"file"),
            Self::Java => Some(c"java"),
            Self::Julia => Some(c"jl"),
            Self::JavaScript => Some(c"js"),
            Self::JSM => Some(c"jsm"),
            Self::Kind => Some(c"kind"),
            Self::LLVM => Some(c"llvm"),
            Self::Lua => Some(c"lua"),
            Self::Mock => Some(c"mock"),
            Self::NodeJS => Some(c"node"),
            Self::Python => Some(c"py"),
            Self::Ruby => Some(c"rb"),
            Self::RPC => Some(c"rpc"),
            Self::Rust => Some(c"rs"),
            Self::TypeScript => Some(c"ts"),
            Self::Wasm => Some(c"wasm"),
            Self::Custom(_) => None,
        };

        if let Some(cstr) = static_cstr {
            return Ok(Cow::Borrowed(cstr));
        }

        let Self::Custom(s) = self else {
            unreachable!();
        };
        let owned = CString::new(s.as_bytes()).map_err(|_| ConversionError::NulByte)?;
        Ok(Cow::Owned(owned))
    }
}

impl PartialEq for Tag {
    fn eq(&self, other: &Self) -> bool {
        self.as_str() == other.as_str()
    }
}

impl Eq for Tag {}

impl Hash for Tag {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.as_str().hash(state);
    }
}

impl PartialEq<str> for Tag {
    fn eq(&self, other: &str) -> bool {
        self.as_str() == other
    }
}

impl PartialEq<&str> for Tag {
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
    }
}

impl AsRef<str> for Tag {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl FromStr for Tag {
    type Err = Infallible;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(Self::custom(s.to_owned()))
    }
}

impl Display for Tag {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// child handle loaded into a parent `Handle` via `handle.load(...)` + `populate`.
/// cleared in LIFO order before the parent handle's own `metacall_clear`, avoiding the C core
/// leak when passing a non-null `*handle_ptr` directly to `metacall_load_from_*`.
struct OwnedChildHandle(NonNull<metacall_handle_t>);

impl Drop for OwnedChildHandle {
    fn drop(&mut self) {
        // SAFETY: parent handle is still live when `owned_children` is drained.
        unsafe {
            let _ = metacall_clear(self.0.as_ptr());
        }
    }
}

pub(crate) struct HandleInner {
    ptr: NonNull<metacall_handle_t>,
    // owning loader tag when created via `LoadBuilder::scoped`; `None` for configuration handles.
    tag: Option<Tag>,
    // tracked child handles created by `handle.load(...)`, cleared before `self.ptr`.
    owned_children: RefCell<Vec<OwnedChildHandle>>,
    // destination handles into which `self` was populated via `dest.populate(&self)`.
    // holding strong `Rc` refs here ensures `HandleInner::drop` runs `metacall_clear(self.ptr)`
    // BEFORE any target in `populated_targets` can call `metacall_clear`, avoiding the
    // dangling-pointer UAF in `loader_impl_destroy_handle`'s `populated_handles` walk.
    populated_targets: RefCell<Vec<Rc<HandleInner>>>,
    cleared: Cell<bool>,
    // field order matters: `Drop::drop` clears `owned_children` then `ptr`, then
    // `populated_targets` drops, then `_runtime` drops so `metacall_destroy()` always runs last.
    // FIXME: remove the `None` C-hosted path once `rs_loader` is refactored to pass an explicit
    // host runtime handle.
    _runtime: Option<Rc<RuntimeInner>>,
}

impl HandleInner {
    fn reaches(&self, target: &Rc<HandleInner>) -> bool {
        fn dfs(
            node: &HandleInner,
            target: &Rc<HandleInner>,
            visited: &mut HashSet<*const HandleInner>,
        ) -> bool {
            if !visited.insert(ptr::from_ref(node)) {
                return false;
            }
            node.populated_targets
                .borrow()
                .iter()
                .any(|t| Rc::ptr_eq(t, target) || dfs(t, target, visited))
        }

        let mut visited = HashSet::new();
        dfs(self, target, &mut visited)
    }

    fn clear_children_lifo(&self) {
        let mut children = self.owned_children.borrow_mut();
        while let Some(child) = children.pop() {
            drop(child);
        }
    }
}

impl Drop for HandleInner {
    fn drop(&mut self) {
        if !self.cleared.get() {
            // clear children first while `self.ptr` is still valid so C removes their symbols
            // from `self.ptr->ctx` cleanly.
            self.clear_children_lifo();
            // SAFETY: `self.ptr` is valid and all `populated_targets` are still live.
            unsafe {
                let _ = metacall_clear(self.ptr.as_ptr());
            }
        }
    }
}

/// non-null owned handle to a private MetaCall loader scope.
///
/// symbols loaded into a `Handle` stay isolated from the global scope. dropping a `Handle`
/// calls `metacall_clear` before the underlying [`MetaCall`](crate::MetaCall) runtime can shut
/// down. if another handle was populated into this handle via [`Handle::populate`], teardown is
/// automatically ordered so the source handle clears before its target. `!Send` and `!Sync`.
///
/// # Examples
///
/// ```compile_fail
/// fn assert_send<T: Send>() {}
/// assert_send::<metacall::Handle>();
/// ```
pub struct Handle {
    inner: Rc<HandleInner>,
}

impl Debug for Handle {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("Handle")
            .field("id", &self.id())
            .field("ptr", &self.inner.ptr)
            .finish()
    }
}

impl Handle {
    fn from_raw_with_runtime(
        ptr: *mut metacall_handle_t,
        tag: Option<Tag>,
        runtime: Option<Rc<RuntimeInner>>,
    ) -> Result<Self, LoadError> {
        NonNull::new(ptr)
            .map(|ptr| Self {
                inner: Rc::new(HandleInner {
                    ptr,
                    tag,
                    owned_children: RefCell::new(Vec::new()),
                    populated_targets: RefCell::new(Vec::new()),
                    cleared: Cell::new(false),
                    _runtime: runtime,
                }),
            })
            .ok_or(LoadError::NullHandle)
    }

    fn verify_register_tag(&self, tag: &Tag) -> Result<(), RegisterError> {
        if let Some(expected) = &self.inner.tag {
            if expected.as_str() != tag.as_str() {
                return Err(RegisterError::LoaderMismatch {
                    expected: expected.to_string(),
                    got: tag.to_string(),
                });
            }
        }
        Ok(())
    }

    /// returns the raw `metacall_handle_t` pointer without transferring ownership.
    pub fn as_raw(&self) -> *mut metacall_handle_t {
        self.inner.ptr.as_ptr()
    }

    /// returns the handle identifier reported by MetaCall, if available and valid UTF-8.
    pub fn id(&self) -> Option<&str> {
        // SAFETY: `self.inner.ptr` is a valid live MetaCall handle.
        let raw = unsafe { metacall_handle_id(self.inner.ptr.as_ptr()) };
        // SAFETY: `metacall_handle_id` returns a NUL-terminated string owned by the handle.
        unsafe { cstr_opt(raw) }.and_then(|s| s.to_str().ok())
    }

    /// exports all symbols in this handle as an owned `METACALL_MAP` [`Value`].
    pub fn export(&self) -> Result<Value, LoadError> {
        // SAFETY: `metacall_handle_export` allocates a fresh map owned by the caller.
        let raw = unsafe { metacall_handle_export(self.inner.ptr.as_ptr()) };
        Value::from_raw_with_runtime(raw, self.inner._runtime.clone())
            .ok_or(LoadError::HandleExport)
    }

    /// returns `true` if this handle exports a function named `name`.
    pub fn has_function(&self, name: &str) -> bool {
        with_cstr(name, |c_name| {
            // SAFETY: `self.inner.ptr` is live and `c_name` is NUL-terminated.
            unsafe { !metacall_handle_function(self.inner.ptr.as_ptr(), c_name).is_null() }
        })
        .unwrap_or(false)
    }

    /// looks up a function exported by this handle.
    ///
    /// the returned [`Function`] keeps this handle's backing loader scope alive until dropped.
    pub fn function(&self, name: &str) -> Result<Function, Error> {
        let raw_fn = with_cstr(name, |c_name| unsafe {
            metacall_handle_function(self.inner.ptr.as_ptr(), c_name)
        })?;
        if raw_fn.is_null() {
            return Err(CallError::NotFound {
                name: name.to_owned(),
            }
            .into());
        }
        // SAFETY: increments function refcount so the returned `Value` owns a balanced reference.
        let raw_val = unsafe { metacall_value_create_function(raw_fn) };
        let val = Value::from_raw_with_runtime(raw_val, self.inner._runtime.clone())
            .ok_or(ConversionError::AllocationFailed)?;
        Ok(Function::from_checked_value_with_handle(
            val,
            Rc::clone(&self.inner),
        ))
    }

    /// looks up a class exported by this handle.
    ///
    /// the returned [`Class`] keeps this handle's backing loader scope alive until dropped.
    pub fn class(&self, name: &str) -> Result<Class, Error> {
        let raw_cls = with_cstr(name, |c_name| unsafe {
            metacall_handle_class(self.inner.ptr.as_ptr(), c_name)
        })?;
        if raw_cls.is_null() {
            return Err(CallError::NotFound {
                name: name.to_owned(),
            }
            .into());
        }
        // SAFETY: increments class refcount so the returned `Value` owns a balanced reference.
        let raw_val = unsafe { metacall_value_create_class(raw_cls) };
        let val = Value::from_raw_with_runtime(raw_val, self.inner._runtime.clone())
            .ok_or(ConversionError::AllocationFailed)?;
        Ok(Class::from_checked_value_with_handle(
            val,
            Rc::clone(&self.inner),
        ))
    }

    /// looks up a generic template exported by this handle (`metacall_handle_template`).
    ///
    /// the returned [`Template`] keeps this handle's backing loader scope alive until dropped.
    pub fn template(&self, name: &str) -> Result<Template, Error> {
        lookup_handle_template(
            self.inner.ptr.as_ptr(),
            Rc::clone(&self.inner),
            name,
            self.inner._runtime.clone(),
        )
    }

    /// calls a function in this handle and converts its return value to `R`.
    pub fn call<R: FromValueOwned>(&self, name: &str, args: impl IntoArgs) -> Result<R, Error> {
        call_handle_typed(
            self.inner.ptr.as_ptr(),
            name,
            args,
            self.inner._runtime.clone(),
        )
    }

    /// calls a function in this handle and returns the raw MetaCall [`Value`].
    pub fn call_raw(&self, name: &str, args: impl IntoArgs) -> Result<Value, Error> {
        call_handle_raw(
            self.inner.ptr.as_ptr(),
            name,
            args,
            self.inner._runtime.clone(),
        )
    }

    /// invokes an async function in this handle in one `metacallfv_await_s` call, returning a
    /// `Send` [`MetaCallFuture`] decoding into `T`.
    pub fn call_async<T>(&self, name: &str, args: impl IntoArgs) -> Result<MetaCallFuture<T>, Error>
    where
        T: for<'a> FromValue<'a> + Send + 'static,
    {
        let counter = self
            .inner
            ._runtime
            .as_ref()
            .map(|rt| rt.live_send_futures());
        call_handle_async_typed(self.inner.ptr.as_ptr(), name, args, counter)
    }

    /// invokes an async function in this handle in one `metacallfv_await_s` call, returning a
    /// `!Send` [`LocalFuture`] supporting any [`FromValueOwned`] return type.
    pub fn call_async_local<R: FromValueOwned>(
        &self,
        name: &str,
        args: impl IntoArgs,
    ) -> Result<LocalFuture<R>, Error> {
        call_handle_async_local(
            self.inner.ptr.as_ptr(),
            name,
            args,
            self.inner._runtime.clone(),
        )
    }

    /// registers a typed Rust closure (`0..=16` args) into this handle's scope via
    /// `metacall_register_loaderv`.
    ///
    /// `tag` must match the loader that owns this handle; passing a mismatched tag fails with
    /// [`RegisterError::LoaderMismatch`] before touching any loader plugin.
    ///
    /// note: MetaCall C does not expose a per-closure destructor, so registered closures remain
    /// owned by the runtime until `metacall_destroy()` (even after `Handle::clear()`). avoid
    /// calling this in an unbounded loop.
    pub fn register<F, Args, Marker>(&self, tag: Tag, name: &str, func: F) -> Result<(), Error>
    where
        F: RegisterFn<Args, Marker>,
        Args: 'static,
        Marker: 'static,
    {
        self.verify_register_tag(&tag)?;
        let rt = self
            .inner
            ._runtime
            .as_ref()
            .ok_or(RegisterError::NotInitialized)?;
        register_in_handle(rt, &tag, self.inner.ptr.as_ptr(), name, func)
    }

    /// registers a dynamic-arity Rust closure receiving `&[ValueRef<'_>]` into this handle's scope.
    ///
    /// registered closures stay owned by the runtime until `metacall_destroy()`.
    pub fn register_raw<F, R, M>(&self, tag: Tag, name: &str, func: F) -> Result<(), Error>
    where
        F: Fn(&[ValueRef<'_>]) -> R + Send + Sync + 'static,
        R: IntoCallbackReturn<M> + 'static,
        M: 'static,
    {
        self.verify_register_tag(&tag)?;
        let rt = self
            .inner
            ._runtime
            .as_ref()
            .ok_or(RegisterError::NotInitialized)?;
        register_in_handle_raw(rt, &tag, self.inner.ptr.as_ptr(), name, func)
    }

    /// starts loading additional scripts, buffers, or packages into this existing handle.
    pub fn load(&mut self, tag: Tag) -> LoadBuilder<'_, IntoHandleScope<'_>> {
        let runtime = self.inner._runtime.clone();
        LoadBuilder {
            tag,
            options: None,
            scope: IntoHandleScope { handle: self },
            runtime: Ok(runtime),
            _marker: std::marker::PhantomData,
        }
    }

    /// merges symbols from `src` into `self` (`metacall_handle_populate`).
    ///
    /// rejects self-population and cycles so handle teardown order remains acyclic and sound.
    pub fn populate(&mut self, src: &Handle) -> Result<(), LoadError> {
        if Rc::ptr_eq(&self.inner, &src.inner) || self.inner.reaches(&src.inner) {
            return Err(LoadError::HandlePopulate);
        }

        // SAFETY: both handles are valid, live, and distinct.
        let status =
            unsafe { metacall_handle_populate(self.inner.ptr.as_ptr(), src.inner.ptr.as_ptr()) };
        if status == 0 {
            src.inner
                .populated_targets
                .borrow_mut()
                .push(Rc::clone(&self.inner));
            Ok(())
        } else {
            Err(LoadError::HandlePopulate)
        }
    }

    /// explicitly clears and unloads this handle, returning any C error instead of ignoring it.
    ///
    /// if another live handle was populated into `self` or an extracted
    /// [`Function`]/[`Class`]/[`Object`]/[`Template`] from `self` is still alive, returns
    /// `Err((Some(self), LoadError::HandleInUse))` without clearing so the caller retains the live
    /// handle. if `metacall_clear` itself returns non-zero after freeing the C handle, returns
    /// `Err((None, LoadError::HandleClear))`.
    pub fn clear(self) -> Result<(), (Option<Self>, LoadError)> {
        let inner = match Rc::try_unwrap(self.inner) {
            Ok(inner) => inner,
            Err(inner) => return Err((Some(Self { inner }), LoadError::HandleInUse)),
        };
        // clear tracked `handle.load(...)` child handles first while `inner.ptr` is still valid.
        inner.clear_children_lifo();
        // SAFETY: `inner` has no remaining references, so clearing `inner.ptr` cannot dangle
        // any source handle's `populated_handles` list or extracted function/class handle.
        let status = unsafe { metacall_clear(inner.ptr.as_ptr()) };
        inner.cleared.set(true);
        drop(inner);

        if status == 0 {
            Ok(())
        } else {
            Err((None, LoadError::HandleClear))
        }
    }
}

// ---------------------------------------------------------------------------
// Typestate LoadBuilder
// ---------------------------------------------------------------------------

/// marker scope: loads symbols into the global MetaCall scope (returns `Result<(), LoadError>`).
#[derive(Debug)]
pub struct GlobalScope;

/// marker scope: loads symbols into a fresh isolated [`Handle`] (returns `Result<Handle, LoadError>`).
#[derive(Debug)]
pub struct ScopedScope;

/// marker scope: loads additional symbols into an existing `&mut Handle` (returns `Result<(), LoadError>`).
#[derive(Debug)]
pub struct IntoHandleScope<'h> {
    handle: &'h mut Handle,
}

mod sealed {
    pub trait LoadScope {
        type Output;
    }

    impl LoadScope for super::GlobalScope {
        type Output = ();
    }

    impl LoadScope for super::ScopedScope {
        type Output = super::Handle;
    }

    impl LoadScope for super::IntoHandleScope<'_> {
        type Output = ();
    }
}

/// typestate builder for loading files, memory buffers, or packages into MetaCall.
///
/// ```no_run
/// use metacall::{MetaCall, Tag};
///
/// let mc = MetaCall::init()?;
/// // global scope
/// mc.load(Tag::NodeJS).memory("module.exports = { a: () => 1 };")?;
/// // private handle
/// let mut h = mc.load(Tag::NodeJS).scoped().memory("module.exports = { b: () => 2 };")?;
/// // append into existing handle
/// h.load(Tag::NodeJS).memory("module.exports = { c: () => 3 };")?;
/// # Ok::<(), metacall::Error>(())
/// ```
pub struct LoadBuilder<'a, S: sealed::LoadScope> {
    tag: Tag,
    options: Option<Result<Value, ConversionError>>,
    scope: S,
    runtime: Result<Option<Rc<RuntimeInner>>, LoadError>,
    // keeps borrow lifetime available for `IntoHandleScope<'h>` and `&MetaCall`.
    _marker: std::marker::PhantomData<&'a ()>,
}

impl<S: sealed::LoadScope + Debug> Debug for LoadBuilder<'_, S> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("LoadBuilder")
            .field("tag", &self.tag)
            .field("has_options", &self.options.is_some())
            .field("scope", &self.scope)
            .field("initialized", &self.runtime.is_ok())
            .finish()
    }
}

// manual constructor without exposing `_marker`.
impl<'a> LoadBuilder<'a, GlobalScope> {
    pub(crate) fn new(tag: Tag, runtime: Option<Rc<RuntimeInner>>) -> Self {
        Self {
            tag,
            options: None,
            scope: GlobalScope,
            runtime: Ok(runtime),
            _marker: std::marker::PhantomData,
        }
    }

    pub(crate) fn ambient(tag: Tag) -> LoadBuilder<'static, GlobalScope> {
        let runtime = require_initialized_runtime().map_err(|()| LoadError::NotInitialized);
        LoadBuilder {
            tag,
            options: None,
            scope: GlobalScope,
            runtime,
            _marker: std::marker::PhantomData,
        }
    }

    /// loads into a new private [`Handle`] instead of the global scope.
    pub fn scoped(self) -> LoadBuilder<'a, ScopedScope> {
        LoadBuilder {
            tag: self.tag,
            options: self.options,
            scope: ScopedScope,
            runtime: self.runtime,
            _marker: std::marker::PhantomData,
        }
    }

    /// loads into an existing [`Handle`], merging exported symbols into it.
    pub fn into<'h>(self, handle: &'h mut Handle) -> LoadBuilder<'h, IntoHandleScope<'h>> {
        LoadBuilder {
            tag: self.tag,
            options: self.options,
            scope: IntoHandleScope { handle },
            runtime: self.runtime,
            _marker: std::marker::PhantomData,
        }
    }
}

impl<S: sealed::LoadScope> LoadBuilder<'_, S> {
    /// attaches loader-specific options (`metacall_load_from_*_ex` `data` parameter).
    ///
    /// MetaCall borrows `data` for the duration of the load call; Rust drops it immediately after.
    pub fn options(mut self, data: impl IntoValue) -> Self {
        // skip C value allocation if the builder is already known to be uninitialized so the
        // terminal load call reports `LoadError::NotInitialized` cleanly.
        if self.runtime.is_ok() {
            self.options = Some(data.into_value());
        }
        self
    }

    fn resolve_options(
        options: Option<Result<Value, ConversionError>>,
    ) -> Result<(Option<Value>, *mut metacall_sys::metacall_value_t), LoadError> {
        match options {
            None => Ok((None, ptr::null_mut())),
            Some(Ok(val)) => {
                let ptr = val.as_raw();
                Ok((Some(val), ptr))
            }
            Some(Err(err)) => Err(LoadError::InvalidOptions(err)),
        }
    }
}

fn path_to_cstring(path: &Path) -> Result<CString, LoadError> {
    let s = path
        .to_str()
        .ok_or_else(|| LoadError::InvalidPath(path.to_path_buf()))?;
    CString::new(s).map_err(|_| LoadError::NulByte)
}

fn load_files_raw(
    tag: &Tag,
    paths: Vec<PathBuf>,
    handle_out: *mut *mut metacall_handle_t,
    data: *mut metacall_sys::metacall_value_t,
) -> Result<(), LoadError> {
    if paths.is_empty() {
        return Err(LoadError::EmptyPaths);
    }

    let c_tag = tag.as_cstr().map_err(|_| LoadError::NulByte)?;
    // keep every `CString` alive across the FFI call.
    // intentionally skip `Path::exists()`: MetaCall resolves relative names via
    // `LOADER_SCRIPT_PATH` / `execution_path`, and `mock_loader` uses virtual names like `empty.mock`.
    let mut c_paths = Vec::with_capacity(paths.len());
    for path in &paths {
        c_paths.push(path_to_cstring(path)?);
    }
    let mut ptrs: Vec<*const c_char> = c_paths.iter().map(|p| p.as_ptr()).collect();

    // SAFETY: `c_tag`, `ptrs`, and each `c_paths[i]` stay alive across the call; `data` is
    // borrowed by C for the call duration.
    let status = unsafe {
        metacall_load_from_file_ex(
            c_tag.as_ptr(),
            ptrs.as_mut_ptr(),
            ptrs.len(),
            handle_out,
            data,
        )
    };
    if status == 0 {
        Ok(())
    } else {
        Err(LoadError::FromFile {
            tag: tag.to_string(),
            paths,
        })
    }
}

fn load_memory_raw(
    tag: &Tag,
    source: &str,
    handle_out: *mut *mut metacall_handle_t,
    data: *mut metacall_sys::metacall_value_t,
) -> Result<(), LoadError> {
    let c_tag = tag.as_cstr().map_err(|_| LoadError::NulByte)?;
    let c_src = CString::new(source).map_err(|_| LoadError::NulByte)?;
    // `size` must include the trailing NUL byte: `loader_impl_load_from_memory` rejects `size == 0`,
    // hashes `buffer` as a C string, and `node_loader` passes `size - 1` to `napi_create_string_utf8`.
    let size = c_src.as_bytes_with_nul().len();

    // SAFETY: `c_tag` and `c_src` stay alive across the call; `data` is borrowed by C.
    let status = unsafe {
        metacall_load_from_memory_ex(c_tag.as_ptr(), c_src.as_ptr(), size, handle_out, data)
    };
    if status == 0 {
        Ok(())
    } else {
        Err(LoadError::FromMemory {
            tag: tag.to_string(),
        })
    }
}

fn load_package_raw(
    tag: &Tag,
    path: &Path,
    handle_out: *mut *mut metacall_handle_t,
    data: *mut metacall_sys::metacall_value_t,
) -> Result<(), LoadError> {
    let c_tag = tag.as_cstr().map_err(|_| LoadError::NulByte)?;
    let c_path = path_to_cstring(path)?;

    // SAFETY: `c_tag` and `c_path` stay alive across the call; `data` is borrowed by C.
    let status =
        unsafe { metacall_load_from_package_ex(c_tag.as_ptr(), c_path.as_ptr(), handle_out, data) };
    if status == 0 {
        Ok(())
    } else {
        Err(LoadError::FromPackage {
            tag: tag.to_string(),
            path: path.to_path_buf(),
        })
    }
}

impl LoadBuilder<'_, GlobalScope> {
    /// loads a single file into the global scope.
    pub fn file(self, path: impl AsRef<Path>) -> Result<(), LoadError> {
        self.files([path])
    }

    /// loads one or more files into the global scope.
    pub fn files(self, paths: impl IntoIterator<Item = impl AsRef<Path>>) -> Result<(), LoadError> {
        let _runtime = self.runtime?;
        let (_opt_owner, data_ptr) = Self::resolve_options(self.options)?;
        let paths: Vec<PathBuf> = paths
            .into_iter()
            .map(|p| p.as_ref().to_path_buf())
            .collect();
        load_files_raw(&self.tag, paths, ptr::null_mut(), data_ptr)
    }

    /// loads a script string from memory into the global scope.
    pub fn memory(self, source: impl AsRef<str>) -> Result<(), LoadError> {
        let _runtime = self.runtime?;
        let (_opt_owner, data_ptr) = Self::resolve_options(self.options)?;
        load_memory_raw(&self.tag, source.as_ref(), ptr::null_mut(), data_ptr)
    }

    /// loads a compiled package into the global scope.
    pub fn package(self, path: impl AsRef<Path>) -> Result<(), LoadError> {
        let _runtime = self.runtime?;
        let (_opt_owner, data_ptr) = Self::resolve_options(self.options)?;
        load_package_raw(&self.tag, path.as_ref(), ptr::null_mut(), data_ptr)
    }
}

impl LoadBuilder<'_, ScopedScope> {
    /// loads a single file into a new private [`Handle`].
    pub fn file(self, path: impl AsRef<Path>) -> Result<Handle, LoadError> {
        self.files([path])
    }

    /// loads one or more files into a new private [`Handle`].
    pub fn files(
        self,
        paths: impl IntoIterator<Item = impl AsRef<Path>>,
    ) -> Result<Handle, LoadError> {
        let runtime = self.runtime?;
        let (_opt_owner, data_ptr) = Self::resolve_options(self.options)?;
        let paths: Vec<PathBuf> = paths
            .into_iter()
            .map(|p| p.as_ref().to_path_buf())
            .collect();
        let mut raw_handle: *mut metacall_handle_t = ptr::null_mut();
        load_files_raw(&self.tag, paths, &mut raw_handle, data_ptr)?;
        Handle::from_raw_with_runtime(raw_handle, Some(self.tag), runtime)
    }

    /// loads a script string from memory into a new private [`Handle`].
    pub fn memory(self, source: impl AsRef<str>) -> Result<Handle, LoadError> {
        let runtime = self.runtime?;
        let (_opt_owner, data_ptr) = Self::resolve_options(self.options)?;
        let mut raw_handle: *mut metacall_handle_t = ptr::null_mut();
        load_memory_raw(&self.tag, source.as_ref(), &mut raw_handle, data_ptr)?;
        Handle::from_raw_with_runtime(raw_handle, Some(self.tag), runtime)
    }

    /// loads a compiled package into a new private [`Handle`].
    pub fn package(self, path: impl AsRef<Path>) -> Result<Handle, LoadError> {
        let runtime = self.runtime?;
        let (_opt_owner, data_ptr) = Self::resolve_options(self.options)?;
        let mut raw_handle: *mut metacall_handle_t = ptr::null_mut();
        load_package_raw(&self.tag, path.as_ref(), &mut raw_handle, data_ptr)?;
        Handle::from_raw_with_runtime(raw_handle, Some(self.tag), runtime)
    }
}

fn attach_child_handle(
    parent: &mut Handle,
    raw_child: *mut metacall_handle_t,
) -> Result<(), LoadError> {
    let child_ptr = NonNull::new(raw_child).ok_or(LoadError::NullHandle)?;
    let child = OwnedChildHandle(child_ptr);
    // SAFETY: both handles are valid and distinct; if `populate` fails, `child` drops immediately
    // and calls `metacall_clear(child_ptr)`.
    let status = unsafe { metacall_handle_populate(parent.inner.ptr.as_ptr(), child.0.as_ptr()) };
    if status != 0 {
        return Err(LoadError::HandlePopulate);
    }
    parent.inner.owned_children.borrow_mut().push(child);
    Ok(())
}

impl LoadBuilder<'_, IntoHandleScope<'_>> {
    /// loads a single file into the target [`Handle`].
    pub fn file(self, path: impl AsRef<Path>) -> Result<(), LoadError> {
        self.files([path])
    }

    /// loads one or more files into the target [`Handle`].
    pub fn files(self, paths: impl IntoIterator<Item = impl AsRef<Path>>) -> Result<(), LoadError> {
        let _runtime = self.runtime?;
        let (_opt_owner, data_ptr) = Self::resolve_options(self.options)?;
        let paths: Vec<PathBuf> = paths
            .into_iter()
            .map(|p| p.as_ref().to_path_buf())
            .collect();
        // load into a tracked child handle and populate into the parent so C registers the child
        // in `handle_impl_init_order` and `Handle` cleans it up deterministically before parent.
        let mut raw_child: *mut metacall_handle_t = ptr::null_mut();
        load_files_raw(&self.tag, paths, &mut raw_child, data_ptr)?;
        attach_child_handle(self.scope.handle, raw_child)
    }

    /// loads a script string from memory into the target [`Handle`].
    pub fn memory(self, source: impl AsRef<str>) -> Result<(), LoadError> {
        let _runtime = self.runtime?;
        let (_opt_owner, data_ptr) = Self::resolve_options(self.options)?;
        let mut raw_child: *mut metacall_handle_t = ptr::null_mut();
        load_memory_raw(&self.tag, source.as_ref(), &mut raw_child, data_ptr)?;
        attach_child_handle(self.scope.handle, raw_child)
    }

    /// loads a compiled package into the target [`Handle`].
    pub fn package(self, path: impl AsRef<Path>) -> Result<(), LoadError> {
        let _runtime = self.runtime?;
        let (_opt_owner, data_ptr) = Self::resolve_options(self.options)?;
        let mut raw_child: *mut metacall_handle_t = ptr::null_mut();
        load_package_raw(&self.tag, path.as_ref(), &mut raw_child, data_ptr)?;
        attach_child_handle(self.scope.handle, raw_child)
    }
}

// ---------------------------------------------------------------------------
// Execution path and configuration loaders
// ---------------------------------------------------------------------------

pub(crate) fn set_execution_path(tag: Tag, path: &Path) -> Result<(), LoadError> {
    let c_tag = tag.as_cstr().map_err(|_| LoadError::NulByte)?;
    let c_path = path_to_cstring(path)?;
    // SAFETY: `c_tag` and `c_path` are NUL-terminated.
    let status = unsafe { metacall_execution_path(c_tag.as_ptr(), c_path.as_ptr()) };
    if status == 0 {
        Ok(())
    } else {
        Err(LoadError::ExecutionPath {
            tag: tag.to_string(),
            path: path.to_path_buf(),
        })
    }
}

pub(crate) fn load_configuration_global(path: &Path) -> Result<(), LoadError> {
    let c_path = path_to_cstring(path)?;
    let allocator = Allocator::new().map_err(|_| LoadError::AllocatorFailed)?;
    // SAFETY: `c_path` is NUL-terminated and `allocator` is live for the call.
    let status = unsafe {
        metacall_load_from_configuration(c_path.as_ptr(), ptr::null_mut(), allocator.as_raw())
    };
    if status == 0 {
        Ok(())
    } else {
        Err(LoadError::FromConfiguration {
            path: path.to_path_buf(),
        })
    }
}

pub(crate) fn load_configuration_scoped_opt(
    path: &Path,
    runtime: Option<Rc<RuntimeInner>>,
) -> Result<Handle, LoadError> {
    let c_path = path_to_cstring(path)?;
    let allocator = Allocator::new().map_err(|_| LoadError::AllocatorFailed)?;
    let mut raw_handle: *mut metacall_handle_t = ptr::null_mut();
    // SAFETY: `c_path` is NUL-terminated and `allocator` is live for the call.
    let status = unsafe {
        metacall_load_from_configuration(c_path.as_ptr(), &mut raw_handle, allocator.as_raw())
    };
    if status != 0 {
        return Err(LoadError::FromConfiguration {
            path: path.to_path_buf(),
        });
    }
    Handle::from_raw_with_runtime(raw_handle, None, runtime)
}

pub(crate) fn load_configuration_scoped(
    path: &Path,
    runtime: Rc<RuntimeInner>,
) -> Result<Handle, LoadError> {
    load_configuration_scoped_opt(path, Some(runtime))
}

/// ambient loader builder that reports `LoadError::NotInitialized` on terminal load if MetaCall
/// is not initialized.
pub(crate) fn ambient_load(tag: Tag) -> LoadBuilder<'static, GlobalScope> {
    LoadBuilder::ambient(tag)
}
