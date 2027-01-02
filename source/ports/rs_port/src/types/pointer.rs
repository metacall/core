//! plain non-owning opaque pointer wrapper for `METACALL_PTR`.

use std::{ffi::c_void, ptr};

/// non-owning opaque pointer corresponding to MetaCall's `METACALL_PTR`.
///
/// MetaCall does not attach a destructor to `METACALL_PTR` values, and loaders such as C or
/// `mock_loader` return pointers to static or foreign-managed memory. this wrapper intentionally
/// never frees or interprets the pointee, leaving lifetime and type safety to the caller.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Pointer(pub *mut c_void);

impl Pointer {
    pub const fn null() -> Self {
        Self(ptr::null_mut())
    }

    pub const fn new(ptr: *mut c_void) -> Self {
        Self(ptr)
    }

    pub const fn as_ptr(self) -> *mut c_void {
        self.0
    }

    pub fn is_null(self) -> bool {
        self.0.is_null()
    }
}

impl Default for Pointer {
    fn default() -> Self {
        Self::null()
    }
}

impl From<*mut c_void> for Pointer {
    fn from(ptr: *mut c_void) -> Self {
        Self(ptr)
    }
}

impl From<Pointer> for *mut c_void {
    fn from(ptr: Pointer) -> Self {
        ptr.0
    }
}
