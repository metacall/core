use crate::{
    bindings::{
        metacall_clear, metacall_execution_path, metacall_handle_function, metacall_handle_t,
        metacall_load_from_file, metacall_load_from_memory,
    },
    error::{MetaCallError, MetaCallLoaderError},
};
use std::{
    ffi::{c_char, CString},
    fmt,
    path::{Path, PathBuf},
    ptr::null_mut,
};

#[derive(Debug, Clone, Copy)]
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
}

impl Tag {
    /// Returns the matching tag for a given file extension, or `None` if unsupported.
    pub fn from_extension(ext: &str) -> Option<Self> {
        match ext {
            "c" => Some(Tag::C),
            "cob" | "cbl" | "cpy" => Some(Tag::Cobol),
            "cr" => Some(Tag::Crystal),
            "cs" | "vb" => Some(Tag::CSharp),
            "dart" => Some(Tag::Dart),
            "java" => Some(Tag::Java),
            "jl" => Some(Tag::Julia),
            "js" | "mjs" | "cjs" | "node" => Some(Tag::NodeJS),
            "jsm" => Some(Tag::JSM),
            "lua" => Some(Tag::Lua),
            "mock" => Some(Tag::Mock),
            "py" => Some(Tag::Python),
            "rb" => Some(Tag::Ruby),
            "rs" => Some(Tag::Rust),
            "ts" | "jsx" | "tsx" => Some(Tag::TypeScript),
            "wat" | "wasm" => Some(Tag::Wasm),
            _ => None,
        }
    }

    /// Returns the matching tag for a package extension (compiled artifacts like .dll, .rlib).
    pub fn from_package_extension(ext: &str) -> Option<Self> {
        match ext {
            "dll" => Some(Tag::CSharp),
            "wasm" => Some(Tag::Wasm),
            "rlib" => Some(Tag::Rust),
            _ => None,
        }
    }
}

impl fmt::Display for Tag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Tag::C => write!(f, "c"),
            Tag::Cobol => write!(f, "cob"),
            Tag::Crystal => write!(f, "cr"),
            Tag::CSharp => write!(f, "cs"),
            Tag::Dart => write!(f, "dart"),
            Tag::Deno => write!(f, "deno"),
            Tag::Extension => write!(f, "ext"),
            Tag::File => write!(f, "file"),
            Tag::Java => write!(f, "java"),
            Tag::Julia => write!(f, "jl"),
            Tag::JavaScript => write!(f, "js"),
            Tag::JSM => write!(f, "jsm"),
            Tag::Kind => write!(f, "kind"),
            Tag::LLVM => write!(f, "llvm"),
            Tag::Lua => write!(f, "lua"),
            Tag::Mock => write!(f, "mock"),
            Tag::NodeJS => write!(f, "node"),
            Tag::Python => write!(f, "py"),
            Tag::Ruby => write!(f, "rb"),
            Tag::RPC => write!(f, "rpc"),
            Tag::Rust => write!(f, "rs"),
            Tag::TypeScript => write!(f, "ts"),
            Tag::Wasm => write!(f, "wasm"),
        }
    }
}

/// A MetaCall Handle is basically a C Pointer, One can pass it to when loading a script
/// (pass it to [[from_single_file]] for example) to keep the script in a local scope related to
/// this specific [[Handle]]
/// [[Handle]] implements Send + Sync traits because we are sure 100% and guarantee developers that
/// it is thread-safe. The Handle is a read-only pointer so there is no problem here.
pub struct Handle(*mut metacall_handle_t);

unsafe impl Send for Handle {}
unsafe impl Sync for Handle {}

impl Handle {
    pub fn new() -> Self {
        Self(null_mut())
    }

    /// Returns the raw handle, null if nothing has been loaded into it.
    pub fn as_raw(&self) -> *mut metacall_handle_t {
        self.0
    }

    /// Returns `true` if this handle exports a callable function named `name`.
    ///
    /// A null handle (the state of [`Handle::new`] before a script is loaded
    /// into it) never exports anything and returns `Ok(false)`.
    pub fn has_function(&self, name: impl ToString) -> Result<bool, MetaCallError> {
        if self.0.is_null() {
            return Ok(false);
        }

        let c_name = CString::new(name.to_string())?;

        // SAFETY: `self.0` is non-null and was populated by `metacall_load_*`,
        // so the C API validates it as a handle; `c_name` is NUL-terminated.
        // `metacall_handle_function` only reads the handle's symbol table.
        let function = unsafe { metacall_handle_function(self.0, c_name.as_ptr()) };

        Ok(!function.is_null())
    }
}

