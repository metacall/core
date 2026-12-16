#![feature(rustc_private)]
#![feature(box_patterns)]
extern crate rustc_ast;
extern crate rustc_ast_pretty;
extern crate rustc_attr_parsing;
extern crate rustc_driver;
extern crate rustc_error_codes;
extern crate rustc_errors;
extern crate rustc_feature;
extern crate rustc_hashes;
extern crate rustc_hir;
extern crate rustc_infer;
extern crate rustc_interface;
extern crate rustc_middle;
extern crate rustc_session;
extern crate rustc_span;
extern crate rustc_trait_selection;

use rustc_driver::diagnostics_registry;
use rustc_driver::Compilation;
use rustc_driver::DEFAULT_LOCALE_RESOURCES;
use rustc_errors::emitter::stderr_destination;
use rustc_errors::translation::Translator;
use rustc_errors::DiagCtxt;

use rustc_hir::def::DefKind;
use rustc_hir::def_id::{CrateNum, DefId, LOCAL_CRATE};
use rustc_infer::infer::TyCtxtInferExt;
use rustc_interface::create_and_enter_global_ctxt;
use rustc_interface::interface;
use rustc_interface::passes;
use rustc_interface::Linker;
use rustc_interface::{interface::Compiler, Config};
use rustc_middle::ty::AssocKind;
use rustc_middle::ty::{
    GenericArgKind, GenericArgs, GenericArgsRef, Ty, TyCtxt, TyKind, TypeVisitableExt, TypingMode,
};
use rustc_session::config::OutFileName;
use rustc_session::config::{self, CrateType, ExternEntry, ExternLocation, Externs, Input};
use rustc_session::search_paths::PathKind;
use rustc_session::search_paths::SearchPath;
use rustc_session::utils::CanonicalizedPath;
use rustc_trait_selection::traits::type_known_to_meet_bound_modulo_regions;
use std::io::Write;
use std::iter::{self, FromIterator};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fmt,
    path::{Path, PathBuf},
    sync,
};

use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_int};

pub mod file;
pub mod memory;
mod middle;
pub mod package;
pub(crate) mod registrator;
pub mod wrapper;
use wrapper::generate_wrapper;
pub mod api;
pub enum RegistrationError {
    CompilationError(String),
    DynlinkError(String),
}

/// Argument of a template in the load data, a type in Rust syntax (i.e: i64 or Inner), the
/// instantiation of a class template of the crate (i.e: { "Inner": [ "i64", "i64" ] }) or a
/// constant with the MetaCall type of its value (i.e: 4 as a long)
#[derive(Clone, Debug, PartialEq)]
pub enum TemplateArgument {
    Type(String),
    Template {
        name: String,
        args: Vec<TemplateArgument>,
    },
    Const {
        id: c_int,
        value: i64,
    },
}

/// The argument in Rust syntax (i.e: Inner<i64, i64>)
impl fmt::Display for TemplateArgument {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TemplateArgument::Type(name) => write!(f, "{}", name),
            TemplateArgument::Template { name, args } => {
                let args = args.iter().map(ToString::to_string).collect::<Vec<_>>();

                write!(f, "{}<{}>", name, args.join(", "))
            }
            TemplateArgument::Const { value, .. } => write!(f, "{}", value),
        }
    }
}

/// Value of a constant argument of a template (i.e: the 4 of Buffer<4>)
#[derive(Clone, Debug, PartialEq)]
pub enum ConstValue {
    Bool(bool),
    Char(u32),
    Int(i128),
}

impl ConstValue {
    /// Constant of a parameter of type @ty from the number of a MetaCall value (i.e: the char of
    /// the code point 97 is 'a')
    pub fn new(ty: &FunctionType, number: i64) -> ConstValue {
        match ty {
            FunctionType::bool => ConstValue::Bool(number != 0),
            FunctionType::char => ConstValue::Char(number as u32),
            _ => ConstValue::Int(i128::from(number)),
        }
    }

    /// Number of the MetaCall value of the constant (i.e: the code point of a char)
    pub fn number(&self) -> i64 {
        match self {
            ConstValue::Bool(value) => i64::from(*value),
            ConstValue::Char(value) => i64::from(*value),
            ConstValue::Int(value) => *value as i64,
        }
    }
}

/// The constant in Rust syntax, which is a valid argument without braces (i.e: Buffer<-1>), the
/// invalid chars are escaped so the compiler rejects them (i.e: '\u{d800}')
impl fmt::Display for ConstValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConstValue::Bool(value) => write!(f, "{}", value),
            ConstValue::Int(value) => write!(f, "{}", value),
            ConstValue::Char(value) => match char::from_u32(*value) {
                Some(c) => write!(f, "{:?}", c),
                None => write!(f, "'\\u{{{:x}}}'", value),
            },
        }
    }
}

/// Instantiation of a template requested in the load data (i.e: { "Recursive": [ "i32", { "Inner":
/// [ "i64", "i64" ] } ] }), the nested instantiations are instantiated before (see expand_instantiation)
#[derive(Clone, Debug, PartialEq)]
pub struct TemplateInstantiation {
    pub template: String,
    pub types: Vec<TemplateArgument>,
}

struct SourceInput(config::Input);

impl Clone for SourceInput {
    fn clone(&self) -> Self {
        match &self.0 {
            config::Input::File(path) => SourceInput(config::Input::File(path.clone())),
            config::Input::Str { name, input } => SourceInput(config::Input::Str {
                name: name.clone(),
                input: input.clone(),
            }),
        }
    }
}

pub struct SourceImpl {
    input: SourceInput,
    input_path: PathBuf,
    output: PathBuf,
    crate_name: String,
    source: Source,
}

#[derive(Clone)]
pub enum Source {
    File { path: PathBuf },
    Memory { name: String, code: String },
    Package { path: PathBuf },
}

/// Tag generated once each time the loader is loaded, the loader is unloaded on
/// metacall_destroy so it changes between initializations (i.e: when forking)
static CRATE_NAME_TAG: sync::OnceLock<String> = sync::OnceLock::new();

/// Counter of the crates compiled since the loader was loaded
static CRATE_NAME_COUNTER: AtomicUsize = AtomicUsize::new(0);

/// Generates a unique crate name from a base name (file or script name). The libraries
/// are loaded by name (SONAME) when other crates link against them, so two crates with
/// the same name would resolve to the first one loaded. The crate name is the base name
/// sanitized, a tag generated per loader initialization (libraries that cannot be unloaded
/// survive to metacall_destroy) and a counter of the crates compiled in this initialization.
pub fn unique_crate_name(base: &str) -> String {
    let mut name: String = base
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();

    // Crate names cannot be empty nor start with a digit
    if name.is_empty() || name.starts_with(|c: char| c.is_ascii_digit()) {
        name.insert_str(0, "crate_");
    }

    let tag =
        CRATE_NAME_TAG.get_or_init(|| iter::repeat_with(fastrand::lowercase).take(5).collect());
    let counter = CRATE_NAME_COUNTER.fetch_add(1, Ordering::Relaxed);

    format!("{}_{}_{}", name, tag, counter)
}

/// Name of the library generated by rustc for a crate, rustc requires it to link against it
fn library_name(crate_name: &str) -> String {
    let name = CString::new(crate_name).expect("CString::new failed");

    // The buffer must fit the platform prefix and extension too, which are a few characters
    let mut buffer: Vec<c_char> = vec![0; crate_name.len() + 32];

    unsafe {
        dynlink_impl_get_name(name.as_ptr(), buffer.as_mut_ptr(), buffer.len());

        CStr::from_ptr(buffer.as_ptr())
            .to_string_lossy()
            .into_owned()
    }
}

impl Source {
    /// Base name used to generate the crate name of the source
    fn base_name(&self) -> String {
        let file_stem = |path: &PathBuf| {
            path.file_stem()
                .unwrap_or_else(|| panic!("Unable to get the file stem of {:?}", path))
                .to_string_lossy()
                .to_string()
        };

        match self {
            Source::File { path } => file_stem(path),
            Source::Memory { name, .. } => file_stem(&PathBuf::from(name)),
            Source::Package { path } => {
                let stem = file_stem(path);

                // Remove only the first lib prefix (liblibrary -> library)
                stem.strip_prefix("lib").map(str::to_owned).unwrap_or(stem)
            }
        }
    }

    pub fn build(source: Source) -> SourceImpl {
        let crate_name = unique_crate_name(&source.base_name());

        Source::build_with_crate_name(source, crate_name)
    }

