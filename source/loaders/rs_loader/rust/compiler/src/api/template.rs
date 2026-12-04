use std::{
    collections::HashMap,
    ffi::{CStr, CString},
    os::raw::c_int,
    path::PathBuf,
    sync::Mutex,
};

use super::object::class_crate;
use super::*;
use crate::wrapper::class;
use crate::{
    compile_instance, Class, CompilerState, Dynlink, DynlinkLibrary, DynlinkSymbolAddr, Function,
    Instance, InstanceArgument, Linkage,
};

/// Item of a template, a generic function or a generic struct (class)
#[derive(Clone, Debug)]
pub enum TemplateItem {
    Function(Function),
    Class(Class),
}

impl TemplateItem {
    pub fn name(&self) -> &str {
        match self {
            TemplateItem::Function(function) => &function.name,
            TemplateItem::Class(class) => &class.name,
        }
    }

    pub fn generics(&self) -> &[String] {
        match self {
            TemplateItem::Function(function) => &function.generics,
            TemplateItem::Class(class) => &class.generics,
        }
    }

    pub fn wrapper_name(&self, index: usize) -> String {
        match self {
            TemplateItem::Function(function) => function.wrapper_name(index),
            TemplateItem::Class(class) => class.wrapper_name(index),
        }
    }
}

/// Types of the arguments of an instantiation, they are created from the arguments obtained from
/// the compiler, so they are the same types as the ones of the signatures (i.e: std::vec::Vec<i32>)
///
/// # Safety
/// `loader_impl` must be a valid loader implementation.
pub unsafe fn instance_types(loader_impl: OpaqueType, instance: &Instance) -> Vec<OpaqueType> {
    instance
        .args
        .iter()
        .map(|arg| unsafe { resolve_type(loader_impl, arg) })
        .collect()
}

#[repr(C)]
pub struct TemplateInterface {
    create: extern "C" fn(OpaqueType, OpaqueType) -> c_int,
    instantiate: extern "C" fn(OpaqueType, OpaqueType, OpaqueType, usize) -> OpaqueType,
    destroy: extern "C" fn(OpaqueType, OpaqueType),
}

/// Implementation of a template (template_impl), it contains the parsed generic function,
/// the crate where it has been compiled (with the instantiations requested at load time)
/// and the libraries of the instantiations compiled after load
pub struct TemplateImpl {
    template: TemplateItem,
    loader_impl: OpaqueType,
    dynlink: Dynlink,
    crate_name: String,
    library: PathBuf,
    linkage: Linkage,
    instances: Mutex<Vec<DynlinkLibrary>>,
    // Wrappers and instantiated functions or classes compiled at load time, indexed by their types
    loaded: HashMap<Vec<OpaqueType>, (String, TemplateItem)>,
    // Classes and class templates of the crate, the fields of the instantiations whose class
    // implements Clone can be set (i.e: the field inner: Inner<i64> of Outer<i64>)
    classes: Vec<Class>,
}

impl TemplateImpl {
    /// # Safety
    /// `loader_impl` must be a valid loader implementation.
    pub unsafe fn new(
        template: TemplateItem,
        loader_impl: OpaqueType,
        dynlink: &DynlinkLibrary,
        state: &CompilerState,
    ) -> Self {
        // The index of the wrapper is the position of the instantiation in the list
        let loaded = state
            .instantiations
            .iter()
            .enumerate()
            .filter(|(_, instantiation)| instantiation.template == template.name())
            .filter_map(|(index, _)| {
                let wrapper = template.wrapper_name(index);
                let instance = state.instances.get(&wrapper)?;
                let types = unsafe { instance_types(loader_impl, instance) };

                Some((types, (wrapper, instance.item.clone())))
            })
            .collect();

        TemplateImpl {
            template,
            loader_impl,
            dynlink: dynlink.instance,
            crate_name: state.crate_name.clone(),
            library: state.output.clone(),
            linkage: state.linkage,
            instances: Mutex::new(Vec::new()),
            loaded,
            classes: state
                .classes
                .iter()
                .chain(state.class_templates.iter())
                .cloned()
                .collect(),
        }
    }

