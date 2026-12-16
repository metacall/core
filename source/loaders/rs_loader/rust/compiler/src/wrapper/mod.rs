pub mod class;
use super::{
    config::Input, rustc_span::FileName::Custom, CompilerCallbacks, Function, FunctionParameter,
    FunctionType, Mutability, Reference, Source,
};
use crate::api::TemplateItem;
use crate::TemplateInstantiation;
use std::fs::File;
use std::io::Write;

/// The functions and methods which return a value of a class (i.e: Inner) return an instance,
/// the loader creates the object with the class of the return type of the signature
fn returns_object(func: &Function) -> bool {
    matches!(
        func.ret.as_ref().map(|ret| &ret.ty),
        Some(FunctionType::Class(_))
    )
}

/// Constructor of the runtime function of a function (Function::new or Function::new_object)
fn function_constructor(func: &Function) -> &'static str {
    if returns_object(func) {
        "new_object"
    } else {
        "new"
    }
}

/// Suffix of the builder of a method (i.e: add_method or add_method_object)
fn object_suffix(method: &Function) -> &'static str {
    if returns_object(method) {
        "_object"
    } else {
        ""
    }
}

/// The receiver of the method is mutable (&mut self)
fn mutable_receiver(method: &Function) -> bool {
    method.args.first().is_some_and(|arg| {
        matches!(arg.ty, FunctionType::This)
            && matches!(
                (&arg.reference, &arg.mutability),
                (Reference::Yes, Mutability::Yes)
            )
    })
}

/// Builder of a method (i.e: add_method, add_method_object, add_method_mut or add_method_object_mut)
fn method_builder(method: &Function) -> String {
    format!(
        "add_method{}{}",
        object_suffix(method),
        if mutable_receiver(method) { "_mut" } else { "" }
    )
}

/// Wrapper of an argument whose type is a class and the expression which passes it to the function,
/// by value the value of the object is cloned, by reference it is borrowed (i.e: ObjectRef<_> and
/// &*arg0 for &Inner), it is None for the other arguments
fn object_arg(module: &str, param: &FunctionParameter, arg: &str) -> Option<(String, String)> {
    if !matches!(param.ty, FunctionType::Class(_)) {
        return None;
    }

    Some(match (&param.reference, &param.mutability) {
        (Reference::No, _) => (
            format!("{arg}: {module}ObjectValue<_>"),
            format!("{arg}.into_inner()"),
        ),
        (Reference::Yes, Mutability::No) => {
            (format!("{arg}: {module}ObjectRef<_>"), format!("&*{arg}"))
        }
        (Reference::Yes, Mutability::Yes) => (
            format!("mut {arg}: {module}ObjectMut<_>"),
            format!("&mut *{arg}"),
        ),
    })
}

/// Callable registered in the runtime for a function, method or constructor (@callee), when an
/// argument is a class the arguments are forwarded by a closure which converts them (i.e:
/// |arg0, arg1: ObjectRef<_>| f(arg0, &*arg1)), the other types are inferred from the call,
/// @receiver is the type of self for the methods (i.e: Outer), borrowed mutably for &mut self
fn generate_callable(
    module: &str,
    callee: &str,
    func: &Function,
    receiver: Option<&str>,
) -> String {
    let params = func
        .args
        .iter()
        .filter(|arg| !matches!(arg.ty, FunctionType::This))
        .collect::<Vec<_>>();

    if !params
        .iter()
        .any(|param| matches!(param.ty, FunctionType::Class(_)))
    {
        return callee.to_owned();
    }

    let mut args = Vec::new();
    let mut exprs = Vec::new();

    if let Some(receiver) = receiver {
        let mutability = if mutable_receiver(func) { "mut " } else { "" };

        args.push(format!("receiver: &{mutability}{receiver}"));
        exprs.push("receiver".to_owned());
    }

    for (index, param) in params.iter().enumerate() {
        let arg = format!("arg{index}");

        match object_arg(module, param, &arg) {
            Some((decl, expr)) => {
                args.push(decl);
                exprs.push(expr);
            }
            None => {
                args.push(arg.clone());
                exprs.push(arg);
            }
        }
    }

    format!("|{}| {}({})", args.join(", "), callee, exprs.join(", "))
}