    pub fn build_with_crate_name(source: Source, crate_name: String) -> SourceImpl {
        let input_path = |dir: &PathBuf, name: &PathBuf| {
            let mut path = PathBuf::from(dir);
            path.push(name);
            path.clone()
        };

        let output_path = |dir: &PathBuf| dir.join(library_name(&crate_name));

        match source {
            Source::File { ref path } => {
                let dir = PathBuf::from(
                    path.clone()
                        .parent()
                        .unwrap_or_else(|| panic!("Unable to get the parent of {:?}", path)),
                );
                let name = PathBuf::from(
                    path.file_name()
                        .unwrap_or_else(|| panic!("Unable to get the parent of {:?}", path)),
                );
                let temp_dir = std::env::temp_dir();
                SourceImpl {
                    input: SourceInput(config::Input::File(path.clone())),
                    input_path: input_path(&dir, &name),
                    output: output_path(&temp_dir),
                    crate_name,
                    source,
                }
            }
            Source::Memory { ref name, ref code } => {
                let dir = std::env::temp_dir();
                let name_path = PathBuf::from(name.clone());

                SourceImpl {
                    input: SourceInput(config::Input::Str {
                        name: rustc_span::FileName::Custom(name.clone()),
                        input: code.clone(),
                    }),
                    input_path: input_path(&dir, &name_path),
                    output: output_path(&dir),
                    crate_name,
                    source,
                }
            }
            Source::Package { ref path } => {
                let dir = PathBuf::from(
                    path.clone()
                        .parent()
                        .unwrap_or_else(|| panic!("Unable to get the parent of {:?}", path)),
                );
                let name = PathBuf::from(
                    path.file_name()
                        .unwrap_or_else(|| panic!("Unable to get the filename of {:?}", path)),
                );
                let temp_dir = std::env::temp_dir();
                SourceImpl {
                    input: SourceInput(config::Input::File(path.clone())),
                    input_path: input_path(&dir, &name),
                    output: output_path(&temp_dir),
                    crate_name,
                    source,
                }
            }
        }
    }
}

fn toolchain_path(home: Option<String>, toolchain: Option<String>) -> Option<PathBuf> {
    home.and_then(|home| {
        toolchain.map(|toolchain| {
            let mut path = PathBuf::from(home);
            path.push("toolchains");
            path.push(toolchain);
            path
        })
    })
}

fn compiler_sys_root() -> Option<PathBuf> {
    // Get the sysroot, looking from most specific to this invocation to the least:
    // - runtime environment
    //    - SYSROOT
    //    - RUSTUP_HOME, MULTIRUST_HOME, RUSTUP_TOOLCHAIN, MULTIRUST_TOOLCHAIN
    // - sysroot from rustc in the path
    // - compile-time environment
    //    - SYSROOT
    //    - RUSTUP_HOME, MULTIRUST_HOME, RUSTUP_TOOLCHAIN, MULTIRUST_TOOLCHAIN
    std::env::var("SYSROOT")
        .ok()
        .map(PathBuf::from)
        .or_else(|| {
            let home = std::env::var("RUSTUP_HOME")
                .or_else(|_| std::env::var("MULTIRUST_HOME"))
                .ok();
            let toolchain = std::env::var("RUSTUP_TOOLCHAIN")
                .or_else(|_| std::env::var("MULTIRUST_TOOLCHAIN"))
                .ok();
            toolchain_path(home, toolchain)
        })
        .or_else(|| option_env!("SYSROOT").map(PathBuf::from))
        .or_else(|| {
            let home = option_env!("RUSTUP_HOME")
                .or(option_env!("MULTIRUST_HOME"))
                .map(ToString::to_string);
            let toolchain = option_env!("RUSTUP_TOOLCHAIN")
                .or(option_env!("MULTIRUST_TOOLCHAIN"))
                .map(ToString::to_string);
            toolchain_path(home, toolchain)
        })
}

fn compiler_source() -> Option<PathBuf> {
    match compiler_sys_root() {
        Some(sys_root) => {
            let mut path = sys_root;
            path.push("lib");
            path.push("rustlib");
            path.push("src");
            path.push("rust");

            if path.exists() {
                Some(path)
            } else {
                None
            }
        }
        _ => None,
    }
}

/// Sysroot used by the compiler, the explicit one if any, otherwise the one where librustc_driver is
fn sysroot() -> PathBuf {
    config::Sysroot::new(compiler_sys_root())
        .path()
        .to_path_buf()
}

/// Path of the standard library (libstd) of the sysroot used by the compiler
fn std_library_path() -> Result<PathBuf, String> {
    #[cfg(windows)]
    let (directory, prefix, suffix) = (sysroot().join("bin"), "std-", ".dll");
    #[cfg(target_os = "macos")]
    let (directory, prefix, suffix) = (
        sysroot()
            .join("lib")
            .join("rustlib")
            .join(config::host_tuple())
            .join("lib"),
        "libstd-",
        ".dylib",
    );
    #[cfg(all(unix, not(target_os = "macos")))]
    let (directory, prefix, suffix) = (
        sysroot()
            .join("lib")
            .join("rustlib")
            .join(config::host_tuple())
            .join("lib"),
        "libstd-",
        ".so",
    );

    std::fs::read_dir(&directory)
        .map_err(|error| format!("Unable to read the directory {:?}: {}", directory, error))?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .find(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with(prefix) && name.ends_with(suffix))
        })
        .ok_or_else(|| format!("Unable to find the standard library in {:?}", directory))
}

/// Crates with shared linkage link the standard library dynamically and depend on it by name,
/// so it must be loaded before them. It is loaded once and never unloaded from the process,
/// dropping the library only releases the handle.
fn std_library_load() -> Result<(), String> {
    static STD_LIBRARY: sync::OnceLock<Result<(), String>> = sync::OnceLock::new();

    STD_LIBRARY
        .get_or_init(|| {
            DynlinkLibrary::load(
                &std_library_path()?,
                DYNLINK_FLAGS_BIND_LOCAL | DYNLINK_FLAGS_BIND_LAZY | DYNLINK_FLAGS_BIND_NODELETE,
            )
            .map(|_library| ())
        })
        .clone()
}

/// How a crate compiled by the loader links the standard library, it defines how the crate
/// is compiled and loaded:
///
/// - Static, crates without templates (and the wrappers of packages): compiled as cdylib with
///   the standard library linked in, the standard library is not preloaded and the library is
///   loaded with LOCAL | LAZY. Thread local destructors are registered by the standard library
///   linked in the crate, so the system keeps the crate loaded while a destructor is pending,
///   otherwise it can be unloaded.
///
/// - Shared, crates with templates: compiled as dylib with prefer_dynamic (shared standard
///   library), so the templates can be instantiated after load by compiling new crates against
///   it, sharing its state. The standard library is preloaded and the library is loaded with
///   LOCAL | LAZY | NODELETE. Thread local destructors are registered by the shared standard
///   library, so the system keeps the standard library loaded instead of the crate, if the crate
///   was unloaded a thread exiting after it would run a destructor that is not mapped anymore.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Linkage {
    Static,
    Shared,
}

// Define the opaque pointer (C type: dynlink)
type Dynlink = *mut std::ffi::c_void;
type DynlinkSymbolAddr = unsafe extern "C" fn();

// Define flags as constants (mimicking the C #define values)
const DYNLINK_FLAGS_BIND_LAZY: u32 = 0x01 << 1; // Lazy loading bind flag
const DYNLINK_FLAGS_BIND_LOCAL: u32 = 0x01 << 2; // Private visibility bind flag
const DYNLINK_FLAGS_BIND_NODELETE: u32 = 0x01 << 4; // The library is never unloaded from the process

// Flags not used by the loader
// const DYNLINK_FLAGS_BIND_NOW: u32 = 0x01 << 0;       // Inmediate loading bind flag
// const DYNLINK_FLAGS_BIND_GLOBAL: u32 = 0x01 << 3;    // Public visibility bind flag
// const DYNLINK_FLAGS_BIND_SELF: u32 = 0x01 << 16;     // Private flag for when loading the current process

// FFI declarations of the dynlink functions (C functions)
extern "C" {
    pub fn dynlink_load_absolute(path: *const c_char, flags: u32) -> Dynlink;
    pub fn dynlink_symbol(
        dynlink: Dynlink,
        symbol_name: *const c_char,
        symbol_address: *mut DynlinkSymbolAddr,
    ) -> i32;
    pub fn dynlink_unload(dynlink: Dynlink);
    pub fn dynlink_impl_get_name(name: *const c_char, destination: *mut c_char, size: usize);
}

#[derive(Debug)]
pub struct DynlinkLibrary {
    pub instance: Dynlink,
}

impl DynlinkLibrary {
    fn load(path: &Path, flags: u32) -> Result<DynlinkLibrary, String> {
        let c_path = CString::new(path.to_str().unwrap()).expect("CString::new failed");

        unsafe {
            let instance = dynlink_load_absolute(c_path.as_ptr(), flags);

            if instance.is_null() {
                Err("Failed to load library: ".to_owned() + path.to_str().unwrap())
            } else {
                Ok(DynlinkLibrary { instance })
            }
        }
    }

    pub fn symbol(&self, symbol_name: &str) -> Result<DynlinkSymbolAddr, String> {
        let c_symbol_name = CString::new(symbol_name).expect("CString::new failed");

        unsafe {
            let mut symbol_address = std::mem::MaybeUninit::<DynlinkSymbolAddr>::uninit();

            let result = dynlink_symbol(
                self.instance,
                c_symbol_name.as_ptr(),
                symbol_address.as_mut_ptr(),
            );
            if result == 0 {
                Ok(symbol_address.assume_init())
            } else {
                Err(format!("Failed to find symbol: {}", symbol_name))
            }
        }
    }
}

