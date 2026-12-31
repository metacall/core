use compiler::api::PrimitiveMetacallProtocolTypes;
use compiler::{TemplateArgument, TemplateInstantiation};
use metacall::{ValueRef, ValueType};
use std::os::raw::c_void;

/// Templates to instantiate at load time, the load data has the format:
/// { "templates": [ { "identity": [ "i64" ] }, { "pair": [ "i32", "i64" ] } ] }
/// an argument can be the instantiation of a class template with the same format:
/// { "templates": [ { "Recursive": [ "i32", { "Inner": [ "i64", "i64" ] } ] } ] }
/// or a constant, whose value must have the type registered for the type of its parameter
/// (i.e: a long for usize or an int with the code point for char):
/// { "templates": [ { "Buffer": [ 4 ] } ] }
pub fn instantiations_from_data(data: *mut c_void) -> Result<Vec<TemplateInstantiation>, String> {
    if data.is_null() {
        return Ok(Vec::new());
    }

    // The data is owned by the caller, so it is borrowed
    let data = unsafe { ValueRef::from_raw(data.cast()) };
    let data = data
        .as_map()
        .ok_or("Rust loader load data must be a map.")?;

    let Some(templates) = data.get("templates") else {
        return Ok(Vec::new());
    };

    templates
        .as_array()
        .ok_or("Rust loader load data 'templates' must be an array.")?
        .iter()
        .enumerate()
        .map(|(index, template)| instantiation_from_value(index, template))
        .collect()
}

/// The single entry of a map with a string key, `None` if the map has not exactly one entry
fn single_entry(value: ValueRef<'_>) -> Option<(String, ValueRef<'_>)> {
    let mut entries = value.as_map()?.iter();

    match (entries.next(), entries.next()) {
        (Some((key, value)), None) => Some((key.as_str()?.to_owned(), value)),
        _ => None,
    }
}

fn instantiation_from_value(
    index: usize,
    value: ValueRef<'_>,
) -> Result<TemplateInstantiation, String> {
    if value.as_map().is_none() {
        return Err(format!("Template at index {} must be a map.", index));
    }

    let Some((template, types)) = single_entry(value) else {
        return Err(format!(
            "Template at index {} must have exactly one name.",
            index
        ));
    };

    Ok(TemplateInstantiation {
        types: arguments_from_value(&template, types)?,
        template,
    })
}

fn arguments_from_value(
    template: &str,
    value: ValueRef<'_>,
) -> Result<Vec<TemplateArgument>, String> {
    value
        .as_array()
        .ok_or_else(|| format!("Template '{}' types must be an array.", template))?
        .iter()
        .map(|ty| argument_from_value(template, ty))
        .collect()
}

/// An argument is a type (i.e: "i64"), a nested template (i.e: { "Inner": [ "i64", "i64" ] }) or a
/// constant with the MetaCall type of its value (i.e: 4)
fn argument_from_value(template: &str, value: ValueRef<'_>) -> Result<TemplateArgument, String> {
    if let Some(ty) = value.as_str() {
        return Ok(TemplateArgument::Type(ty.to_owned()));
    }

    if value.as_map().is_some() {
        let Some((name, args)) = single_entry(value) else {
            return Err(format!(
                "Template '{}' has a nested template argument without exactly one name.",
                template
            ));
        };

        return Ok(TemplateArgument::Template {
            args: arguments_from_value(&name, args)?,
            name,
        });
    }

    let id = match value.ty() {
        ValueType::Bool => PrimitiveMetacallProtocolTypes::Bool,
        // The value of a char constant is the byte of the MetaCall char, which is signed
        ValueType::Char => PrimitiveMetacallProtocolTypes::Char,
        ValueType::Short => PrimitiveMetacallProtocolTypes::Short,
        ValueType::Int => PrimitiveMetacallProtocolTypes::Int,
        ValueType::Long => PrimitiveMetacallProtocolTypes::Long,
        _ => {
            return Err(format!(
                "Template '{}' has an argument that is not a type, a template or a constant.",
                template
            ))
        }
    };
    let constant = match id {
        PrimitiveMetacallProtocolTypes::Bool => value.get::<bool>().map(i64::from),
        _ => value.get::<i64>(),
    }
    .map_err(|error| format!("Template '{}' has an invalid constant: {}", template, error))?;

    Ok(TemplateArgument::Const {
        id: id.into(),
        value: constant,
    })
}