fn generate_function_wrapper(functions: &[Function]) -> String {
    let mut ret = String::new();
    for func in functions {
        ret.push_str(&format!(
            "#[unsafe(no_mangle)]\npub unsafe extern \"C\" fn rs_loader_impl_register_fn_{}() -> *mut Function {{\n",
            func.name
        ));
        if func.generics.is_empty() {
            ret.push_str(&format!(
                "\tlet f = Function::{}({});\n",
                function_constructor(func),
                generate_callable("", &func.name, func, None)
            ));

            ret.push_str("\tBox::into_raw(Box::new(f))\n");
        } else {
            ret.push_str("\tstd::ptr::null_mut()\n");
        }
        //ret.push_str(&format!("\tlet f = Function::new({});\n", func.name));
        //ret.push_str("\tBox::into_raw(Box::new(f))\n}\n");
        ret.push_str("}\n");
    }
    ret
}

/// The instantiation (i.e: identity::<f64>) is a function item, rustc obtains its signature
/// from the template declaration, so only the template arguments are written in the wrapper,
/// the type parameters whose argument is a class are classes in @template (i.e: identity::<Inner>)
fn generate_instantiated_function_wrapper(
    template: &Function,
    types: &[String],
    index: usize,
) -> String {
    let callee = format!("{}::<{}>", template.name, types.join(", "));

    format!(
        "#[unsafe(no_mangle)]\n\
        pub unsafe extern \"C\" fn {wrapper_name}() -> *mut Function {{\n\
            let f = Function::{constructor}({callable});\n\
            Box::into_raw(Box::new(f))\n\
        }}\n",
        wrapper_name = template.wrapper_name(index),
        constructor = function_constructor(template),
        callable = generate_callable("", &callee, template, None),
    )
}

/// Runtime module (class.rs) of the crates of files and memory scripts, it is public so the
/// crates of the instantiations of their templates use it instead of compiling their own
const METACALL_CLASS_MODULE: &str = "#[doc(hidden)]\npub mod metacall_class;\n";

/// Import of the runtime in the wrapper, all the wrappers (@content) use it, a crate with only
/// templates has no wrappers (the templates are registered when they are instantiated), so the
/// runtime is not imported for avoiding the unused import warning
fn metacall_class_import(content: &str) -> &'static str {
    if content.is_empty() {
        ""
    } else {
        "use metacall_class::*;\n"
    }
}

/// Generates the crate of an instantiation compiled after load (i.e: identity::<f32>), it links
/// against the crate of the template (@crate_name) and uses its runtime (metacall_class), the
/// template is monomorphized in this crate
pub(crate) fn generate_instance_wrapper(
    crate_name: &str,
    template: &Function,
    types: &[String],
) -> String {
    let module = format!("{}::metacall_class::", crate_name);
    let callee = format!("{}::{}::<{}>", crate_name, template.name, types.join(", "));

    // The type parameters whose argument is a class are classes in @template (i.e: identity::<Inner>)
    format!(
        "#[unsafe(no_mangle)]\n\
        pub unsafe extern \"C\" fn {wrapper_name}() -> *mut {module}Function {{\n\
            let f = {module}Function::{constructor}({callable});\n\
            Box::into_raw(Box::new(f))\n\
        }}\n",
        // The crate of an instantiation compiled after load has only one wrapper
        wrapper_name = template.wrapper_name(0),
        module = module,
        constructor = function_constructor(template),
        callable = generate_callable(&module, &callee, template, None),
    )
}