impl Drop for DynlinkLibrary {
    fn drop(&mut self) {
        unsafe {
            if !self.instance.is_null() {
                // Unload the dynamic library
                dynlink_unload(self.instance);

                // Set the instance to null for safety
                self.instance = std::ptr::null_mut();
            }
        }
    }
}

#[derive(Clone, Debug)]
pub enum Mutability {
    Yes,
    No,
}
#[derive(Clone, Debug)]
pub enum Reference {
    Yes,
    No,
}

#[allow(non_camel_case_types)]
#[derive(Clone, Debug)]
pub enum FunctionType {
    i8,
    i16,
    i32,
    i64,
    i128,
    isize,
    u8,
    u16,
    u32,
    u64,
    u128,
    usize,
    f32,
    f64,
    bool,
    char,
    Array,
    Map,
    Option,
    Slice,
    str,
    String,
    Ptr,
    Null,
    Complex,
    This,            // Self in struct method
    Generic(String), // Type parameter of a template (i.e: T)
    Class(String),   // Struct whose values are objects of its class (i.e: Inner)
}

impl fmt::Display for FunctionType {
    fn fmt(&self, fmt: &mut fmt::Formatter) -> fmt::Result {
        match self {
            // Type parameters are printed with their name (i.e: T)
            FunctionType::Generic(name) => fmt.write_str(name),
            // Classes are printed with their name (i.e: Inner)
            FunctionType::Class(name) => fmt.write_str(name),
            // The null type of Rust is the unit type
            FunctionType::Null => fmt.write_str("()"),
            FunctionType::String => fmt.write_str("std::string::String"),
            _ => fmt.write_str(format!("{:?}", self).as_str()),
        }
    }
}

#[derive(Clone, Debug)]
pub struct FunctionParameter {
    name: String,
    mutability: Mutability,
    reference: Reference,
    ty: FunctionType,
    type_args: Vec<FunctionParameter>,
    // Type in Rust syntax with the full path as printed by the compiler (i.e: std::vec::Vec<i32>)
    rust_type: String,
}

#[derive(Clone, Debug, Default)]
pub struct Function {
    name: String,
    ret: Option<FunctionParameter>,
    args: Vec<FunctionParameter>,
    generics: Vec<Generic>,
}

/// Parameter of a template, a type (i.e: T) or a constant with its type (i.e: const N: usize), the
/// lifetimes are not parameters of the template, they are inferred where the template is used
#[derive(Clone, Debug)]
pub enum Generic {
    Type { name: String },
    Const { name: String, ty: FunctionParameter },
}

impl Generic {
    pub fn name(&self) -> &str {
        match self {
            Generic::Type { name } | Generic::Const { name, .. } => name,
        }
    }
}

impl Function {
    pub fn has_self(&self) -> bool {
        if self.args.is_empty() {
            return false;
        }
        matches!(self.args[0].ty, FunctionType::This)
    }

    pub fn instantiate(&self, types: Vec<String>) -> Function {
        let mut function = self.clone();

        function.generics.clear();

        function.name = format!("{}::<{}>", self.name, types.join(", "));

        function
    }

    /// Name of the wrapper of an instantiation, it only identifies the instantiation inside the
    /// crate where it is compiled, the instantiations are identified by the types of their arguments
    pub fn wrapper_name(&self, index: usize) -> String {
        format!("{}{}_{}", FUNCTION_WRAPPER_PREFIX, self.name, index)
    }
}

#[derive(Clone, Debug)]
pub struct Attribute {
    name: String,
    ty: FunctionParameter,
    // The type of the field implements Clone, so its value can be read (the getter clones it), the
    // fields whose type depends on the parameters of a generic struct (i.e: T) are checked when
    // the instantiation is compiled
    clone: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Class {
    name: String,
    constructor: Option<Function>,
    // Parameters of a generic struct (i.e: T or const N: usize), a generic struct is a class template
    generics: Vec<Generic>,
    // The struct implements Clone, so its values can be passed by value and its fields set
    clone: bool,
    methods: Vec<Function>,
    static_methods: Vec<Function>,
    attributes: Vec<Attribute>,
    // static_attributes: Vec<Attribute>, // We don't handle static attrs in rust
}

impl Class {
    /// Name of the wrapper of an instantiation, it only identifies the instantiation inside the
    /// crate where it is compiled, the instantiations are identified by the types of their arguments
    pub fn wrapper_name(&self, index: usize) -> String {
        format!("{}{}_{}", CLASS_WRAPPER_PREFIX, self.name, index)
    }
}
#[derive(Clone, Debug)]
pub struct CompilerState {
    output: PathBuf,
    crate_name: String,
    linkage: Linkage,
    functions: Vec<Function>,
    templates: Vec<Function>,
    classes: Vec<Class>,
    class_templates: Vec<Class>,
    instantiations: Vec<TemplateInstantiation>,
    instances: Instances,
}

/// Loads the library of a compiled crate, as defined by its linkage
fn load_library(path: &Path, linkage: Linkage) -> Result<DynlinkLibrary, String> {
    match linkage {
        Linkage::Static => {
            DynlinkLibrary::load(path, DYNLINK_FLAGS_BIND_LOCAL | DYNLINK_FLAGS_BIND_LAZY)
        }
        Linkage::Shared => {
            std_library_load()?;

            DynlinkLibrary::load(
                path,
                DYNLINK_FLAGS_BIND_LOCAL | DYNLINK_FLAGS_BIND_LAZY | DYNLINK_FLAGS_BIND_NODELETE,
            )
        }
    }
}

impl CompilerState {
    /// Loads the library of the compiled crate, as defined by its linkage
    pub fn load(&self) -> Result<DynlinkLibrary, String> {
        load_library(&self.output, self.linkage)
    }

    /// Instantiations whose template is declared in the compiled crate
    pub fn instantiations(&self) -> &[TemplateInstantiation] {
        &self.instantiations
    }
}

#[derive(Clone, Debug)]
pub struct CompilerError {
    diagnostics: String,
    errors: String,
    err: String,
}

/// Instantiation of a template (i.e: identity::<std::vec::Vec<i32>>) obtained from the compiler
#[derive(Clone, Debug)]
pub struct Instance {
    // Function or class with the generics substituted (i.e: fn(std::vec::Vec<i32>) -> std::vec::Vec<i32>)
    pub item: api::TemplateItem,
    // Arguments of the template (i.e: std::vec::Vec<i32> or 4)
    pub args: Vec<InstanceParameter>,
}

/// Argument of an instantiation obtained from the compiler, a type (i.e: std::vec::Vec<i32>) or a
/// constant (i.e: 4)
#[derive(Clone, Debug)]
pub enum InstanceParameter {
    Type(FunctionParameter),
    Const(ConstValue),
}

impl InstanceParameter {
    /// The argument in Rust syntax as the compiler names it (i.e: Inner<i64, i64> or 4)
    pub fn name(&self) -> String {
        match self {
            InstanceParameter::Type(param) => param.rust_type.clone(),
            InstanceParameter::Const(value) => value.to_string(),
        }
    }
}

/// Arguments of an instantiation, the types and the constants, the lifetimes are inferred
fn instance_parameters(args: GenericArgsRef<'_>) -> Vec<InstanceParameter> {
    args.iter()
        .filter_map(|arg| match arg.kind() {
            GenericArgKind::Type(ty) => Some(InstanceParameter::Type(middle::handle_ty(&ty))),
            GenericArgKind::Const(ct) => middle::handle_const(ct).map(InstanceParameter::Const),
            GenericArgKind::Lifetime(_) => None,
        })
        .collect()
}

/// Instantiations of the templates compiled in a crate, indexed by the name of their wrapper
/// (i.e: rs_loader_impl_register_fn_identity_0)
pub type Instances = HashMap<String, Instance>;

/// Argument of an instantiation compiled after load, a type in Rust syntax (i.e: i64), a class
/// of the crate of the template, whose name is relative to the crate (i.e: Inner or Cell<i64>),
/// or a constant in Rust syntax (i.e: 4, true or 'a')
#[derive(Clone, Debug)]
pub enum InstanceArgument {
    Type(String),
    Class(String),
    Const(String),
}

impl InstanceArgument {
    pub fn name(&self) -> &str {
        match self {
            InstanceArgument::Type(name)
            | InstanceArgument::Class(name)
            | InstanceArgument::Const(name) => name,
        }
    }
}

impl FunctionParameter {
    /// Replaces the type parameters whose argument is a class by the class (i.e: T by Inner)
    fn substitute(&mut self, classes: &HashMap<&str, &str>) {
        if let FunctionType::Generic(name) = &self.ty {
            if let Some(class) = classes.get(name.as_str()) {
                self.ty = FunctionType::Class(class.to_string());
                self.rust_type = class.to_string();
            }
        }

        for arg in self.type_args.iter_mut() {
            arg.substitute(classes);
        }
    }
}

impl Function {
    fn substitute(&mut self, classes: &HashMap<&str, &str>) {
        for arg in self.args.iter_mut() {
            arg.substitute(classes);
        }

        if let Some(ret) = self.ret.as_mut() {
            ret.substitute(classes);
        }
    }
}

impl Class {
    fn substitute(&mut self, classes: &HashMap<&str, &str>) {
        let functions = self
            .constructor
            .iter_mut()
            .chain(self.methods.iter_mut())
            .chain(self.static_methods.iter_mut());

        for function in functions {
            function.substitute(classes);
        }

        for attr in self.attributes.iter_mut() {
            attr.ty.substitute(classes);
        }
    }
}

/// Prefix of the wrappers of the functions and the instantiations of the templates
const FUNCTION_WRAPPER_PREFIX: &str = "rs_loader_impl_register_fn_";

/// Prefix of the wrappers of the classes and the instantiations of the class templates
const CLASS_WRAPPER_PREFIX: &str = "rs_loader_impl_register_class_";

/// Crate compiled by the loader which another crate links against (i.e: the script crate
/// of a template, which the crates of its instantiations link against)
#[derive(Clone, Debug)]
struct CrateDependency {
    crate_name: String,
    library: PathBuf,
}

pub struct CompilerCallbacks {
    source: SourceImpl,
    is_parsing: bool,
    destination: PathBuf,
    functions: Vec<Function>,
    templates: Vec<Function>,
    classes: Vec<Class>,
    class_templates: Vec<Class>,
    instances: Instances,
    dependency: Option<CrateDependency>,
}

impl CompilerCallbacks {
    /// Functions, templates and classes of a crate obtained from the type checked crate, the
    /// crate is the local one for scripts (file and memory) and the dependency for packages
    fn analyze_crate(&mut self, tcx: TyCtxt<'_>, krate: CrateNum) {
        for def_id in root_items(tcx, krate) {
            match tcx.def_kind(def_id) {
                DefKind::Fn => {
                    let function = middle::handle_fn(tcx, def_id);

                    if function.generics.is_empty() {
                        self.functions.push(function);
                    } else {
                        self.templates.push(function);
                    }
                }
                DefKind::Struct if tcx.visibility(def_id).is_public() => {
                    let class = handle_class(tcx, def_id, krate, None);

                    if class.generics.is_empty() {
                        self.classes.push(class);
                    } else {
                        self.class_templates.push(class);
                    }
                }
                _ => {}
            }
        }

        self.remove_unsupported();
    }