impl Default for Handle {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // Nothing has been loaded into the handle
        if self.0.is_null() {
            return;
        }

        let result = unsafe { metacall_clear(self.0) };

        if result != 0 {
            // Log or handle the error as needed
            eprintln!("Error during cleanup, metacall_clear returned: {}", result);
        }
    }
}

/// Loads a file from a single file. Usage example: ...
/// ```
/// // A Nodejs path
/// metacall::load::from_single_file(metacall::load::Tag::NodeJS, "index.js", None).unwrap();
/// ```
pub fn from_single_file(
    tag: Tag,
    path: impl AsRef<Path>,
    handle: Option<&mut Handle>,
) -> Result<(), MetaCallLoaderError> {
    from_file(tag, [path], handle)
}

/// Loads a path from file. Usage example: ...
/// ```
/// // A Nodejs script
/// metacall::load::from_file(metacall::load::Tag::NodeJS, ["index.js", "main.js"], None).unwrap();
/// ```
pub fn from_file(
    tag: Tag,
    paths: impl IntoIterator<Item = impl AsRef<Path>>,
    handle: Option<&mut Handle>,
) -> Result<(), MetaCallLoaderError> {
    let c_tag = CString::new(tag.to_string())?;

    // The strings must outlive the call to metacall_load_from_file, so keep them all alive
    // instead of reusing a single CString, which would free the previous path in each iteration
    let mut c_paths: Vec<CString> = Vec::new();
    for path in paths.into_iter() {
        let path_as_pathbuf = PathBuf::from(path.as_ref());

        if !path_as_pathbuf.exists() {
            return Err(MetaCallLoaderError::FileNotFound(path_as_pathbuf));
        }
        if !path_as_pathbuf.is_file() {
            return Err(MetaCallLoaderError::NotAFileOrPermissionDenied(
                path_as_pathbuf,
            ));
        }

        let Some(path_as_str) = path_as_pathbuf.to_str() else {
            return Err(MetaCallLoaderError::InvalidPath(path_as_pathbuf));
        };

        c_paths.push(CString::new(path_as_str)?);
    }

    let mut new_paths: Vec<*const c_char> = c_paths.iter().map(|path| path.as_ptr()).collect();

    let handle_ref = match handle {
        Some(handle_ptr) => &mut handle_ptr.0,
        None => null_mut(),
    };

    if unsafe {
        metacall_load_from_file(
            c_tag.as_ptr(),
            new_paths.as_mut_ptr(),
            new_paths.len(),
            handle_ref,
        )
    } != 0
    {
        return Err(MetaCallLoaderError::FromFileFailure);
    }

    Ok(())
}

/// Loads a script from memory. Usage example: ...
/// ```
/// let script = "function greet() { return 'hi there!' }; module.exports = { greet };";
///
/// // A Nodejs script
/// metacall::load::from_memory(metacall::load::Tag::NodeJS, script, None).unwrap();
/// ```
pub fn from_memory(
    tag: Tag,
    script: impl ToString,
    handle: Option<&mut Handle>,
) -> Result<(), MetaCallLoaderError> {
    let script = script.to_string();
    let c_tag = CString::new(tag.to_string())?;
    let c_script = CString::new(script.as_str())?;

    let handle_ref = match handle {
        Some(handle_ptr) => &mut handle_ptr.0,
        None => null_mut(),
    };

    if unsafe {
        metacall_load_from_memory(
            c_tag.as_ptr(),
            c_script.as_ptr(),
            script.len() + 1,
            handle_ref,
        )
    } != 0
    {
        return Err(MetaCallLoaderError::FromMemoryFailure);
    }

    Ok(())
}

/// Sets the execution path for the given loader tag.
pub fn execution_path(tag: Tag, path: impl AsRef<Path>) -> Result<(), MetaCallLoaderError> {
    let c_tag = CString::new(tag.to_string())?;
    let path = path.as_ref();
    let Some(path_as_str) = path.to_str() else {
        return Err(MetaCallLoaderError::InvalidPath(path.to_path_buf()));
    };
    let c_path = CString::new(path_as_str)?;

    if unsafe { metacall_execution_path(c_tag.as_ptr(), c_path.as_ptr()) } != 0 {
        return Err(MetaCallLoaderError::ExecutionPathFailure);
    }

    Ok(())
}
