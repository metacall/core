use crate::api::{
    add_template_parameter, class_rs_singleton, const_value, create_class, create_template,
    function_rs_singleton, register_existing_class, register_existing_function, register_function,
    register_template, resolve_return_type, resolve_type, template_instantiate,
    template_rs_singleton, value_create_class, value_create_type, value_to_class,
    value_to_function, value_type_destroy, ClassCreate, FunctionCreate, FunctionInputSignature,
    FunctionRegistration, OpaqueType, TemplateArgument, TemplateImpl, TemplateItem, TYPE_CLASS,
    TYPE_FUNCTION,
};
use crate::wrapper::class;
use crate::{
    Class, CompilerState, DynlinkLibrary, Function, FunctionType, Generic, Instance,
    InstanceParameter,
};
use std::collections::HashMap;
use std::ffi::CString;
use std::os::raw::c_int;

fn function_create(
    loader_impl: OpaqueType,
    func: &Function,
    dynlink: &DynlinkLibrary,
) -> FunctionCreate {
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
        loader_impl,
    }
}

/// Instantiates a template through the template interface, the instantiation
/// itself (name, implementation and signature) is done by TemplateImpl, it returns
/// a value owned by the template (cached), so it must not be destroyed, the arguments are the
/// ones of the instantiation obtained from the compiler, the arguments whose type is a class are
/// passed as the class (@classes), as it is done when instantiating after load, and the constants
/// as values of the type registered for the type of their parameter
fn instantiate_template(
    loader_impl: OpaqueType,
    template: &TemplateItem,
    instance: &Instance,
    tpl: OpaqueType,
    classes: &HashMap<String, OpaqueType>,
) -> OpaqueType {
    assert_eq!(
        template.generics().len(),
        instance.args.len(),
        "Template {} expects {} arguments, got {}",
        template.name(),
        template.generics().len(),
        instance.args.len()
    );

    let names: Vec<CString> = template
        .generics()
        .iter()
        .map(|generic| CString::new(generic.name()).unwrap())
        .collect();

    let mut args = template
        .generics()
        .iter()
        .zip(&instance.args)
        .zip(&names)
        .map(|((generic, arg), name)| {
            let value = match (generic, arg) {
                (Generic::Type { .. }, InstanceParameter::Type(param)) => match &param.ty {
                    FunctionType::Class(class) => unsafe {
                        value_create_class(*classes.get(class).unwrap_or_else(|| {
                            panic!(
                                "The class {} of the instantiation of {} is not loaded",
                                class,
                                template.name()
                            )
                        }))
                    },
                    _ => {
                        let t = unsafe { resolve_type(loader_impl, param) };

                        assert!(
                            !t.is_null(),
                            "failed to resolve metacall type {}",
                            param.rust_type
                        );

                        unsafe { value_create_type(t) }
                    }
                },
                (Generic::Const { ty, .. }, InstanceParameter::Const(value)) => unsafe {
                    const_value(loader_impl, ty, value)
                },
                _ => panic!(
                    "The argument {} of the instantiation of {} does not match its parameter {}",
                    arg.name(),
                    template.name(),
                    generic.name()
                ),
            };

            assert!(
                !value.is_null(),
                "failed to create the argument {} of the instantiation of {}",
                arg.name(),
                template.name()
            );

            TemplateArgument {
                name: name.as_ptr(),
                value,
            }
        })
        .collect::<Vec<_>>();

    let v = unsafe { template_instantiate(tpl, args.as_mut_ptr(), args.len()) };

    // The template keeps its own copy of the arguments
    for arg in args {
        unsafe { value_type_destroy(arg.value) };
    }

    v
}

fn class_create(class: &Class, dynlink: &DynlinkLibrary, crate_name: &str) -> ClassCreate {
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
        crate_name: crate_name.to_owned(),
        class_impl,
        singleton: class_rs_singleton as OpaqueType,
        class_info: class.clone(),
    }
}

