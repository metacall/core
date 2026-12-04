use crate::api::OpaqueType;
use crate::{compile, CompilerState, RegistrationError, Source, TemplateInstantiation};

use std::ffi::c_void;

use crate::{registrator, DynlinkLibrary};

#[derive(Debug)]
pub struct MemoryRegistration {
    pub name: String,
    pub state: CompilerState,
    pub dynlink: Option<DynlinkLibrary>,
}
impl MemoryRegistration {
    pub fn new(
        loader_impl: OpaqueType,
        name: String,
        code: String,
        instantiations: &[TemplateInstantiation],
    ) -> Result<MemoryRegistration, RegistrationError> {
        let state = match compile(
            loader_impl,
            Source::build(Source::Memory {
                name: name.clone(),
                code,
            }),
            instantiations,
        ) {
            Ok(state) => state,
            Err(error) => {
                return Err(RegistrationError::CompilationError(format!(
                    "{}\n{}\n{}",
                    error.err, error.errors, error.diagnostics
                )))
            }
        };
        // A load from memory has a single source, so all the templates must be declared in it
        if let Some(instantiation) = instantiations
            .iter()
            .find(|instantiation| !state.instantiations().contains(instantiation))
        {
            return Err(RegistrationError::CompilationError(format!(
                "Template '{}' not found.",
                instantiation.template
            )));
        }
        let dynlink = match state.load() {
            Ok(instance) => instance,
            Err(error) => return Err(RegistrationError::DynlinkError(error)),
        };
        Ok(MemoryRegistration {
            name,
            state,
            dynlink: Some(dynlink),
        })
    }

    pub fn discover(&self, loader_impl: *mut c_void, ctx: *mut c_void) -> Result<(), String> {
        match &self.dynlink {
            Some(dl) => {
                registrator::register(loader_impl, &self.state, dl, ctx);
                Ok(())
            }
            None => Err(String::from("The Dynlink library is None")),
        }
    }
}

impl Drop for MemoryRegistration {
    fn drop(&mut self) {
        self.dynlink.take();

        let mut path = std::mem::take(&mut self.state.output);
        if path.pop() {
            let _ = std::fs::remove_dir_all(path);
        }
    }
}
