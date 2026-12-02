use crate::api::ClassRegistration;
use crate::api::{
    add_template_parameter, class_rs_singleton, create_template, function_rs_singleton,
    instance_types, register_class, register_existing_function, register_function,
    register_template, resolve_return_type, resolve_type, template_instantiate,
    template_rs_singleton, value_to_function, ClassCreate, FunctionCreate, FunctionInputSignature,
    FunctionRegistration, OpaqueType, TemplateArgument, TemplateImpl, TEMPLATE_ARGUMENT_TYPE,
    TYPE_FUNCTION,
};
use crate::wrapper::class;
use crate::{Class, CompilerState, DynlinkLibrary, Function, Instance};
use std::ffi::CString;

fn function_create(func: &Function, dynlink: &DynlinkLibrary) -> FunctionCreate {
    let name = func.name.clone();
    let args_count = func.args.len();
    let register_func_name = format!("rs_loader_impl_register_fn_{}", name);
    let register_func: unsafe extern "C" fn() -> *mut class::Function = unsafe {
        std::mem::transmute(
            dynlink
                .symbol(&register_func_name[..])
                .unwrap_or_else(|_| panic!("Unable to find register function {}", name)),
        )
    };
    let function_impl = unsafe { register_func() } as OpaqueType;

    FunctionCreate {
        name,
        args_count,
        function_impl,
        singleton: function_rs_singleton as OpaqueType,
    }
}

/// Instantiates a template through the template interface, the instantiation
/// itself (name, implementation and signature) is done by TemplateImpl, it returns
/// a value owned by the template (cached), so it must not be destroyed, the types
/// are the arguments of the instantiation obtained from the compiler
fn instantiate_template(
    template: &Function,
    instance: &Instance,
    tpl: OpaqueType,
    loader_impl: OpaqueType,
) -> OpaqueType {
    let types = unsafe { instance_types(loader_impl, instance) };

    assert_eq!(
        template.generics.len(),
        types.len(),
        "Template {} expects {} types, got {}",
        template.name,
        template.generics.len(),
        types.len()
    );

    let names: Vec<CString> = template
        .generics
        .iter()
        .map(|generic| CString::new(generic.as_str()).unwrap())
        .collect();

    let mut args = template
        .generics
        .iter()
        .enumerate()
        .map(|(index, _)| {
            assert!(
                !types[index].is_null(),
                "failed to resolve metacall type {}",
                instance.args[index].rust_type
            );

            TemplateArgument {
                name: names[index].as_ptr(),
                kind: TEMPLATE_ARGUMENT_TYPE,
                value: types[index],
            }
        })
        .collect::<Vec<_>>();

    unsafe { template_instantiate(tpl, args.as_mut_ptr(), args.len()) }
}

fn class_create(class: &Class, dynlink: &DynlinkLibrary) -> ClassCreate {
    let name = class.name.clone();
    let register_func_name = format!("rs_loader_impl_register_class_{}", name);
    let register_func: unsafe extern "C" fn() -> *mut class::Class = unsafe {
        std::mem::transmute(
            dynlink
                .symbol(&register_func_name[..])
                .unwrap_or_else(|_| panic!("Unable to find register function {}", name)),
        )
    };
    let class_impl = unsafe { register_func() } as OpaqueType;

    ClassCreate {
        name,
        class_impl,
        singleton: class_rs_singleton as OpaqueType,
        class_info: class.clone(),
    }
}

pub fn register(
    state: &CompilerState,
    dynlink: &DynlinkLibrary,
    loader_impl: OpaqueType,
    ctx: OpaqueType,
) {
    for func in state.functions.iter() {
        let function_registration = FunctionRegistration {
            ctx,
            function_create: function_create(func, dynlink),
            ret: unsafe { resolve_return_type(loader_impl, func.ret.as_ref()) },
            input: func
                .args
                .iter()
                .map(|param| FunctionInputSignature {
                    name: param.name.clone(),
                    t: unsafe { resolve_type(loader_impl, param) },
                })
                .collect(),
            template: None,
        };

        register_function(function_registration);
    }

    for template in state.templates.iter() {
        let template_impl = Box::into_raw(Box::new(unsafe {
            TemplateImpl::new(template.clone(), loader_impl, dynlink, state)
        })) as OpaqueType;

        let tpl = unsafe {
            create_template(
                &template.name,
                TYPE_FUNCTION,
                template_impl,
                template_rs_singleton as OpaqueType,
            )
        };

        if tpl.is_null() {
            // The template interface is not called if the creation fails, so the implementation must be released here
            drop(unsafe { Box::from_raw(template_impl as *mut TemplateImpl) });

            panic!("Failed to create template {}", template.name);
        }

        for generic in &template.generics {
            let result = unsafe { add_template_parameter(tpl, generic) };

            assert_eq!(
                result, 0,
                "Failed to add generic parameter {} to {}",
                generic, template.name
            );
        }

        // The template value registered in the context owns the template
        let result = unsafe { register_template(ctx, tpl) };

        assert_eq!(result, 0, "Failed to register template {}", template.name);

        // The index of the wrapper is the position of the instantiation in the list
        for (index, instantiation) in state
            .instantiations
            .iter()
            .enumerate()
            .filter(|(_, instantiation)| instantiation.template == template.name)
        {
            let instance = state
                .instances
                .get(&template.wrapper_name(index))
                .unwrap_or_else(|| {
                    panic!(
                        "Instantiation of template {} with types {:?} not found",
                        template.name, instantiation.types
                    )
                });

            let instance = instantiate_template(template, instance, tpl, loader_impl);

            assert!(
                !instance.is_null(),
                "Failed to instantiate template {} with types {:?}",
                template.name,
                instantiation.types
            );

            unsafe {
                register_existing_function(ctx, value_to_function(instance));
            }
        }
    }

    // Register classes
    for class in state.classes.iter() {
        let class_registration = ClassRegistration {
            ctx,
            loader_impl,
            class_create: class_create(class, dynlink),
        };

        register_class(class_registration);
    }
}
