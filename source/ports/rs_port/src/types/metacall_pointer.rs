use super::MetaCallValue;
use crate::metacall_value_t;
use crate::{
    bindings::{metacall_value_create_ptr, metacall_value_destroy, metacall_value_to_ptr},
    MetaCallNull,
};
use std::{
    fmt::{self, Debug, Formatter},
    ptr::null_mut,
};

/// Represents MetaCall pointer. This type cannot be used in other languages. This type is highly
/// unsafe so be careful!
pub struct MetaCallPointer {
    leak: bool,
    rust_value: *mut Box<dyn MetaCallValue>,
    rust_value_leak: bool,
    value: *mut metacall_value_t,
}
unsafe impl Send for MetaCallPointer {}
unsafe impl Sync for MetaCallPointer {}
impl Clone for MetaCallPointer {
    fn clone(&self) -> Self {
        if self.rust_value.is_null() {
            return Self {
                leak: true,
                rust_value: null_mut(),
                rust_value_leak: true,
                value: null_mut(),
            };
        }

        // clone the inner MetaCallValue so each pointer owns its own allocation and C value.
        let cloned = unsafe { (&*self.rust_value).clone() };
        let rust_value = Box::into_raw(Box::new(cloned));
        let value = unsafe { metacall_value_create_ptr(rust_value.cast()) };

        Self {
            leak: false,
            rust_value,
            rust_value_leak: false,
            value,
        }
    }
}
impl Debug for MetaCallPointer {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        // borrow in place instead of taking temporary ownership via Box::from_raw
        let value = if self.rust_value.is_null() {
            None
        } else {
            let inner: &dyn MetaCallValue = unsafe { &**self.rust_value };
            if inner.is::<MetaCallNull>() {
                None
            } else {
                Some(format!("{inner:#?}"))
            }
        };

        f.debug_struct("MetaCallPointer")
            .field("value", &value)
            .finish()
    }
}

impl MetaCallPointer {
    fn get_rust_value_ptr(value: *mut metacall_value_t) -> *mut Box<dyn MetaCallValue> {
        if value.is_null() {
            return null_mut();
        }

        unsafe { metacall_value_to_ptr(value) as *mut Box<dyn MetaCallValue> }
    }

    #[doc(hidden)]
    pub fn new_raw(value: *mut metacall_value_t) -> Result<Self, Box<dyn MetaCallValue>> {
        let rust_value = Self::get_rust_value_ptr(value);

        Ok(Self {
            leak: value.is_null(),
            rust_value,
            rust_value_leak: rust_value.is_null(),
            value,
        })
    }

    #[doc(hidden)]
    pub fn new_raw_leak(value: *mut metacall_value_t) -> Result<Self, Box<dyn MetaCallValue>> {
        let rust_value = Self::get_rust_value_ptr(value);

        Ok(Self {
            leak: true,
            rust_value,
            rust_value_leak: rust_value.is_null(),
            value,
        })
    }

    /// Creates a new MetaCall pointer and casts it to T.
    pub fn new(ptr: impl MetaCallValue) -> Self {
        let rust_value = Box::into_raw(Box::new(Box::new(ptr) as Box<dyn MetaCallValue>));

        Self {
            leak: false,
            rust_value,
            rust_value_leak: false,
            value: unsafe { metacall_value_create_ptr(rust_value.cast()) },
        }
    }

    /// Consumes the MetaCall pointer and returns ownership of the value without type
    /// casting([MetaCallValue](MetaCallValue)).
    pub fn get_value_untyped(mut self) -> Box<dyn MetaCallValue> {
        if self.rust_value.is_null() {
            return Box::new(MetaCallNull());
        }

        self.rust_value_leak = true;

        unsafe { *Box::from_raw(self.rust_value) }
    }
    /// Consumes the MetaCall pointer and returns ownership of the value.
    pub fn get_value<T: MetaCallValue>(self) -> Result<T, Box<dyn MetaCallValue>> {
        match self.get_value_untyped().downcast::<T>() {
            Ok(rust_value) => Ok(rust_value),
            Err(original) => Err(original),
        }
    }

    #[doc(hidden)]
    pub fn into_raw(mut self) -> *mut metacall_value_t {
        self.leak = true;
        self.rust_value_leak = true;

        self.value
    }
}

impl Drop for MetaCallPointer {
    fn drop(&mut self) {
        if !self.leak && !self.value.is_null() {
            unsafe { metacall_value_destroy(self.value) }
        }

        if !self.rust_value_leak && !self.rust_value.is_null() {
            unsafe { drop(Box::from_raw(self.rust_value)) }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::MetaCallPointer;
    use crate::MetaCallNull;
    use std::ptr::null_mut;

    // each clone must own a distinct boxed value, consuming both must not double free.
    #[test]
    fn clone_and_consume_does_not_share_value() {
        let original = MetaCallPointer::new(String::from("hi"));
        let cloned = original.clone();

        let value = cloned.get_value::<String>().unwrap();
        let original_value = original.get_value::<String>().unwrap();

        assert_eq!(value, "hi");
        assert_eq!(original_value, "hi");
    }

    // consuming original before clone must leave the clone intact.
    #[test]
    fn consume_original_before_clone_keeps_clone_valid() {
        let original = MetaCallPointer::new(String::from("hi"));
        let cloned = original.clone();

        assert_eq!(original.get_value::<String>().unwrap(), "hi");
        assert_eq!(cloned.get_value::<String>().unwrap(), "hi");
    }

    // dropping both original and clone without consuming must not double free.
    #[test]
    fn clone_and_drop_does_not_double_free() {
        let original = MetaCallPointer::new(String::from("hi"));
        let cloned = original.clone();

        drop(original);
        drop(cloned);
    }

    // null raw pointers must format, clone, consume, and drop without null deref.
    #[test]
    fn null_raw_pointer_ops_are_sound() {
        let ptr = MetaCallPointer::new_raw(null_mut()).unwrap();
        let cloned = ptr.clone();

        assert!(format!("{ptr:?}").contains("None"));
        assert!(format!("{cloned:?}").contains("None"));
        assert!(ptr.get_value_untyped().is::<MetaCallNull>());
        drop(cloned);
    }
}
