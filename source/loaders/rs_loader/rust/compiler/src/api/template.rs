use std::{
    collections::HashMap,
    ffi::{CStr, CString},
    os::raw::c_int,
    path::PathBuf,
    sync::Mutex,
};

use super::*;
use crate::wrapper::class;
use crate::{
    compile_instance, CompilerState, Dynlink, DynlinkLibrary, DynlinkSymbolAddr, Function,
    Instance, Linkage,
};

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
    template: Function,
    loader_impl: OpaqueType,
    dynlink: Dynlink,
    crate_name: String,
    library: PathBuf,
    linkage: Linkage,
    instances: Mutex<Vec<DynlinkLibrary>>,
    // Wrappers and signatures of the instantiations compiled at load time, indexed by their types
    loaded: HashMap<Vec<OpaqueType>, (String, Function)>,
}

impl TemplateImpl {
    /// # Safety
    /// `loader_impl` must be a valid loader implementation.
    pub unsafe fn new(
        template: Function,
        loader_impl: OpaqueType,
        dynlink: &DynlinkLibrary,
        state: &CompilerState,
    ) -> Self {
        // The index of the wrapper is the position of the instantiation in the list
        let loaded = state
            .instantiations
            .iter()
            .enumerate()
            .filter(|(_, instantiation)| instantiation.template == template.name)
            .filter_map(|(index, _)| {
                let wrapper = template.wrapper_name(index);
                let instance = state.instances.get(&wrapper)?;
                let types = unsafe { instance_types(loader_impl, instance) };

                Some((types, (wrapper, instance.signature.clone())))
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
        }
    }

    /// Compiles the instantiation into a new crate linked against the crate of the template,
    /// only crates with shared linkage can be linked against (see Linkage), it returns the
    /// wrapper of the instantiation and its signature
    fn compile_instance(&self, types: &[String]) -> Option<(DynlinkSymbolAddr, Function)> {
        if self.linkage != Linkage::Shared {
            eprintln!(
                "Rust Loader: The template {} cannot be instantiated after load, its crate is not shared",
                self.template.name
            );
            return None;
        }

        let (library, mut signatures) =
            match compile_instance(&self.crate_name, &self.library, &self.template, types) {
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

        let signature = signatures.remove(&symbol_name)?.signature;

        // The library is kept until the template is destroyed, after its instances
        self.instances
            .lock()
            .expect("Unable to lock the instances of the template")
            .push(library);

        Some((symbol, signature))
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

    /// The instantiation is identified by its types, the names of the types are the Rust
    /// syntax used for generating the instantiation (i.e: std::vec::Vec<i32>)
    fn instantiate_function(&self, names: Vec<String>, types: &[OpaqueType]) -> OpaqueType {
        // Name of the instantiation, it is the same as the Rust syntax (i.e: identity::<f64>)
        let name = self.template.instantiate(names.clone()).name;

        // The instantiations requested at load time are in the crate of the template,
        // otherwise the instantiation is compiled into a new crate
        let instance = match self.loaded.get(types) {
            Some((wrapper, signature)) => self
                .symbol(wrapper)
                .map(|symbol| (symbol, signature.clone())),
            None => self.compile_instance(&names),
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
    let mut names = Vec::with_capacity(size);
    let mut types = Vec::with_capacity(size);

    for arg in args {
        // TODO: Template arguments (nested templates) are not supported yet
        if arg.kind != TEMPLATE_ARGUMENT_TYPE {
            return std::ptr::null_mut();
        }

        let name = unsafe { type_name(arg.value) };

        if name.is_null() {
            return std::ptr::null_mut();
        }

        match unsafe { CStr::from_ptr(name) }.to_str() {
            Ok(name) => names.push(name.to_owned()),
            Err(_) => return std::ptr::null_mut(),
        }

        types.push(arg.value);
    }

    match unsafe { template_type(tpl) } {
        TYPE_FUNCTION => {
            let f = template_impl.instantiate_function(names, &types);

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
        // TODO: Generic structs (class templates) are not supported yet
        TYPE_CLASS => std::ptr::null_mut(),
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