    /// Removes the functions, methods, constructors and attributes whose types are not supported
    /// yet, with a warning, so the rest of the crate is loaded
    // TODO: Register them and fail when they are called, with an error explaining the reason
    // (as a MetaCall throwable), the same for the generic methods (see Unsupported)
    fn remove_unsupported(&mut self) {
        let classes = self.all_classes();

        self.functions.retain(|function| {
            supported(&classes, function, &format!("Function {}", function.name))
        });

        for class in self.classes.iter_mut() {
            remove_unsupported_class(&classes, class);
        }
    }
}

impl CompilerCallbacks {
    /// The classes and the class templates, the instantiations of a class template are classes
    fn all_classes(&self) -> Vec<Class> {
        self.classes
            .iter()
            .chain(self.class_templates.iter())
            .cloned()
            .collect()
    }

    /// Template of the crate with this name, a generic function or a generic struct
    fn template(&self, name: &str) -> Option<api::TemplateItem> {
        self.templates
            .iter()
            .find(|template| template.name == name)
            .map(|template| api::TemplateItem::Function(template.clone()))
            .or_else(|| {
                self.class_templates
                    .iter()
                    .find(|class| class.name == name)
                    .map(|class| api::TemplateItem::Class(class.clone()))
            })
    }

    /// Adds the instantiation to @found after its nested instantiations (i.e: Inner<i64, i64> before
    /// Recursive<i32, Inner<i64, i64>>), so the class of an argument exists before it is used, each
    /// instantiation is added once along with its template with the classes substituted and its
    /// arguments in Rust syntax, it returns the instantiation in Rust syntax (i.e: Buffer<4>), the
    /// constants are checked with the types registered in the loader (@loader_impl)
    fn expand_instantiation(
        &self,
        loader_impl: api::OpaqueType,
        instantiation: &TemplateInstantiation,
        found: &mut Vec<(TemplateInstantiation, api::TemplateItem, Vec<String>)>,
    ) -> Result<String, String> {
        let template = self
            .template(&instantiation.template)
            .ok_or_else(|| format!("Template '{}' not found.", instantiation.template))?;

        if template.generics().len() != instantiation.types.len() {
            return Err(format!(
                "Template '{}' expects {} arguments, got {}.",
                instantiation.template,
                template.generics().len(),
                instantiation.types.len()
            ));
        }

        let mut args = Vec::with_capacity(instantiation.types.len());

        for (generic, arg) in template.generics().iter().zip(&instantiation.types) {
            args.push(match (generic, arg) {
                (Generic::Type { .. }, TemplateArgument::Template { name, args }) => {
                    // Rust has no higher-kinded types, so a nested template is a class template
                    if let Some(api::TemplateItem::Function(_)) = self.template(name) {
                        return Err(format!(
                            "Template '{}' is not a class template, it cannot be an argument of '{}'.",
                            name, instantiation.template
                        ));
                    }

                    let nested = TemplateInstantiation {
                        template: name.clone(),
                        types: args.clone(),
                    };

                    InstanceArgument::Class(self.expand_instantiation(loader_impl, &nested, found)?)
                }
                // The structs of the crate are classes (i.e: Inner)
                (Generic::Type { .. }, TemplateArgument::Type(name))
                    if self.classes.iter().any(|c| &c.name == name) =>
                {
                    InstanceArgument::Class(name.clone())
                }
                (Generic::Type { .. }, TemplateArgument::Type(name)) => {
                    InstanceArgument::Type(name.clone())
                }
                (Generic::Const { name, ty }, TemplateArgument::Const { id, value }) => {
                    unsafe { api::const_type_check(loader_impl, name, ty, *id) }
                        .map_err(|err| format!("Template '{}' {}.", instantiation.template, err))?;

                    InstanceArgument::Const(ConstValue::new(&ty.ty, *value).to_string())
                }
                (Generic::Type { name }, TemplateArgument::Const { .. }) => {
                    return Err(format!(
                        "Template '{}' argument {} must be a type, got a constant.",
                        instantiation.template, name
                    ));
                }
                (Generic::Const { name, .. }, _) => {
                    return Err(format!(
                        "Template '{}' argument {} must be a constant, got a type.",
                        instantiation.template, name
                    ));
                }
            });
        }

        let names = args
            .iter()
            .map(|arg| arg.name().to_owned())
            .collect::<Vec<_>>();
        let rust_syntax = format!("{}<{}>", instantiation.template, names.join(", "));

        if found.iter().any(|(item, _, _)| item == instantiation) {
            return Ok(rust_syntax);
        }

        let item = substitute_classes(&template, &args, &self.all_classes())
            .ok_or_else(|| format!("The instantiation {} is not supported.", rust_syntax))?;

        found.push((instantiation.clone(), item, names));

        Ok(rust_syntax)
    }

