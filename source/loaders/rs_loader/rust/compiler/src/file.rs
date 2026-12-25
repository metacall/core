use crate::api::OpaqueType;
use crate::{compile, CompilerState, RegistrationError, Source, TemplateInstantiation};

use std::{ffi::c_void, path::PathBuf};

use crate::{registrator, DynlinkLibrary};

#[derive(Debug)]
pub struct FileRegistration {
    pub path_to_file: PathBuf,
    pub state: CompilerState,
    pub dynlink: Option<DynlinkLibrary>,
}
impl FileRegistration {
    pub fn new(
        loader_impl: OpaqueType,
        path_to_file: PathBuf,
        instantiations: &[TemplateInstantiation],
    ) -> Result<FileRegistration, RegistrationError> {
        let state = match compile(
            loader_impl,
            Source::build(Source::File {
                path: path_to_file.clone(),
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
        let dynlink = match state.load() {
            Ok(instance) => instance,
            Err(error) => return Err(RegistrationError::DynlinkError(error)),
        };

        Ok(FileRegistration {
            path_to_file,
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

impl Drop for FileRegistration {
    fn drop(&mut self) {
        self.dynlink.take();

        let mut path = std::mem::take(&mut self.state.output);
        if path.pop() {
            let _ = std::fs::remove_dir_all(path);
        }
    }
}