/// Generates the getter and setter of an attribute, the attributes whose type is a class (i.e: the
/// field inner of Outer) are child objects which view the field, so the projections are generated,
/// they can only be set when the class implements Clone (@classes are the classes of the crate)
fn generate_attribute(attr: &crate::Attribute, classes: &[crate::Class]) -> String {
    match &attr.ty.ty {
        FunctionType::Class(name) => format!(
            "\t\t.{builder}(\"{name}\", |f| &f.{name}, |f| &mut f.{name})\n",
            builder = if classes
                .iter()
                .any(|class| class.name == crate::class_base_name(name) && class.clone)
            {
                "add_attribute_object"
            } else {
                "add_attribute_object_readonly"
            },
            name = attr.name
        ),
        // The value is cloned, so the fields which are not Copy (i.e: String) can be read
        _ => format!(
            "\t\t.add_attribute_getter(\"{name}\", |f| ::core::clone::Clone::clone(&f.{name}))\n\
            \t\t.add_attribute_setter(\"{name}\", |val, f| f.{name} = val)\n",
            name = attr.name
        ),
    }
}

/// Generates the wrapper which builds a class (@symbol), @path is the Rust path of the struct
/// (i.e: Point or crate::Point::<i32>) and @module the path of the runtime (metacall_class)
fn generate_class_builder(
    symbol: &str,
    module: &str,
    path: &str,
    class: &crate::Class,
    classes: &[crate::Class],
) -> String {
    let mut ret = String::new();

    ret.push_str(&format!(
        "#[unsafe(no_mangle)]\npub unsafe extern \"C\" fn {}() -> *mut {}Class {{\n",
        symbol, module
    ));
    ret.push_str(&format!(
        "\tlet class = {}Class::builder::<{}>()\n",
        module, path
    ));

    // Set constructor
    if let Some(ctor) = &class.constructor {
        ret.push_str(&format!(
            "\t\t.set_constructor({})\n",
            generate_callable(module, &format!("{}::new", path), ctor, None)
        ));
    } else {
        println!(
            "Rust Loader: Class {} does not contain a constructor",
            class.name
        );
    }

    // Set attributes
    for attr in &class.attributes {
        ret.push_str(&generate_attribute(attr, classes));
    }

    // Set methods
    for method in &class.methods {
        ret.push_str(&format!(
            "\t\t.{}(\"{}\", {})\n",
            method_builder(method),
            method.name,
            generate_callable(
                module,
                &format!("{}::{}", path, method.name),
                method,
                Some(path)
            )
        ));
    }

    // Set static methods
    for method in &class.static_methods {
        ret.push_str(&format!(
            "\t\t.add_class_method{}(\"{}\", {})\n",
            object_suffix(method),
            method.name,
            generate_callable(module, &format!("{}::{}", path, method.name), method, None)
        ));
    }

    // No need to set destructor
    ret.push_str("\t\t.build();\n");
    ret.push_str("\tBox::into_raw(Box::new(class))\n}\n");

    ret
}

/// Generates the builders of the classes, @all are the classes and the class templates of the crate
fn generate_class_wrapper(classes: &[crate::Class], all: &[crate::Class]) -> String {
    classes
        .iter()
        .map(|class| {
            generate_class_builder(
                &format!("rs_loader_impl_register_class_{}", class.name),
                "",
                &class.name,
                class,
                all,
            )
        })
        .collect()
}

/// Generates the crate of an instantiation of a class template compiled after load (i.e: Point<i32>),
/// it links against the crate of the template (@crate_name) and uses its runtime (metacall_class)
pub(crate) fn generate_class_instance_wrapper(
    crate_name: &str,
    class: &crate::Class,
    types: &[String],
    classes: &[crate::Class],
) -> String {
    // The crate of an instantiation compiled after load has only one wrapper
    generate_class_builder(
        &class.wrapper_name(0),
        &format!("{}::metacall_class::", crate_name),
        &format!("{}::{}::<{}>", crate_name, class.name, types.join(", ")),
        class,
        classes,
    )
}