    /// Signatures of the instantiations of the templates compiled in the crate, the wrapper of an
    /// instantiation (i.e: Function::new(identity::<i32>)) contains the function item of the
    /// instantiation, its type has the arguments of the template, so the compiler substitutes
    /// the generics of the signature (i.e: Vec<T> becomes std::vec::Vec<i32>)
    fn analyze_instances(&mut self, tcx: TyCtxt<'_>) {
        for def_id in root_items(tcx, LOCAL_CRATE) {
            // The name is checked after the kind, some items have no name (i.e: use)
            if tcx.def_kind(def_id) != DefKind::Fn {
                continue;
            }

            let wrapper = tcx.item_name(def_id).to_string();

            let instance = if wrapper.starts_with(FUNCTION_WRAPPER_PREFIX) {
                function_instance(tcx, def_id)
            } else if let Some((name, _)) = wrapper
                .strip_prefix(CLASS_WRAPPER_PREFIX)
                .and_then(|wrapper| wrapper.rsplit_once('_'))
            {
                class_instance(tcx, def_id, name)
            } else {
                None
            };

            if let Some(instance) = instance {
                self.instances.insert(wrapper, instance);
            }
        }
    }
}

/// Instantiation of a function template from its wrapper (i.e: Function::new(identity::<i32>)), the
/// function item of the instantiation has the arguments of the template
fn function_instance(tcx: TyCtxt<'_>, wrapper: DefId) -> Option<Instance> {
    let typeck = tcx.typeck(wrapper.expect_local());

    for (_, ty) in typeck.node_types().items_in_stable_order() {
        // The templates are free functions with generics, Function::new is an associated function
        if let TyKind::FnDef(instance, args) = ty.kind() {
            if tcx.def_kind(*instance) == DefKind::Fn
                && !tcx.generics_of(*instance).own_params.is_empty()
            {
                let sig = tcx.fn_sig(*instance).instantiate(tcx, args);

                return Some(Instance {
                    item: api::TemplateItem::Function(middle::handle_signature(
                        tcx, *instance, sig,
                    )),
                    args: instance_parameters(args),
                });
            }
        }
    }

    None
}

/// Instantiation of a class template from its wrapper (i.e: Class::builder::<Point<i32>>()), the
/// struct of the instantiation (@name) is found in the types used by the wrapper
fn class_instance(tcx: TyCtxt<'_>, wrapper: DefId, name: &str) -> Option<Instance> {
    let typeck = tcx.typeck(wrapper.expect_local());

    for (_, ty) in typeck.node_types().items_in_stable_order() {
        for arg in ty.walk() {
            let Some(ty) = arg.as_type() else {
                continue;
            };

            if let TyKind::Adt(adt, args) = ty.kind() {
                if adt.is_struct() && !args.is_empty() && tcx.item_name(adt.did()).as_str() == name
                {
                    return Some(Instance {
                        item: api::TemplateItem::Class(handle_class(
                            tcx,
                            adt.did(),
                            adt.did().krate,
                            Some(args),
                        )),
                        args: instance_parameters(args),
                    });
                }
            }
        }
    }

    None
}

/// Items of the root module of a crate, the scripts (local crate) register their private items
/// too because their wrappers are generated in the same crate, the packages (external crate)
/// only the public ones because their wrappers are generated in another crate
fn root_items(tcx: TyCtxt<'_>, krate: CrateNum) -> Vec<DefId> {
    let root = krate.as_def_id();

    if krate == LOCAL_CRATE {
        tcx.hir_crate_items(())
            .free_items()
            .map(|item| item.owner_id.to_def_id())
            .filter(|def_id| tcx.opt_parent(*def_id) == Some(root))
            .collect()
    } else {
        tcx.module_children(root)
            .iter()
            .filter(|child| child.vis.is_public())
            .filter_map(|child| child.res.opt_def_id())
            .filter(|def_id| def_id.krate == krate)
            .collect()
    }
}

/// Name of a class without the arguments of its template (i.e: Inner for Inner<i64, i64>), the
/// instantiations of a class template are classes of the template (i.e: they implement Clone)
pub(crate) fn class_base_name(name: &str) -> &str {
    name.split('<').next().unwrap_or(name)
}

/// A class is used inside a container (i.e: Option<Inner>, Vec<Inner>), a pointer to a class is a pointer
fn contains_class(param: &FunctionParameter) -> bool {
    match param.ty {
        FunctionType::Class(_) => true,
        FunctionType::Ptr => false,
        _ => param.type_args.iter().any(contains_class),
    }
}

/// Reason why a type is not supported yet
enum Unsupported {
    // A class passed by value which does not implement Clone (i.e: Handle), the value of the
    // object of the caller is cloned, so the object of the caller is not modified
    NotClone(String),
    // A class inside a container (i.e: Option<Inner>, Vec<Inner>)
    // TODO: Convert the classes inside containers (i.e: None or an object, an array of objects)
    Container(String),
    // A method which takes self by value (i.e: fn into_count(self)), it consumes the value, but the
    // object is shared (copies of the value, child objects), so it cannot be moved out of it
    // TODO: Move semantics, the object is consumed and the uses after the call fail
    ConsumingSelf,
    // A field whose type does not implement Clone (i.e: std::sync::Mutex<i64>), its value cannot be
    // read without moving it out of the object
    FieldNotClone(String),
}

impl fmt::Display for Unsupported {
    fn fmt(&self, fmt: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Unsupported::NotClone(name) => write!(
                fmt,
                "takes {name} by value, which does not implement Clone, it will not be registered (derive Clone or take &{name} / &mut {name})"
            ),
            Unsupported::Container(rust_type) => write!(
                fmt,
                "uses {rust_type}, a class inside a container is not supported yet, it will not be registered"
            ),
            Unsupported::ConsumingSelf => write!(
                fmt,
                "takes self by value, which would consume the object, it will not be registered (take &self or &mut self)"
            ),
            Unsupported::FieldNotClone(rust_type) => write!(
                fmt,
                "has type {rust_type}, which does not implement Clone, it will not be registered"
            ),
        }
    }
}

/// The classes inside containers (i.e: Option<Inner>, Vec<Inner>) cannot be converted yet
fn unsupported_type(param: &FunctionParameter) -> Option<Unsupported> {
    match param.ty {
        FunctionType::Class(_) | FunctionType::Ptr => None,
        _ if param.type_args.iter().any(contains_class) => {
            Some(Unsupported::Container(param.rust_type.clone()))
        }
        _ => None,
    }
}

/// A class passed by value must implement Clone, besides the types which are not supported yet
fn unsupported_arg(classes: &[Class], param: &FunctionParameter) -> Option<Unsupported> {
    if let (FunctionType::Class(name), Reference::No) = (&param.ty, &param.reference) {
        if classes
            .iter()
            .any(|class| class.name == class_base_name(name) && !class.clone)
        {
            return Some(Unsupported::NotClone(name.clone()));
        }
    }

    unsupported_type(param)
}

/// Removes the constructor, methods and attributes of a class which are not supported yet
fn remove_unsupported_class(classes: &[Class], class: &mut Class) {
    if class.constructor.as_ref().is_some_and(|constructor| {
        !supported(
            classes,
            constructor,
            &format!("Constructor of {}", class.name),
        )
    }) {
        class.constructor = None;
    }

    let name = class.name.clone();

    for methods in [&mut class.methods, &mut class.static_methods] {
        methods.retain(|method| {
            supported(
                classes,
                method,
                &format!("Method {}::{}", name, method.name),
            )
        });
    }

    // The fields whose type is a class are child objects, so they are not cloned when they are read
    class.attributes.retain(|attr| {
        let reason = unsupported_type(&attr.ty).or_else(|| {
            (!attr.clone && !matches!(attr.ty.ty, FunctionType::Class(_)))
                .then(|| Unsupported::FieldNotClone(attr.ty.rust_type.clone()))
        });

        match reason {
            Some(reason) => {
                eprintln!("Rust Loader: Attribute {}.{} {}", name, attr.name, reason);
                false
            }
            None => true,
        }
    });
}

/// The type of a field of the struct @def_id implements Clone, the types which depend on the
/// parameters of a generic struct (i.e: T) are accepted, they are checked by the compiler when the
/// instantiation is compiled (i.e: Inner<std::string::String>)
fn field_clone<'tcx>(tcx: TyCtxt<'tcx>, def_id: DefId, ty: Ty<'tcx>) -> bool {
    if ty.has_param() {
        return true;
    }

    let Some(clone) = tcx.lang_items().clone_trait() else {
        return false;
    };

    let infcx = tcx.infer_ctxt().build(TypingMode::non_body_analysis());

    type_known_to_meet_bound_modulo_regions(&infcx, tcx.param_env(def_id), ty, clone)
}

/// Replaces the type parameters of a template whose argument is a class by the class (i.e: T by
/// Inner in identity::<Inner>), so the wrapper of the instantiation converts its values from and
/// into objects, the items which are not supported with these classes are removed as at load time
fn substitute_classes(
    template: &api::TemplateItem,
    args: &[InstanceArgument],
    classes: &[Class],
) -> Option<api::TemplateItem> {
    let substitutions = template
        .generics()
        .iter()
        .zip(args)
        .filter_map(|(generic, arg)| match arg {
            InstanceArgument::Class(class) => Some((generic.name(), class.as_str())),
            InstanceArgument::Type(_) | InstanceArgument::Const(_) => None,
        })
        .collect::<HashMap<_, _>>();

    // Name of the instantiation in Rust syntax (i.e: identity::<Inner> or Cell<Inner>)
    let types = args
        .iter()
        .map(InstanceArgument::name)
        .collect::<Vec<_>>()
        .join(", ");

    match template {
        api::TemplateItem::Function(function) => {
            let mut function = function.clone();

            function.substitute(&substitutions);

            let name = format!("{}::<{}>", template.name(), types);

            supported(classes, &function, &format!("Function {}", name))
                .then_some(api::TemplateItem::Function(function))
        }
        api::TemplateItem::Class(class) => {
            let mut class = class.clone();

            class.substitute(&substitutions);
            class.name = format!("{}<{}>", template.name(), types);
            remove_unsupported_class(classes, &mut class);
            class.name = template.name().to_owned();

            Some(api::TemplateItem::Class(class))
        }
    }
}

/// Checks the arguments and return type of a function (@item names it in the warning)
fn supported(classes: &[Class], function: &Function, item: &str) -> bool {
    let consuming_self = function.args.first().is_some_and(|arg| {
        matches!(
            (&arg.ty, &arg.reference),
            (FunctionType::This, Reference::No)
        )
    });

    let reason = consuming_self
        .then_some(Unsupported::ConsumingSelf)
        .or_else(|| {
            function
                .args
                .iter()
                .filter(|arg| !matches!(arg.ty, FunctionType::This))
                .find_map(|arg| unsupported_arg(classes, arg))
        })
        .or_else(|| function.ret.as_ref().and_then(unsupported_type));

    match reason {
        Some(reason) => {
            eprintln!("Rust Loader: {} {}", item, reason);
            false
        }
        None => true,
    }
}

