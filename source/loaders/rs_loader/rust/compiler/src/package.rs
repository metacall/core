use crate::{compile, registrator, CompilerState, DynlinkLibrary, RegistrationError, Source};

use std::{ffi::c_void, path::PathBuf};

#[derive(Debug)]
pub struct PackageRegistration {
    pub path_to_file: PathBuf,
    pub state: CompilerState,
    pub dynlink: Option<DynlinkLibrary>,
}

impl PackageRegistration {
    pub fn new(path_to_file: PathBuf) -> Result<PackageRegistration, RegistrationError> {
        // The packages have no instantiations at load time, so the loader is not needed
        let state = match compile(
            std::ptr::null_mut(),
            Source::build(Source::Package {
                path: path_to_file.clone(),
            }),
            &[],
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

        Ok(PackageRegistration {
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

impl Drop for PackageRegistration {
    fn drop(&mut self) {
        self.dynlink.take();

        let mut path = std::mem::take(&mut self.state.output);
        if path.pop() {
            let _ = std::fs::remove_dir_all(path);
        }
    }
}
