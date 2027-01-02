//! internal heterogeneous list and stack-first argument buffer for variadic [`metacall!`](crate::metacall!).

use crate::{call::IntoArgs, error::ConversionError, value::IntoValue};
use metacall_sys::{metacall_value_destroy, metacall_value_t};
use std::ptr;

const INLINE_CAP: usize = 16;

/// stack-first buffer holding up to 16 raw argument pointers inline before spilling to a `Vec`.
/// destroys every initialized post-call pointer on drop.
#[doc(hidden)]
pub struct ArgBuf {
    inline: [*mut metacall_value_t; INLINE_CAP],
    heap: Vec<*mut metacall_value_t>,
    len: usize,
}

impl ArgBuf {
    pub(crate) fn new() -> Self {
        Self {
            inline: [ptr::null_mut(); INLINE_CAP],
            heap: Vec::new(),
            len: 0,
        }
    }

    pub(crate) fn push(&mut self, ptr: *mut metacall_value_t) {
        if self.heap.is_empty() && self.len < INLINE_CAP {
            self.inline[self.len] = ptr;
            self.len += 1;
        } else {
            if self.heap.is_empty() {
                self.heap.reserve(self.len + 1);
                self.heap.extend_from_slice(&self.inline[..self.len]);
            }
            self.heap.push(ptr);
            self.len += 1;
        }
    }

    pub(crate) fn as_mut_slice(&mut self) -> &mut [*mut metacall_value_t] {
        if self.heap.is_empty() {
            &mut self.inline[..self.len]
        } else {
            self.heap.as_mut_slice()
        }
    }
}

impl Drop for ArgBuf {
    fn drop(&mut self) {
        let slice = self.as_mut_slice();
        for &ptr in slice.iter() {
            if !ptr.is_null() {
                // SAFETY: each slot holds an owned raw value or in-place cast replacement.
                unsafe { metacall_value_destroy(ptr) };
            }
        }
    }
}

/// empty heterogeneous argument list tail (internal, used by `metacall!`).
#[doc(hidden)]
pub struct HNil;

/// heterogeneous argument cons cell (internal, used by `metacall!`).
#[doc(hidden)]
pub struct HCons<H, T>(pub H, pub T);

#[doc(hidden)]
pub trait HListPush {
    fn push_into(self, buf: &mut ArgBuf) -> Result<(), ConversionError>;
}

impl HListPush for HNil {
    fn push_into(self, _buf: &mut ArgBuf) -> Result<(), ConversionError> {
        Ok(())
    }
}

impl<H: IntoValue, T: HListPush> HListPush for HCons<H, T> {
    fn push_into(self, buf: &mut ArgBuf) -> Result<(), ConversionError> {
        buf.push(self.0.into_raw_value()?);
        self.1.push_into(buf)
    }
}

impl IntoArgs for HNil {
    fn with_raw_args<R, F>(self, f: F) -> Result<R, ConversionError>
    where
        F: FnOnce(&mut [*mut metacall_value_t]) -> R,
    {
        Ok(f(&mut []))
    }
}

impl<H: IntoValue, T: HListPush> IntoArgs for HCons<H, T> {
    fn with_raw_args<R, F>(self, f: F) -> Result<R, ConversionError>
    where
        F: FnOnce(&mut [*mut metacall_value_t]) -> R,
    {
        let mut buf = ArgBuf::new();
        self.push_into(&mut buf)?;
        Ok(f(buf.as_mut_slice()))
    }
}