    /// Compiles the instantiation into a new crate linked against the crate of the template,
    /// only crates with shared linkage can be linked against (see Linkage), it returns the
    /// wrapper of the instantiation and the instantiated function or class
    fn compile_instance(
        &self,
        args: &[InstanceArgument],
    ) -> Option<(DynlinkSymbolAddr, TemplateItem)> {
        if self.linkage != Linkage::Shared {
            eprintln!(
                "Rust Loader: The template {} cannot be instantiated after load, its crate is not shared",
                self.template.name()
            );
            return None;
        }

        let (library, mut signatures) = match compile_instance(
            &self.crate_name,
            &self.library,
            &self.template,
            args,
            &self.classes,
        ) {
            Ok(instance) => instance,
            Err(error) => {
                eprintln!(
                    "Rust Loader: {}\n{}\n{}",
                    error.err, error.errors, error.diagnostics
                );
                return None;
            }
        };

        // The crate of an instantiation compiled after load has only one wrapper
        let symbol_name = self.template.wrapper_name(0);

        let symbol = match library.symbol(&symbol_name) {
            Ok(symbol) => symbol,
            Err(error) => {
                eprintln!("Rust Loader: {}", error);
                return None;
            }
        };

        let item = signatures.remove(&symbol_name)?.item;

        // The library is kept until the template is destroyed, after its instances
        self.instances
            .lock()
            .expect("Unable to lock the instances of the template")
            .push(library);

        Some((symbol, item))
    }

    fn symbol(&self, symbol_name: &str) -> Option<DynlinkSymbolAddr> {
        let c_symbol_name = CString::new(symbol_name).ok()?;
        let mut symbol_address = std::mem::MaybeUninit::<DynlinkSymbolAddr>::uninit();

        let result = unsafe {
            crate::dynlink_symbol(
                self.dynlink,
                c_symbol_name.as_ptr(),
                symbol_address.as_mut_ptr(),
            )
        };

        if result == 0 {
            Some(unsafe { symbol_address.assume_init() })
        } else {
            None
        }
    }

    /// A class is an argument of the template if it is a Rust class of the crate of the template
    /// (i.e: Inner or the instantiation Cell<i64>), its type is the type of its objects
    fn class_argument(&self, klass: OpaqueType) -> Option<(InstanceArgument, OpaqueType)> {
        if klass.is_null() {
            return None;
        }

        let name = unsafe { c_string(class_name(klass)) }?;

        if unsafe { class_interface_get(klass) } != class_rs_singleton() as OpaqueType {
            eprintln!(
                "Rust Loader: The class {} cannot be an argument of the template {}, it is not a Rust class",
                name,
                self.template.name()
            );
            return None;
        }

        // TODO: The classes of other crates (i.e: loaded in another handle) need the crate
        // of the instantiation to depend on their crate too
        if class_crate(klass).as_deref() != Some(self.crate_name.as_str()) {
            eprintln!(
                "Rust Loader: The class {} cannot be an argument of the template {}, it does not belong to the crate of the template",
                name,
                self.template.name()
            );
            return None;
        }

        let t = unsafe { class_type(self.loader_impl, &name) };

        if t.is_null() {
            return None;
        }

        Some((InstanceArgument::Class(name), t))
    }