/// Class from a struct, with its fields and the functions of its inherent implementations, the
/// arguments are the ones of an instantiation of a generic struct (i.e: Point<i32>), the generics
/// of the fields and the functions are substituted by them
fn handle_class<'tcx>(
    tcx: TyCtxt<'tcx>,
    def_id: DefId,
    krate: CrateNum,
    args: Option<GenericArgsRef<'tcx>>,
) -> Class {
    let mut class = Class {
        name: tcx.item_name(def_id).to_string(),
        // The instantiations of the generic structs have no generics
        generics: match args {
            Some(_) => vec![],
            None => middle::handle_generics(tcx, def_id),
        },
        ..Default::default()
    };

    let args = args.unwrap_or_else(|| GenericArgs::identity_for_item(tcx, def_id));

    // Implementations of Clone for the struct (derived or written), not the generic ones
    class.clone = tcx.lang_items().clone_trait().is_some_and(|clone| {
        tcx.non_blanket_impls_for_ty(clone, tcx.type_of(def_id).instantiate_identity())
            .next()
            .is_some()
    });

    for field in tcx.adt_def(def_id).all_fields() {
        let ty = field.ty(tcx, args);

        class.attributes.push(Attribute {
            name: field.name.to_string(),
            ty: middle::handle_ty(&ty),
            clone: field_clone(tcx, def_id, ty),
        });
    }

    for impl_def_id in tcx.inherent_impls(def_id) {
        if impl_def_id.krate != krate {
            continue;
        }

        // Only the implementations of the struct with its own generics (i.e: impl<T> Point<T>),
        // so the arguments of the struct are the arguments of the implementation
        // TODO: Implementations of specific instantiations (i.e: impl Point<i32>) are not supported yet
        let TyKind::Adt(_, impl_args) = tcx.type_of(*impl_def_id).instantiate_identity().kind()
        else {
            continue;
        };

        if *impl_args != GenericArgs::identity_for_item(tcx, *impl_def_id) {
            continue;
        }

        for assoc in tcx.associated_items(impl_def_id).in_definition_order() {
            if !matches!(assoc.kind, AssocKind::Fn { .. }) {
                continue;
            }

            // TODO: Generic methods are not supported yet
            if !tcx.generics_of(assoc.def_id).own_params.is_empty() {
                continue;
            }

            let sig = tcx.fn_sig(assoc.def_id).instantiate(tcx, args);
            let function = middle::handle_signature(tcx, assoc.def_id, sig);

            // The wrapper registers the constructor as {class}::new
            if function.name == "new" && !function.has_self() {
                class.constructor = Some(function);
            } else if function.has_self() {
                class.methods.push(function);
            } else {
                class.static_methods.push(function);
            }
        }
    }

    class
}

static CHARSET_STR: &str = "abcdefghijklmnopqrstuvwxyz";
static METACALL_STR: &str = "metacall-";

static USING_INTERNAL_FEATURES: AtomicBool = AtomicBool::new(false);

fn generate_random_string(length: usize) -> String {
    let chars: Vec<char> = CHARSET_STR.chars().collect();
    let mut result = String::with_capacity(length + METACALL_STR.len());

    result.push_str(METACALL_STR);

    for _ in 0..length {
        let random_index = fastrand::usize(..chars.len());
        result.push(chars[random_index]);
    }

    result
}

impl CompilerCallbacks {
    /// Linkage of the crate, crates with templates are shared so they can be instantiated after
    /// load, packages are already compiled so their wrapper is always static (see Linkage)
    fn linkage(&self) -> Linkage {
        // Crates which link against another crate share its standard library
        if self.dependency.is_some() {
            Linkage::Shared
        } else if (self.templates.is_empty() && self.class_templates.is_empty())
            || matches!(self.source.source, Source::Package { .. })
        {
            Linkage::Static
        } else {
            Linkage::Shared
        }
    }
}

impl rustc_driver::Callbacks for CompilerCallbacks {
    fn config(&mut self, config: &mut Config) {
        if matches!(self.source.source, Source::Package { .. }) {
            let mut externs: BTreeMap<String, ExternEntry> = BTreeMap::new();
            let name = "metacall_package";
            let path = self.source.input_path.clone();
            let path = CanonicalizedPath::new(path);

            let entry = externs.entry(name.to_owned());

            use std::collections::btree_map::Entry;

            match entry {
                Entry::Vacant(vacant) => {
                    let files = BTreeSet::from_iter(iter::once(path));
                    vacant.insert(ExternEntry {
                        location: ExternLocation::ExactPaths(files),
                        is_private_dep: false,
                        add_prelude: true,
                        force: false,
                        nounused_dep: false,
                    });
                }
                _ => {
                    unimplemented!();
                }
            }

            config.opts.externs = Externs::new(externs);

            let dep_path = self
                .source
                .input_path
                .clone()
                .parent()
                .expect("Unable to get parent dir")
                .join("deps");
            config
                .opts
                .search_paths
                .push(SearchPath::new(PathKind::Dependency, dep_path.clone()));
            let wrapped_script_path = self.destination.join("metacall_wrapped_package.rs");
            if self.is_parsing {
                let mut wrapped_script = std::fs::File::create(&wrapped_script_path)
                    .expect("unable to create wrapped script");
                wrapped_script
                    .write_all("extern crate metacall_package;\n".as_bytes())
                    .expect("Unablt to write wrapped script");
            }

            config.input = Input::File(wrapped_script_path.clone());
        } else {
            config.input = self.source.input.clone().0;

            // The crate links against the dependency by its exact path, the directory is
            // added as search path for resolving the dependencies of the dependency
            if let Some(dependency) = &self.dependency {
                let mut externs: BTreeMap<String, ExternEntry> = BTreeMap::new();
                let files = BTreeSet::from_iter(iter::once(CanonicalizedPath::new(
                    dependency.library.clone(),
                )));

                externs.insert(
                    dependency.crate_name.clone(),
                    ExternEntry {
                        location: ExternLocation::ExactPaths(files),
                        is_private_dep: false,
                        add_prelude: true,
                        force: false,
                        nounused_dep: false,
                    },
                );

                config.opts.externs = Externs::new(externs);

                if let Some(directory) = dependency.library.parent() {
                    config.opts.search_paths.push(SearchPath::new(
                        PathKind::Dependency,
                        directory.to_path_buf(),
                    ));
                }
            }
        }
        if self.is_parsing {
            let output_path = self.source.output.clone();
            let file_name = output_path.file_name().expect("Unable to get the filename");
            config.output_file = Some(OutFileName::Real(self.destination.join(file_name)));
            self.source.output = self.destination.join(file_name);
        } else {
            config.output_file = Some(OutFileName::Real(self.source.output.clone()));
        }
        // Setting up default compiler flags
        config.opts.output_types = config::OutputTypes::new(&[(config::OutputType::Exe, None)]);
        config.opts.optimize = config::OptLevel::No;
        config.opts.unstable_features = rustc_feature::UnstableFeatures::Allow;
        config.opts.real_rust_source_base_dir = compiler_source();
        config.opts.edition = rustc_span::edition::Edition::Edition2024;
        // The crate name must be unique, it defines the name of the generated library
        config.opts.crate_name = Some(self.source.crate_name.clone());
        // Crates with shared linkage are compiled as dylib with a shared standard library
        if self.linkage() == Linkage::Shared {
            config.opts.cg.prefer_dynamic = true;
            config.opts.crate_types = vec![CrateType::Dylib];
        }
    }

    fn after_analysis<'tcx>(
        &mut self,
        _compiler: &Compiler,
        tcx: TyCtxt<'tcx>,
    ) -> rustc_driver::Compilation {
        if !self.is_parsing {
            self.analyze_instances(tcx);
            return rustc_driver::Compilation::Continue;
        }

        match self.source.source {
            Source::File { .. } | Source::Memory { .. } => self.analyze_crate(tcx, LOCAL_CRATE),
            Source::Package { .. } => {
                let crate_name = self
                    .source
                    .input_path
                    .file_stem()
                    .unwrap()
                    .to_str()
                    .unwrap();
                let crate_name = crate_name.strip_prefix("lib").unwrap_or(crate_name);

                if let Some(krate) = tcx
                    .crates(())
                    .iter()
                    .find(|&&krate| tcx.crate_name(krate).as_str() == crate_name)
                {
                    self.analyze_crate(tcx, *krate);
                }
            }
        }

        rustc_driver::Compilation::Stop
    }
}

// Buffer diagnostics in a Vec<u8>
#[derive(Clone)]
#[allow(dead_code)]
struct DiagnosticSink(sync::Arc<sync::Mutex<Vec<u8>>>);

impl std::io::Write for DiagnosticSink {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().expect("Unable to acquire lock").write(buf)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.0.lock().expect("Unable to acquire lock").flush()
    }
}

const BUG_REPORT_URL: &str = "https://github.com/metacall/core/issues/new";

