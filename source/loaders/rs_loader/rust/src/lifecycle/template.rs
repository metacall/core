use compiler::api::PrimitiveMetacallProtocolTypes;
use compiler::{TemplateArgument, TemplateInstantiation};
use metacall::{ValueRef, ValueView};
use std::os::raw::c_void;

/// Templates to instantiate at load time, the load data has the format:
/// { "templates": [ { "identity": [ "i64" ] }, { "pair": [ "i32", "i64" ] } ] }
/// an argument can be the instantiation of a class template with the same format:
/// { "templates": [ { "Recursive": [ "i32", { "Inner": [ "i64", "i64" ] } ] } ] }
/// or a constant, whose value must have the type registered for the type of its parameter
/// (i.e: a long for usize or an int with the code point for char):
/// { "templates": [ { "Buffer": [ 4 ] } ] }
pub fn instantiations_from_data(data: *mut c_void) -> Result<Vec<TemplateInstantiation>, String> {
    // SAFETY: load `data` is borrowed from the caller for the duration of load_from_*.
    let Some(data) = (unsafe { ValueRef::from_raw(data.cast()) }) else {
        return Ok(Vec::new());
    };

    let ValueView::Map(map) = data.view() else {
        return Err("Rust loader load data must be a map.".to_owned());
    };

    let Some(templates) = map.get("templates") else {
        return Ok(Vec::new());
    };

    let ValueView::Array(items) = templates.view() else {
        return Err("Rust loader load data 'templates' must be an array.".to_owned());
    };

    items
        .iter()
        .enumerate()
        .map(|(index, template)| instantiation_from_value(index, template))
        .collect()
}

fn instantiation_from_value(
    index: usize,
    value: ValueRef<'_>,
) -> Result<TemplateInstantiation, String> {
    let ValueView::Map(map) = value.view() else {
        return Err(format!("Template at index {index} must be a map."));
    };
    let mut entries = map.try_iter();

    let (Some(first), None) = (entries.next(), entries.next()) else {
        return Err(format!(
            "Template at index {index} must have exactly one name."
        ));
    };

    let (key, types) =
        first.map_err(|_| format!("Template at index {index} has a malformed map entry."))?;
    let template = key
        .as_str()
        .ok_or_else(|| format!("Template at index {index} name must be a string."))?;

    Ok(TemplateInstantiation {
        template: template.to_owned(),
        types: arguments_from_value(template, types)?,
    })
}

fn arguments_from_value(
    template: &str,
    value: ValueRef<'_>,
) -> Result<Vec<TemplateArgument>, String> {
    let ValueView::Array(args) = value.view() else {
        return Err(format!("Template '{template}' types must be an array."));
    };

    args.iter()
        .map(|ty| argument_from_value(template, ty))
        .collect()
}

/// An argument is a type (i.e: "i64"), a nested template (i.e: { "Inner": [ "i64", "i64" ] }) or a
/// constant with the MetaCall type of its value (i.e: 4)
fn argument_from_value(template: &str, value: ValueRef<'_>) -> Result<TemplateArgument, String> {
    let constant = |id: PrimitiveMetacallProtocolTypes, val: i64| {
        Ok(TemplateArgument::Const {
            id: id.into(),
            value: val,
        })
    };

    match value.view() {
        ValueView::String(ty) => {
            let ty = ty
                .as_str()
                .map_err(|_| format!("Template '{template}' type name is not valid UTF-8."))?;
            Ok(TemplateArgument::Type(ty.to_owned()))
        }
        ValueView::Map(map) => {
            let mut entries = map.try_iter();
            let (Some(first), None) = (entries.next(), entries.next()) else {
                return Err(format!(
                    "Template '{template}' has a nested template argument without exactly one name."
                ));
            };
            let (key, args) = first.map_err(|_| {
                format!("Template '{template}' has a malformed nested template entry.")
            })?;
            let name = key.as_str().ok_or_else(|| {
                format!("Template '{template}' nested template name must be a string.")
            })?;
            Ok(TemplateArgument::Template {
                name: name.to_owned(),
                args: arguments_from_value(name, args)?,
            })
        }
        ValueView::Bool(b) => constant(PrimitiveMetacallProtocolTypes::Bool, i64::from(b)),
        // `ValueView::Char` preserves the signed byte representation of MetaCall's `char`.
        ValueView::Char(c) => constant(PrimitiveMetacallProtocolTypes::Char, i64::from(c)),
        ValueView::Short(s) => constant(PrimitiveMetacallProtocolTypes::Short, i64::from(s)),
        ValueView::Int(i) => constant(PrimitiveMetacallProtocolTypes::Int, i64::from(i)),
        ValueView::Long(l) => constant(PrimitiveMetacallProtocolTypes::Long, l),
        _ => Err(format!(
            "Template '{template}' has an argument that is not a type, a template or a constant."
        )),
    }
}