    /// The instantiation is identified by its types, the names of the arguments are the Rust
    /// syntax used for generating the instantiation (i.e: std::vec::Vec<i32> or Inner)
    fn instantiate_function(
        &self,
        args: Vec<InstanceArgument>,
        types: &[OpaqueType],
    ) -> OpaqueType {
        let TemplateItem::Function(template) = &self.template else {
            return std::ptr::null_mut();
        };

        // Name of the instantiation, it is the same as the Rust syntax (i.e: identity::<f64>)
        let names = args.iter().map(|arg| arg.name().to_owned()).collect();
        let name = template.instantiate(names).name;

        // The instantiations requested at load time are in the crate of the template,
        // otherwise the instantiation is compiled into a new crate
        let instance = match self.loaded.get(types) {
            Some((wrapper, TemplateItem::Function(signature))) => self
                .symbol(wrapper)
                .map(|symbol| (symbol, signature.clone())),
            Some(_) => None,
            None => self
                .compile_instance(&args)
                .and_then(|(symbol, item)| match item {
                    TemplateItem::Function(signature) => Some((symbol, signature)),
                    TemplateItem::Class(_) => None,
                }),
        };

        let (symbol, signature) = match instance {
            Some(instance) => instance,
            None => return std::ptr::null_mut(),
        };

        let register_func = unsafe {
            std::mem::transmute::<DynlinkSymbolAddr, unsafe extern "C" fn() -> *mut class::Function>(
                symbol,
            )
        };

        let function_impl = unsafe { register_func() } as OpaqueType;

        if function_impl.is_null() {
            return std::ptr::null_mut();
        }

        // The signature of the instantiation is obtained from the compiler
        let input = signature
            .args
            .iter()
            .map(|arg| FunctionInputSignature {
                name: arg.name.clone(),
                t: unsafe { resolve_type(self.loader_impl, arg) },
            })
            .collect::<Vec<_>>();

        let ret = unsafe { resolve_return_type(self.loader_impl, signature.ret.as_ref()) };

        let function_create = FunctionCreate {
            name,
            args_count: input.len(),
            function_impl,
            singleton: function_rs_singleton as OpaqueType,
        };

        unsafe { create_function_with_signature(function_create, ret, &input) }
    }

    /// The class of an instantiation is created from the struct of the instantiation, so its
    /// fields and methods have the types of the arguments
    fn instantiate_class(&self, args: Vec<InstanceArgument>, types: &[OpaqueType]) -> OpaqueType {
        let TemplateItem::Class(template) = &self.template else {
            return std::ptr::null_mut();
        };

        // The instantiations requested at load time are in the crate of the template,
        // otherwise the instantiation is compiled into a new crate
        let instance = match self.loaded.get(types) {
            Some((wrapper, TemplateItem::Class(instance))) => self
                .symbol(wrapper)
                .map(|symbol| (symbol, instance.clone())),
            Some(_) => None,
            None => self
                .compile_instance(&args)
                .and_then(|(symbol, item)| match item {
                    TemplateItem::Class(instance) => Some((symbol, instance)),
                    TemplateItem::Function(_) => None,
                }),
        };

        let (symbol, mut instance) = match instance {
            Some(instance) => instance,
            None => return std::ptr::null_mut(),
        };

        // Name of the instantiation, it is the same as the Rust type syntax (i.e: Point<i32>)
        let names = args.iter().map(InstanceArgument::name).collect::<Vec<_>>();
        instance.name = format!("{}<{}>", template.name, names.join(", "));

        let register_class = unsafe {
            std::mem::transmute::<DynlinkSymbolAddr, unsafe extern "C" fn() -> *mut class::Class>(
                symbol,
            )
        };

        let class_impl = unsafe { register_class() } as OpaqueType;

        if class_impl.is_null() {
            return std::ptr::null_mut();
        }

        unsafe {
            create_class(
                self.loader_impl,
                ClassCreate {
                    name: instance.name.clone(),
                    crate_name: self.crate_name.clone(),
                    class_impl,
                    singleton: class_rs_singleton as OpaqueType,
                    class_info: instance,
                },
            )
        }
    }
}

/// Copies a C string owned by MetaCall, it is None if it is null or not UTF-8
///
/// # Safety
/// `s` must be null or a valid C string.
unsafe fn c_string(s: *const std::os::raw::c_char) -> Option<String> {
    if s.is_null() {
        return None;
    }

    unsafe { CStr::from_ptr(s) }
        .to_str()
        .ok()
        .map(str::to_owned)
}

#[no_mangle]
extern "C" fn template_rs_interface_create(_tpl: OpaqueType, _tpl_impl: OpaqueType) -> c_int {
    0
}

