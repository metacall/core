//! internal FFI helpers: stack-buffered C string conversion and RAII allocator.

use crate::error::{ConversionError, SerialError};
use metacall_sys::{
    metacall_allocator_create, metacall_allocator_destroy, metacall_allocator_free,
    metacall_allocator_id, metacall_allocator_std_type,
};
use std::{
    ffi::{c_char, c_void, CStr, CString},
    mem::MaybeUninit,
    ptr::NonNull,
};

/// max string length converted to a NUL-terminated C string on the stack.
/// longer strings fall back to heap-allocated `CString`.
const STACK_CSTR_CAP: usize = 128;

extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn realloc(ptr: *mut c_void, size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
}

/// runs `f` with a NUL-terminated pointer for `s`, using a stack buffer for short strings.
/// rejects embedded NUL bytes with `ConversionError::NulByte`.
pub(crate) fn with_cstr<R>(
    s: &str,
    f: impl FnOnce(*const c_char) -> R,
) -> Result<R, ConversionError> {
    let bytes = s.as_bytes();
    if bytes.contains(&0) {
        return Err(ConversionError::NulByte);
    }

    if bytes.len() <= STACK_CSTR_CAP {
        let mut buf = [MaybeUninit::<u8>::uninit(); STACK_CSTR_CAP + 1];
        // SAFETY: `bytes.len() <= STACK_CSTR_CAP`, so `bytes.len() + 1` fits in `buf`.
        unsafe {
            std::ptr::copy_nonoverlapping(
                bytes.as_ptr(),
                buf.as_mut_ptr().cast::<u8>(),
                bytes.len(),
            );
            buf.get_unchecked_mut(bytes.len()).write(0);
        }
        return Ok(f(buf.as_ptr().cast::<c_char>()));
    }

    let owned = CString::new(bytes).map_err(|_| ConversionError::NulByte)?;
    Ok(f(owned.as_ptr()))
}

/// runs `f` with a NUL-terminated pointer and the byte length excluding the NUL terminator.
pub(crate) fn with_cstr_len<R>(
    s: &str,
    f: impl FnOnce(*const c_char, usize) -> R,
) -> Result<R, ConversionError> {
    let len = s.len();
    with_cstr(s, |ptr| f(ptr, len))
}

/// wraps a nullable C string pointer into `Option<&CStr>`.
///
/// # Safety
/// if non-null, `ptr` must point to a valid NUL-terminated C string that outlives `'a`.
pub(crate) unsafe fn cstr_opt<'a>(ptr: *const c_char) -> Option<&'a CStr> {
    if ptr.is_null() {
        None
    } else {
        // SAFETY: caller guarantees valid NUL-terminated string for `'a`.
        Some(unsafe { CStr::from_ptr(ptr) })
    }
}

/// RAII wrapper around MetaCall's standard `malloc`/`realloc`/`free` allocator.
pub(crate) struct Allocator(NonNull<c_void>);

impl Allocator {
    pub(crate) fn new() -> Result<Self, SerialError> {
        let mut ctx = metacall_allocator_std_type {
            malloc: Some(malloc),
            realloc: Some(realloc),
            free: Some(free),
        };
        // SAFETY: `metacall_allocator_create` copies `ctx` before returning.
        let raw = unsafe {
            metacall_allocator_create(
                metacall_allocator_id::METACALL_ALLOCATOR_STD,
                (&mut ctx as *mut metacall_allocator_std_type).cast(),
            )
        };
        NonNull::new(raw)
            .map(Self)
            .ok_or(SerialError::AllocatorFailed)
    }

    pub(crate) fn as_raw(&self) -> *mut c_void {
        self.0.as_ptr()
    }

    /// creates a drop guard that frees `ptr` through this allocator on scope exit.
    ///
    /// # Safety
    /// `ptr` must have been allocated by `self` and not freed elsewhere.
    pub(crate) unsafe fn guard_buf(&self, ptr: NonNull<c_char>) -> AllocBufGuard<'_> {
        AllocBufGuard {
            allocator: self,
            ptr,
        }
    }
}

impl Drop for Allocator {
    fn drop(&mut self) {
        // SAFETY: `self.0` was returned by `metacall_allocator_create` and is destroyed once.
        unsafe { metacall_allocator_destroy(self.0.as_ptr()) };
    }
}

/// frees a buffer allocated by [`Allocator`] when dropped, including on UTF-8 error or unwind.
pub(crate) struct AllocBufGuard<'a> {
    allocator: &'a Allocator,
    ptr: NonNull<c_char>,
}

impl AllocBufGuard<'_> {
    pub(crate) fn as_ptr(&self) -> *const c_char {
        self.ptr.as_ptr()
    }
}

impl Drop for AllocBufGuard<'_> {
    fn drop(&mut self) {
        // SAFETY: `self.ptr` was allocated by `self.allocator`.
        unsafe { metacall_allocator_free(self.allocator.as_raw(), self.ptr.as_ptr().cast()) };
    }
}