fn generate_function_wrapper_for_package(functions: &[Function]) -> String {
    let mut ret = String::new();
    for func in functions {
        ret.push_str(&format!(
            "#[unsafe(no_mangle)]\npub unsafe extern \"C\" fn rs_loader_impl_register_fn_{}() -> *mut Function {{\n",
            func.name
        ));
        ret.push_str(&format!(
            "\tlet f = Function::{}({});\n",
            function_constructor(func),
            generate_callable("", &format!("metacall_package::{}", func.name), func, None)
        ));
        ret.push_str("\tBox::into_raw(Box::new(f))\n}\n");
    }
    ret
}
fn generate_class_wrapper_for_package(classes: &[crate::Class]) -> String {
    let mut ret = String::new();
    for class in classes {
        ret.push_str(&format!(
            "#[unsafe(no_mangle)]\npub unsafe extern \"C\" fn rs_loader_impl_register_class_{}() -> *mut Class {{\n",
            class.name
        ));
        ret.push_str(&format!(
            "\tuse metacall_package::*;\nlet class = Class::builder::<{}>()\n",
            class.name
        ));

        // Set constructor
        if let Some(ctor) = &class.constructor {
            ret.push_str(&format!(
                "\t\t.set_constructor({})\n",
                generate_callable("", &format!("{}::new", class.name), ctor, None)
            ));
        } else {
            println!(
                "Rust Loader: Class {} does not contain a constructor",
                class.name
            );
        }

        // Set attributes
        for attr in &class.attributes {
            ret.push_str(&generate_attribute(attr, classes));
        }

        // Set methods
        for method in &class.methods {
            ret.push_str(&format!(
                "\t\t.{}(\"{}\", {})\n",
                method_builder(method),
                method.name,
                generate_callable(
                    "",
                    &format!("{}::{}", class.name, method.name),
                    method,
                    Some(&class.name)
                )
            ));
        }

        // Set static methods
        for method in &class.static_methods {
            ret.push_str(&format!(
                "\t\t.add_class_method{}(\"{}\", {})\n",
                object_suffix(method),
                method.name,
                generate_callable(
                    "",
                    &format!("{}::{}", class.name, method.name),
                    method,
                    None
                )
            ));
        }

        // No need to set destructor
        ret.push_str("\t\t.build();\n");
        ret.push_str("\tBox::into_raw(Box::new(class))\n}\n");
    }
    ret
}
pub fn generate_wrapper(
    callbacks: CompilerCallbacks,
    instantiations: &[(TemplateInstantiation, TemplateItem, Vec<String>)],
) -> std::io::Result<CompilerCallbacks> {
    match callbacks.source.source {
        Source::Package { ref path } => {
            let mut content = String::new();
            let function_wrapper = generate_function_wrapper_for_package(&callbacks.functions);
            content.push_str(&function_wrapper);
            let class_wrapper = generate_class_wrapper_for_package(&callbacks.classes);
            content.push_str(&class_wrapper);

            // Create metacall_class file
            let temp_dir = callbacks.destination.clone();
            let mut class_file = File::create(temp_dir.join("metacall_class.rs"))?;
            let bytes = include_bytes!("class.rs");
            class_file.write_all(bytes)?;

            let mut wrapper_file = std::fs::OpenOptions::new()
                .append(true)
                .open(temp_dir.join("metacall_wrapped_package.rs"))?;

            // Include class module
            wrapper_file.write_all(b"mod metacall_class;\n")?;
            wrapper_file.write_all(metacall_class_import(&content).as_bytes())?;
            wrapper_file.write_all(content.as_bytes())?;

            let mut source = Source::build_with_crate_name(
                Source::Package {
                    path: path.to_path_buf(),
                },
                callbacks.source.crate_name.clone(),
            );
            source.output = callbacks.source.output;

            // Construct new callback
            Ok(CompilerCallbacks {
                source,
                is_parsing: false,
                ..callbacks
            })
        }
        _ => {
            // The classes and the class templates, the instantiations of a class template are classes
            let classes = callbacks.all_classes();
            let mut content = String::new();
            let function_wrapper = generate_function_wrapper(&callbacks.functions);
            content.push_str(&function_wrapper);

            // The index of the wrapper is the position of the instantiation in the list, the
            // templates have the type parameters whose argument is a class substituted
            for (index, (_, template, types)) in instantiations.iter().enumerate() {
                match template {
                    TemplateItem::Function(function) => content.push_str(
                        &generate_instantiated_function_wrapper(function, types, index),
                    ),
                    // The instantiation of a class template (i.e: Point::<i32>) is built from the
                    // struct of the instantiation, so only the template arguments are written
                    TemplateItem::Class(class) => content.push_str(&generate_class_builder(
                        &class.wrapper_name(index),
                        "",
                        &format!("{}::<{}>", class.name, types.join(", ")),
                        class,
                        &classes,
                    )),
                }
            }
            let class_wrapper = generate_class_wrapper(&callbacks.classes, &classes);
            content.push_str(&class_wrapper);

            match callbacks.source.input.0 {
                Input::File(input_path) => {
                    let temp_dir = callbacks.destination.clone();
                    // Generate wrappers to a file source_wrapper.rs
                    let source_file = input_path
                        .file_name()
                        .expect("Not a file")
                        .to_str()
                        .expect("Unable to cast OsStr to str")
                        .to_owned();

                    // Create metacall_class file
                    let mut class_file = File::create(temp_dir.join("metacall_class.rs"))?;
                    let bytes = include_bytes!("class.rs");
                    class_file.write_all(bytes)?;

                    // Include class module
                    let mut wrapper_file =
                        File::create(temp_dir.join("wrapped_".to_owned() + &source_file))?;
                    wrapper_file.write_all(METACALL_CLASS_MODULE.as_bytes())?;
                    wrapper_file.write_all(metacall_class_import(&content).as_bytes())?;
                    wrapper_file.write_all(content.as_bytes())?;
                    let dst = format!("include!({:?});", callbacks.source.input_path);
                    wrapper_file.write_all(dst.as_bytes())?;
                    let mut source = Source::build_with_crate_name(
                        Source::File {
                            path: temp_dir.join("wrapped_".to_owned() + &source_file),
                        },
                        callbacks.source.crate_name.clone(),
                    );
                    source.output = callbacks.source.output;

                    // Construct new callback
                    Ok(CompilerCallbacks {
                        source,
                        is_parsing: false,
                        ..callbacks
                    })
                }
                Input::Str { name, input } => match name {
                    Custom(_name) => {
                        let source_path = callbacks.destination.clone();

                        // Write code to script
                        let mut source_file = File::create(source_path.join("script.rs"))?;
                        source_file.write_all(input.as_bytes())?;

                        // Create metacall_class file
                        let mut class_file = File::create(source_path.join("metacall_class.rs"))?;
                        let bytes = include_bytes!("class.rs");
                        class_file.write_all(bytes)?;

                        // In order to solve the dependencies conflict,
                        // we use modules instead of putting them into a single file
                        let mut wrapper_file = File::create(source_path.join("wrapped_script.rs"))?;

                        // Include class module
                        wrapper_file.write_all(METACALL_CLASS_MODULE.as_bytes())?;
                        wrapper_file.write_all(metacall_class_import(&content).as_bytes())?;
                        wrapper_file.write_all(content.as_bytes())?;
                        let dst = format!("include!({:?});", source_path.join("script.rs"));
                        wrapper_file.write_all(dst.as_bytes())?;
                        let mut source = Source::build_with_crate_name(
                            Source::File {
                                path: source_path.join("wrapped_script.rs"),
                            },
                            callbacks.source.crate_name.clone(),
                        );
                        source.output = callbacks.source.output;

                        // Construct new callback
                        Ok(CompilerCallbacks {
                            source,
                            is_parsing: false,
                            ..callbacks
                        })
                    }
                    _ => {
                        unimplemented!()
                    }
                },
            }
        }
    }
}