/// Returns the instantiation as a value of the type of the template, which
/// holds the reference to it, only function and class templates are handled
#[no_mangle]
extern "C" fn template_rs_interface_instantiate(
    tpl: OpaqueType,
    tpl_impl: OpaqueType,
    args_p: OpaqueType,
    size: usize,
) -> OpaqueType {
    if tpl_impl.is_null() || (args_p.is_null() && size > 0) {
        return std::ptr::null_mut();
    }

    let template_impl = unsafe { &*(tpl_impl as *const TemplateImpl) };
    let args = unsafe { std::slice::from_raw_parts(args_p as *const TemplateArgument, size) };
    let mut instance_args = Vec::with_capacity(size);
    let mut types = Vec::with_capacity(size);

    for arg in args {
        // The values are copies owned by the instance, so the types and classes outlive it
        let argument = match unsafe { value_type_id(arg.value) } {
            TYPE_TYPE => {
                let t = unsafe { value_to_type(arg.value) };

                unsafe { c_string(type_name(t)) }.map(|name| (InstanceArgument::Type(name), t))
            }
            TYPE_CLASS => template_impl.class_argument(unsafe { value_to_class(arg.value) }),
            TYPE_TEMPLATE => {
                eprintln!(
                    "Rust Loader: The template {} cannot be instantiated with a template, Rust has no higher-kinded types",
                    template_impl.template.name()
                );
                None
            }
            id => {
                // TODO: Constants for const generics
                eprintln!(
                    "Rust Loader: The template {} cannot be instantiated with a value of type {}, only types and classes are supported",
                    template_impl.template.name(),
                    unsafe { c_string(type_id_name(id)) }.unwrap_or_default()
                );
                None
            }
        };

        match argument {
            Some((instance_arg, t)) => {
                instance_args.push(instance_arg);
                types.push(t);
            }
            None => return std::ptr::null_mut(),
        }
    }

    match unsafe { template_type(tpl) } {
        TYPE_FUNCTION => {
            let f = template_impl.instantiate_function(instance_args, &types);

            if f.is_null() {
                return std::ptr::null_mut();
            }

            let v = unsafe { value_create_function(f) };

            if v.is_null() {
                // The function has no references yet, so it is destroyed
                unsafe { function_destroy(f) };
            }

            v
        }
        TYPE_CLASS => {
            let c = template_impl.instantiate_class(instance_args, &types);

            if c.is_null() {
                return std::ptr::null_mut();
            }

            let v = unsafe { value_create_class(c) };

            if v.is_null() {
                // The class has no references yet, so it is destroyed
                unsafe { class_destroy(c) };
            }

            v
        }
        _ => std::ptr::null_mut(),
    }
}

#[no_mangle]
extern "C" fn template_rs_interface_destroy(_tpl: OpaqueType, tpl_impl: OpaqueType) {
    if !rs_loader_destroyed() && !tpl_impl.is_null() {
        unsafe {
            let template_impl = Box::from_raw(tpl_impl as *mut TemplateImpl);
            drop(template_impl);
        }
    }
}

#[no_mangle]
pub extern "C" fn template_rs_singleton() -> *const TemplateInterface {
    static SINGLETON: TemplateInterface = TemplateInterface {
        create: template_rs_interface_create,
        instantiate: template_rs_interface_instantiate,
        destroy: template_rs_interface_destroy,
    };

    &SINGLETON
}

/// Registers the template in the context, the value holds the reference
/// to the template, so it is destroyed along with the context
///
/// # Safety
/// `ctx` must be a valid MetaCall context and `tpl` must be a valid template.
pub unsafe fn register_template(ctx: OpaqueType, tpl: OpaqueType) -> c_int {
    let sp = context_scope(ctx);
    let v = value_create_template(tpl);

    if v.is_null() {
        return 1;
    }

    let result = scope_define(sp, template_name(tpl) as *mut std::os::raw::c_char, v);

    if result != 0 {
        value_type_destroy(v);
    }

    result
}