type IceHook = Box<dyn for<'a> Fn(&std::panic::PanicHookInfo<'a>) + Sync + Send + 'static>;

static ICE_HOOK: std::sync::LazyLock<IceHook> = std::sync::LazyLock::new(|| {
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(|info| {
        report_ice(info, BUG_REPORT_URL, |_| {}, &USING_INTERNAL_FEATURES)
    }));
    hook
});

fn report_ice(
    info: &std::panic::PanicHookInfo<'_>,
    bug_report_url: &str,
    _extra_info: fn(&DiagCtxt),
    _using_internal_features: &AtomicBool,
) {
    // Invoke our ICE handler, which prints the actual panic message and optionally a backtrace
    (*ICE_HOOK)(info);

    eprintln!();

    let translator =
        Translator::with_fallback_bundle(vec![rustc_errors::DEFAULT_LOCALE_RESOURCE], false);

    let emitter = Box::new(
        rustc_errors::annotate_snippet_emitter_writer::AnnotateSnippetEmitter::new(
            stderr_destination(rustc_errors::ColorConfig::Auto),
            translator,
        ),
    );

    let dcx = rustc_errors::DiagCtxt::new(emitter);
    let dcx = dcx.handle();

    // a .span_bug or .bug call has already printed what it wants to print
    if !info.payload().is::<rustc_errors::ExplicitBug>()
        && !info.payload().is::<rustc_errors::DelayedBugPanic>()
    {
        dcx.note("Unexpected compiler panic. This is a bug.");
    }

    dcx.note(format!(
        "We would appreciate a bug report: {}",
        bug_report_url
    ));

    // If backtraces are enabled, also print the query stack
    let backtrace = std::env::var_os("RUST_BACKTRACE").is_some_and(|x| &x != "0");

    let limit_frames = if backtrace { None } else { Some(2) };

    rustc_interface::interface::try_print_query_stack(dcx, limit_frames, None);
}

pub fn initialize() {
    //rustc_driver::init_rustc_env_logger();
    std::sync::LazyLock::force(&ICE_HOOK);
}

fn run_compiler(
    callbacks: &mut (dyn rustc_driver::Callbacks + Send),
    _diagnostics_buffer: &sync::Arc<sync::Mutex<Vec<u8>>>,
    _errors_buffer: &sync::Arc<sync::Mutex<Vec<u8>>>,
) {
    let mut config = Config {
        // Command line options
        opts: config::Options {
            sysroot: compiler_sys_root()
                .map(|p| config::Sysroot::new(Some(p)))
                .unwrap_or_else(|| config::Sysroot::new(None)),
            crate_types: vec![CrateType::Cdylib],
            ..Default::default()
        },
        // cfg! configuration in addition to the default ones
        crate_cfg: Vec::new(), // FxHashSet<(String, Option<String>)>
        input: config::Input::File(PathBuf::new()),
        //input_path: None,  // Option<PathBuf>
        output_dir: None,  // Option<PathBuf>
        output_file: None, // Option<PathBuf>
        file_loader: None, // Option<Box<dyn FileLoader + Send + Sync>>
        // diagnostic_output: rustc_session::DiagnosticOutput::Raw(Box::from(DiagnosticSink(
        //     diagnostics_buffer.clone(),
        // ))),
        // Set to capture stderr output during compiler execution
        //stderr: Some(errors_buffer.clone()), // Option<Arc<Mutex<Vec<u8>>>>
        lint_caps: Default::default(), // FxHashMap<lint::LintId, lint::Level>
        // This is a callback from the driver that is called when [`ParseSess`] is created.
        psess_created: None, //Option<Box<dyn FnOnce(&mut ParseSess) + Send>>
        // This is a callback from the driver that is called when we're registering lints;
        // it is called during plugin registration when we have the LintStore in a non-shared state.
        //
        // Note that if you find a Some here you probably want to call that function in the new
        // function being registered.
        register_lints: None, // Option<Box<dyn Fn(&Session, &mut LintStore) + Send + Sync>>
        // This is a callback from the driver that is called just after we have populated
        // the list of queries.
        //
        // The second parameter is local providers and the third parameter is external providers.
        override_queries: None, // Option<fn(&Session, &mut ty::query::Providers<'_>, &mut ty::query::Providers<'_>)>
        // Registry of diagnostics codes.
        //registry: rustc_errors::registry::Registry::new(rustc_error::DIAGNOSTICS),
        make_codegen_backend: None,
        crate_check_cfg: Vec::new(),
        extra_symbols: Vec::new(),
        hash_untracked_state: None,
        ice_file: None,
        locale_resources: DEFAULT_LOCALE_RESOURCES.to_vec(),
        registry: diagnostics_registry(),
        using_internal_features: &USING_INTERNAL_FEATURES,
    };

    callbacks.config(&mut config);

    interface::run_compiler(config, |compiler| {
        let mut krate = passes::parse(&compiler.sess);

        if callbacks.after_crate_root_parsing(compiler, &mut krate) == Compilation::Stop {
            return;
        }

        let linker = create_and_enter_global_ctxt(compiler, krate, |tcx| {
            let early_exit = || {
                compiler.sess.dcx().abort_if_errors();
                None
            };

            if callbacks.after_expansion(compiler, tcx) == Compilation::Stop {
                return early_exit();
            }

            tcx.ensure_ok().analysis(());

            if callbacks.after_analysis(compiler, tcx) == Compilation::Stop {
                return early_exit();
            }

            Some(Linker::codegen_and_build_linker(
                tcx,
                &*compiler.codegen_backend,
            ))
        });

        if let Some(linker) = linker {
            linker.link(&compiler.sess, &*compiler.codegen_backend);
        }
    });
}

/// Compiles the crate of a source with the instantiations requested at load time, the constants of
/// the instantiations are checked with the types registered in the loader (@loader_impl)
pub fn compile(
    loader_impl: api::OpaqueType,
    source: SourceImpl,
    instantiations: &[TemplateInstantiation],
) -> Result<CompilerState, CompilerError> {
    let create_folder = |base: &Path| {
        let folder = base.join(generate_random_string(5));
        std::fs::create_dir(&folder).map(|_| folder)
    };

    // Use the temp folder, or the folder of the source if the temp folder cannot be used
    let destination = match create_folder(&std::env::temp_dir()) {
        Ok(destination) => destination,
        Err(_) => {
            let source_folder = source.input_path.parent().unwrap_or(Path::new("."));

            match create_folder(source_folder) {
                Ok(destination) => destination,
                Err(error) => {
                    return Err(CompilerError {
                        diagnostics: String::new(),
                        errors: String::new(),
                        err: format!("Unable to create the output folder: {}", error),
                    })
                }
            }
        }
    };

    let mut callbacks = CompilerCallbacks {
        source,
        is_parsing: true,
        destination,
        functions: Default::default(),
        templates: Default::default(),
        classes: Default::default(),
        class_templates: Default::default(),
        instances: Default::default(),
        dependency: None,
    };

    let diagnostics_buffer = sync::Arc::new(sync::Mutex::new(Vec::new()));
    let errors_buffer = sync::Arc::new(sync::Mutex::new(Vec::new()));

    // Parse and generate wrapper
    let parsing_result: Result<(), CompilerError> = match rustc_driver::catch_fatal_errors(|| {
        run_compiler(&mut callbacks, &diagnostics_buffer, &errors_buffer)
    }) {
        Ok(()) => Ok(()),
        Err(err) => {
            // Read buffered diagnostics
            let diagnostics = String::from_utf8(
                diagnostics_buffer
                    .lock()
                    .expect("Unable to acquire lock")
                    .clone(),
            )
            .expect("Unable to get string from utf8");
            eprintln!("{}", diagnostics);

            // Read buffered errors
            let errors = String::from_utf8(
                errors_buffer
                    .lock()
                    .expect("Unable to acquire lock")
                    .clone(),
            )
            .expect("Unable to get string from utf8");
            eprintln!("{}", errors);

            return Err(CompilerError {
                diagnostics,
                errors,
                err: format!("{:?}", err),
            });
        }
    };

    // Parse fails, stop
    parsing_result?;

    // Only the instantiations of the templates declared in this crate are compiled, a load can
    // have multiple sources, so the caller checks that each instantiation has been found, the
    // nested instantiations must be declared in the same crate
    let mut found = Vec::new();

    for instantiation in instantiations {
        if callbacks.template(&instantiation.template).is_none() {
            continue;
        }

        if let Err(err) = callbacks.expand_instantiation(loader_impl, instantiation, &mut found) {
            return Err(CompilerError {
                diagnostics: String::new(),
                errors: String::new(),
                err,
            });
        }
    }

    let mut patched_callback =
        generate_wrapper(callbacks, &found).expect("Unable to generate wrapper");

    // Generate binary
    match rustc_driver::catch_fatal_errors(|| {
        run_compiler(&mut patched_callback, &diagnostics_buffer, &errors_buffer)
    }) {
        Ok(()) => Ok(CompilerState {
            output: patched_callback.source.output.clone(),
            crate_name: patched_callback.source.crate_name.clone(),
            linkage: patched_callback.linkage(),
            functions: patched_callback.functions,
            templates: patched_callback.templates,
            classes: patched_callback.classes,
            class_templates: patched_callback.class_templates,
            instantiations: found
                .into_iter()
                .map(|(instantiation, _, _)| instantiation)
                .collect(),
            instances: patched_callback.instances,
        }),
        Err(err) => {
            // Read buffered diagnostics
            let diagnostics = String::from_utf8(
                diagnostics_buffer
                    .lock()
                    .expect("Unable to acquire lock")
                    .clone(),
            )
            .expect("Unable to get string from utf8");
            eprintln!("{}", diagnostics);

            // Read buffered errors
            let errors = String::from_utf8(
                errors_buffer
                    .lock()
                    .expect("Unable to acquire lock")
                    .clone(),
            )
            .expect("Unable to get string from utf8");
            eprintln!("{}", errors);

            Err(CompilerError {
                diagnostics,
                errors,
                err: format!("{:?}", err),
            })
        }
    }
}

