use compiler::api::PrimitiveMetacallProtocolTypes;
use compiler::{TemplateArgument, TemplateInstantiation};
use metacall::MetaCallValue;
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

    // The data is owned by the caller, so it is converted without destroying it
    let data = <Box<dyn MetaCallValue>>::from_metacall_raw_leak(data.cast())
        .map_err(|_| "Rust loader received invalid load data.".to_owned())?;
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
        .map(|(index, template)| instantiation_from_value(index, &**template))
        .collect()
}

fn instantiation_from_value(
    index: usize,
    value: &(dyn MetaCallValue + 'static),
) -> Result<TemplateInstantiation, String> {
    let map = value
        .as_map()
        .ok_or_else(|| format!("Template at index {} must be a map.", index))?;
    let mut entries = map.iter();

    let (Some((template, types)), None) = (entries.next(), entries.next()) else {
        return Err(format!(
            "Template at index {} must have exactly one name.",
            index
        ));
    };

    Ok(TemplateInstantiation {
        template: template.clone(),
        types: arguments_from_value(template, &**types)?,
    })
}

fn arguments_from_value(
    template: &str,
    value: &(dyn MetaCallValue + 'static),
) -> Result<Vec<TemplateArgument>, String> {
    value
        .as_array()
        .ok_or_else(|| format!("Template '{}' types must be an array.", template))?
        .iter()
        .map(|ty| argument_from_value(template, &**ty))
        .collect()
}

/// An argument is a type (i.e: "i64"), a nested template (i.e: { "Inner": [ "i64", "i64" ] }) or a
/// constant with the MetaCall type of its value (i.e: 4)
fn argument_from_value(
    template: &str,
    value: &(dyn MetaCallValue + 'static),
) -> Result<TemplateArgument, String> {
    if let Some(ty) = value.as_str() {
        return Ok(TemplateArgument::Type(ty.to_owned()));
    }

    if let Some(map) = value.as_map() {
        let mut entries = map.iter();

        let (Some((name, args)), None) = (entries.next(), entries.next()) else {
            return Err(format!(
                "Template '{}' has a nested template argument without exactly one name.",
                template
            ));
        };

        return Ok(TemplateArgument::Template {
            name: name.clone(),
            args: arguments_from_value(name, &**args)?,
        });
    }

    let constant = |id: PrimitiveMetacallProtocolTypes, value: i64| {
        Ok(TemplateArgument::Const {
            id: id.into(),
            value,
        })
    };

    if let Some(value) = value.downcast_ref::<bool>() {
        return constant(PrimitiveMetacallProtocolTypes::Bool, i64::from(*value));
    }

    // The char of the port is the byte of the MetaCall char, which is signed
    if let Some(value) = value.downcast_ref::<char>() {
        return constant(
            PrimitiveMetacallProtocolTypes::Char,
            i64::from(*value as u8 as i8),
        );
    }

    if let Some(value) = value.downcast_ref::<i16>() {
        return constant(PrimitiveMetacallProtocolTypes::Short, i64::from(*value));
    }

    if let Some(value) = value.downcast_ref::<i32>() {
        return constant(PrimitiveMetacallProtocolTypes::Int, i64::from(*value));
    }

    if let Some(value) = value.downcast_ref::<i64>() {
        return constant(PrimitiveMetacallProtocolTypes::Long, *value);
    }

    Err(format!(
        "Template '{}' has an argument that is not a type, a template or a constant.",
        template
    ))
}