/// Registers the template of a generic function or struct (class) in the context, the
/// template value registered in the context owns the template
fn register_generic(
    loader_impl: OpaqueType,
    ctx: OpaqueType,
    dynlink: &DynlinkLibrary,
    state: &CompilerState,
    item: TemplateItem,
    kind: c_int,
) -> OpaqueType {
    let name = item.name().to_owned();
    let generics = item.generics().to_vec();

    let template_impl = Box::into_raw(Box::new(unsafe {
        TemplateImpl::new(loader_impl, item, dynlink, state)
    })) as OpaqueType;

    let tpl = unsafe {
        create_template(
            &name,
            kind,
            template_impl,
            template_rs_singleton as OpaqueType,
        )
    };

    if tpl.is_null() {
        // The template interface is not called if the creation fails, so the implementation must be released here
        drop(unsafe { Box::from_raw(template_impl as *mut TemplateImpl) });

        panic!("Failed to create template {}", name);
    }

    for generic in &generics {
        let result = unsafe { add_template_parameter(tpl, generic.name()) };

        assert_eq!(
            result,
            0,
            "Failed to add generic parameter {} to {}",
            generic.name(),
            name
        );
    }

    let result = unsafe { register_template(ctx, tpl) };

    assert_eq!(result, 0, "Failed to register template {}", name);

    tpl
}

/// Instantiates the templates requested at load time and registers the instantiations in the
/// context by their name (i.e: identity::<i32> or Point<i32>), they are instantiated in the order
/// of the list, where the nested instantiations go first (i.e: Inner<i64, i64> before
/// Recursive<i32, Inner<i64, i64>>), so the classes of the arguments exist (@classes)
fn instantiate_loaded(
    loader_impl: OpaqueType,
    ctx: OpaqueType,
    state: &CompilerState,
    templates: &HashMap<String, (TemplateItem, OpaqueType)>,
    classes: &mut HashMap<String, OpaqueType>,
) {
    // The index of the wrapper is the position of the instantiation in the list
    for (index, instantiation) in state.instantiations.iter().enumerate() {
        let (template, tpl) = templates.get(&instantiation.template).unwrap_or_else(|| {
            panic!(
                "Template {} of the instantiation with types {:?} not found",
                instantiation.template, instantiation.types
            )
        });

        let instance = state
            .instances
            .get(&template.wrapper_name(index))
            .unwrap_or_else(|| {
                panic!(
                    "Instantiation of template {} with types {:?} not found",
                    template.name(),
                    instantiation.types
                )
            });

        let instance_value = instantiate_template(loader_impl, template, instance, *tpl, classes);

        assert!(
            !instance_value.is_null(),
            "Failed to instantiate template {} with types {:?}",
            template.name(),
            instantiation.types
        );

        match template {
            TemplateItem::Function(_) => unsafe {
                register_existing_function(ctx, value_to_function(instance_value))
            },
            TemplateItem::Class(_) => {
                let klass = unsafe { value_to_class(instance_value) };

                unsafe { register_existing_class(ctx, klass) };

                // The name of the class as the compiler names the arguments of the instantiations
                // which use it (i.e: Inner<i64, i64>), see class_name in middle.rs
                let args = instance
                    .args
                    .iter()
                    .map(InstanceParameter::name)
                    .collect::<Vec<_>>();

                classes.insert(format!("{}<{}>", template.name(), args.join(", ")), klass);
            }
        }
    }
}

pub fn register(
    loader_impl: OpaqueType,
    state: &CompilerState,
    dynlink: &DynlinkLibrary,
    ctx: OpaqueType,
) {
    for func in state.functions.iter() {
        let function_registration = FunctionRegistration {
            ctx,
            function_create: function_create(loader_impl, func, dynlink),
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

    // Register classes, before the instantiations as they can be arguments of the templates
    let mut classes = HashMap::new();

    for class in state.classes.iter() {
        let create = class_create(class, dynlink, &state.crate_name);

        unsafe {
            let klass = create_class(loader_impl, create);
            register_existing_class(ctx, klass);
            classes.insert(class.name.clone(), klass);
        }
    }

    // Register templates
    let mut templates = HashMap::new();

    for template in state.templates.iter() {
        let item = TemplateItem::Function(template.clone());
        let tpl = register_generic(
            loader_impl,
            ctx,
            dynlink,
            state,
            item.clone(),
            TYPE_FUNCTION,
        );

        templates.insert(template.name.clone(), (item, tpl));
    }

    for class in state.class_templates.iter() {
        let item = TemplateItem::Class(class.clone());
        let tpl = register_generic(loader_impl, ctx, dynlink, state, item.clone(), TYPE_CLASS);

        templates.insert(class.name.clone(), (item, tpl));
    }

    instantiate_loaded(loader_impl, ctx, state, &templates, &mut classes);
}