/// Compiles and loads the instantiation of a template with the types @types after the crate
/// of the template (@crate_name, compiled into @library) has been loaded. The instantiation is
/// compiled into its own crate, which links against the crate of the template and shares its
/// standard library and runtime (metacall_class), the template is monomorphized in it.
pub fn compile_instance(
    crate_name: &str,
    library: &Path,
    template: &api::TemplateItem,
    args: &[InstanceArgument],
    classes: &[Class],
) -> Result<(DynlinkLibrary, Instances), CompilerError> {
    let error = |err: String| CompilerError {
        diagnostics: String::new(),
        errors: String::new(),
        err,
    };

    if template.generics().len() != args.len() {
        return Err(error(format!(
            "Template '{}' expects {} types, got {}.",
            template.name(),
            template.generics().len(),
            args.len()
        )));
    }

    let types = args
        .iter()
        .map(|arg| arg.name().to_owned())
        .collect::<Vec<_>>();

    let template = substitute_classes(template, args, classes).ok_or_else(|| {
        error(format!(
            "The instantiation {}::<{}> is not supported",
            template.name(),
            types.join(", ")
        ))
    })?;

    // The instance is compiled into the same directory of the crate of the template,
    // so it is removed along with it when the handle is cleared
    let destination = library
        .parent()
        .ok_or_else(|| error(format!("Unable to get the parent of {:?}", library)))?
        .to_path_buf();

    let instance_crate_name = unique_crate_name(&format!("{}_instance", template.name()));
    let wrapper = match &template {
        api::TemplateItem::Function(function) => {
            wrapper::generate_instance_wrapper(crate_name, function, &types)
        }
        api::TemplateItem::Class(class) => {
            wrapper::generate_class_instance_wrapper(crate_name, class, &types, classes)
        }
    };

    // The names of the classes are relative to the crate of the template (i.e: Inner<i64, i64>),
    // so its items are imported in the crate of the instantiation
    let code = format!(
        "#[allow(unused_imports)]\nuse {}::*;\n{}",
        crate_name, wrapper
    );

    let mut source = Source::build_with_crate_name(
        Source::Memory {
            name: format!("{}.rs", instance_crate_name),
            code,
        },
        instance_crate_name.clone(),
    );

    source.output = destination.join(library_name(&instance_crate_name));

    let mut callbacks = CompilerCallbacks {
        source,
        is_parsing: false,
        destination,
        functions: Default::default(),
        templates: Default::default(),
        classes: Default::default(),
        class_templates: Default::default(),
        instances: Default::default(),
        dependency: Some(CrateDependency {
            crate_name: crate_name.to_owned(),
            library: library.to_path_buf(),
        }),
    };

    let diagnostics_buffer = sync::Arc::new(sync::Mutex::new(Vec::new()));
    let errors_buffer = sync::Arc::new(sync::Mutex::new(Vec::new()));

    if let Err(err) = rustc_driver::catch_fatal_errors(|| {
        run_compiler(&mut callbacks, &diagnostics_buffer, &errors_buffer)
    }) {
        return Err(error(format!(
            "Failed to compile the instantiation {}::<{}>: {:?}",
            template.name(),
            types.join(", "),
            err
        )));
    }

    load_library(&callbacks.source.output, callbacks.linkage())
        .map(|library| (library, callbacks.instances))
        .map_err(error)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Once;

    static INIT: Once = Once::new();

    fn run_test<T>(test: T) -> ()
    where
        T: FnOnce() -> () + std::panic::UnwindSafe,
    {
        INIT.call_once(|| {
            // Initialize the compiler
            initialize();
        });
        let result = std::panic::catch_unwind(|| test());
        assert!(result.is_ok())
    }

    #[test]
    fn test_function_instantiate() {
        let function = Function {
            name: "identity".to_string(),
            ret: None,
            args: vec![],
            generics: vec![Generic::Type {
                name: "T".to_string(),
            }],
        };

        let instantiated = function.instantiate(vec!["i32".to_string()]);

        assert_eq!(instantiated.name, "identity::<i32>");

        assert!(instantiated.generics.is_empty());
    }

    #[test]
    fn test_unique_crate_name() {
        let valid = |name: &str| {
            !name.starts_with(|c: char| c.is_ascii_digit())
                && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        };

        let first = unique_crate_name("basic");
        let second = unique_crate_name("basic");

        // Same base name generates different crate names
        assert_ne!(first, second);
        assert!(first.starts_with("basic_"));
        assert!(valid(&first));

        // The tag is the same during the loader initialization, only the counter changes
        assert_eq!(
            first.rsplit_once('_').unwrap().0,
            second.rsplit_once('_').unwrap().0
        );

        // Memory script names (i.e: 0x5612-0x5613-45-1675) are sanitized
        let memory = unique_crate_name("0x5612-0x5613-45-1675");
        assert!(memory.starts_with("crate_0x5612_0x5613_45_1675_"));
        assert!(valid(&memory));

        // Empty names are valid too
        assert!(valid(&unique_crate_name("")));

        // Libraries are named after the crate, rustc requires it to link against them
        assert!(library_name(&first).contains(&first));
    }

    #[test]
    fn test_compile_memory() {
        run_test(|| {
            match compile(
                std::ptr::null_mut(),
                Source::build(Source::Memory {
                    name: String::from("test.rs"),
                    code: String::from("pub fn add(a: i32, b: i32) -> i32 { a + b }"),
                }),
                &[],
            ) {
                Err(comp_err) => assert!(false, "compilation failed: {}", comp_err.errors),
                Ok(comp_state) => assert!(comp_state.output.exists()),
            }
        })
    }

    #[test]
    fn test_compile_file() {
        run_test(|| {
            match compile(
                std::ptr::null_mut(),
                Source::build(Source::File {
                    path: PathBuf::from(std::env::var("TEST_SOURCE_DIR").unwrap()),
                }),
                &[],
            ) {
                Err(comp_err) => assert!(false, "compilation failed: {}", comp_err.errors),
                Ok(comp_state) => assert!(comp_state.output.exists()),
            }
        })
    }

    #[test]
    fn test_compile_generics() {
        run_test(|| {
            let result = compile(
                std::ptr::null_mut(),
                Source::build(Source::Memory {
                    name: String::from("generic_test.rs"),
                    code: String::from(
                        r#"
                pub fn add<T>(a: T, b: T) -> T {
                    a
                }

                pub fn normal(a: i32) -> i32 {
                    a
                }
                "#,
                    ),
                }),
                &[],
            );

            match result {
                Err(comp_err) => {
                    assert!(false, "compilation failed: {}", comp_err.errors)
                }

                Ok(comp_state) => {
                    assert!(comp_state.functions.iter().any(|f| f.name == "normal"));

                    assert!(comp_state.templates.iter().any(|f| f.name == "add"));

                    assert!(!comp_state.functions.iter().any(|f| f.name == "add"));

                    assert!(!comp_state.templates.iter().any(|f| f.name == "normal"));
                }
            }
        })
    }

    #[test]
    fn test_compile_private_types() {
        run_test(|| {
            let result = compile(
                std::ptr::null_mut(),
                Source::build(Source::Memory {
                    name: String::from("private_types.rs"),
                    code: String::from(
                        r#"
                struct Unit;

                impl Drop for Unit {
                    fn drop(&mut self) {}
                }

                struct Private {
                    value: i32,
                }

                impl Private {
                    fn value(&self) -> i32 {
                        self.value
                    }
                }

                pub struct Public {
                    pub value: i32,
                }

                impl Public {
                    pub fn new() -> Self {
                        Public { value: Private { value: 1 }.value() }
                    }
                }

                pub fn unit() -> i32 {
                    let _unit = Unit;
                    1
                }
                "#,
                    ),
                }),
                &[],
            );

            match result {
                Err(comp_err) => assert!(false, "compilation failed: {}", comp_err.errors),
                Ok(comp_state) => {
                    // Only public structs are classes, implementations of other types are ignored
                    let names: Vec<&str> =
                        comp_state.classes.iter().map(|c| c.name.as_str()).collect();

                    assert_eq!(names, vec!["Public"]);
                }
            }
        })
    }
}
