use crate::wrapper::class::{Class, Error, Instance, MetacallArg, MetacallReturn};

use super::*;
use std::{
    any::TypeId,
    collections::HashMap,
    ffi::CStr,
    os::raw::{c_char, c_int},
    sync::{LazyLock, Mutex},
};
#[repr(C)]
pub struct ObjectInterface {
    create: extern "C" fn(OpaqueType, OpaqueType) -> c_int,
    get: extern "C" fn(OpaqueType, OpaqueType, OpaqueType) -> OpaqueType,
    set: extern "C" fn(OpaqueType, OpaqueType, OpaqueType, OpaqueType) -> c_int,
    method_invoke:
        extern "C" fn(OpaqueType, OpaqueType, OpaqueType, OpaqueTypeList, usize) -> OpaqueType,
    method_await:
        extern "C" fn(OpaqueType, OpaqueType, OpaqueType, OpaqueTypeList, usize) -> OpaqueType,
    destructor: extern "C" fn(OpaqueType, OpaqueType) -> c_int,
    destroy: extern "C" fn(OpaqueType, OpaqueType),
}

#[repr(C)]
pub struct Object {
    pub instance: Instance,
    pub class: *mut Class,
    // Loader where the class of the object is loaded
    pub loader_impl: OpaqueType,
    // Values of the child objects of the fields whose type is a class (i.e: the field inner of
    // Outer), they view the field in the instance of the object
    pub children: HashMap<&'static str, OpaqueType>,
}

impl Drop for Object {
    fn drop(&mut self) {
        for child in self.children.values() {
            unsafe { value_type_destroy(*child) };
        }
    }
}

/// Class of a Rust type (i.e: the struct Inner), the MetaCall class, the class built by the wrapper
/// and the crate of the class (the crate of the template for its instantiations)
#[derive(Clone)]
struct ObjectClass {
    klass: OpaqueType,
    class: *mut Class,
    crate_name: String,
    loader_impl: OpaqueType,
}

// The classes are only accessed from the thread of MetaCall, the map is guarded by a mutex
unsafe impl Send for ObjectClass {}

/// Classes of the Rust types by their TypeId, the values returned by the runtime (instances) are
/// converted into objects of the class of their own type, as py_loader does with the type of a
/// Python object, it holds no references, a class removes itself when it is destroyed
static OBJECT_CLASSES: LazyLock<Mutex<HashMap<TypeId, ObjectClass>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// Registers the class of a Rust type, @class is the class built by the wrapper
pub fn register_object_class(
    loader_impl: OpaqueType,
    type_id: TypeId,
    klass: OpaqueType,
    class: *mut Class,
    crate_name: String,
) {
    OBJECT_CLASSES
        .lock()
        .expect("Unable to lock the classes")
        .insert(
            type_id,
            ObjectClass {
                klass,
                class,
                crate_name,
                loader_impl,
            },
        );
}

/// Removes the class of a Rust type, only if it is still the registered one
pub fn unregister_object_class(type_id: TypeId, klass: OpaqueType) {
    let mut classes = OBJECT_CLASSES.lock().expect("Unable to lock the classes");

    if classes
        .get(&type_id)
        .is_some_and(|object_class| object_class.klass == klass)
    {
        classes.remove(&type_id);
    }
}

/// Class of a Rust type, it is None if the class is not loaded (i.e: a struct of another crate)
fn object_class(type_id: TypeId) -> Option<ObjectClass> {
    OBJECT_CLASSES
        .lock()
        .expect("Unable to lock the classes")
        .get(&type_id)
        .cloned()
}

/// Crate of a Rust class, it is None if @klass is not a loaded Rust class
pub fn class_crate(klass: OpaqueType) -> Option<String> {
    OBJECT_CLASSES
        .lock()
        .expect("Unable to lock the classes")
        .values()
        .find(|object_class| object_class.klass == klass)
        .map(|object_class| object_class.crate_name.clone())
}

/// Creates a MetaCall object of a class from an instance, the fields whose type is a class
/// are created (recursively) as child objects which view the field in the instance
///
/// # Safety
/// `loader_impl` must be the loader where the class is loaded, `class` a valid class
/// implementation and `klass` the MetaCall class created from it.
pub unsafe fn object_new(
    loader_impl: OpaqueType,
    name: *const c_char,
    instance: Instance,
    class: *mut Class,
    klass: OpaqueType,
) -> OpaqueType {
    let mut children = HashMap::new();

    for (field, object_field) in unsafe { (*class).object_fields() } {
        // The class of the field is the class of its type (i.e: Inner for the field inner of Outer)
        let Some(field_class) = object_class(object_field.type_id()) else {
            eprintln!(
                "Rust Loader: The class of the attribute {} is not loaded",
                field
            );
            continue;
        };

        let child = unsafe {
            object_new(
                field_class.loader_impl,
                std::ptr::null(),
                object_field.instance(&instance),
                field_class.class,
                field_class.klass,
            )
        };

        if !child.is_null() {
            children.insert(*field, unsafe { value_create_object(child) });
        }
    }

    let object = Box::into_raw(Box::new(Object {
        instance,
        class,
        loader_impl,
        children,
    }));

    let obj = unsafe {
        object_create(
            name,
            0,
            object as OpaqueType,
            object_rs_singleton as OpaqueType,
            klass,
        )
    };

    // The object interface is not called if the creation fails, so the implementation must be released here
    if obj.is_null() {
        drop(unsafe { Box::from_raw(object) });
    }

    obj
}

/// Converts the return of a function or a method into a value, the values of the classes (i.e: a
/// function returning Inner) are objects created with the class of the type of the value
///
/// # Safety
/// The classes of the values must be valid MetaCall classes.
pub unsafe fn return_value(ret: MetacallReturn) -> OpaqueType {
    let instance = match ret {
        MetacallReturn::Value(value) => return value,
        MetacallReturn::Object(instance) => instance,
    };

    // The class of the value is not loaded (i.e: a struct of another crate)
    let Some(object_class) = object_class(instance.type_id()) else {
        eprintln!(
            "Rust Loader: The class of the returned value {} is not loaded",
            instance.name()
        );
        return std::ptr::null_mut();
    };

    let obj = unsafe {
        object_new(
            object_class.loader_impl,
            std::ptr::null(),
            instance,
            object_class.class,
            object_class.klass,
        )
    };

    if obj.is_null() {
        return std::ptr::null_mut();
    }

    unsafe { value_create_object(obj) }
}

/// Instance of an object of this loader, it returns None if the value is not an object or if its
/// class belongs to another loader (its implementation is only an Object for the classes of this loader)
///
/// # Safety
/// `value` must be a valid MetaCall value.
unsafe fn rust_object_instance<'a>(value: OpaqueType) -> Option<&'a Instance> {
    if unsafe { value_type_id(value) } != PrimitiveMetacallProtocolTypes::Object as c_int {
        return None;
    }

    let obj = unsafe { value_to_object(value) };
    let interface = unsafe { class_interface_get(object_class_get(obj)) };

    if interface != class_rs_singleton() as OpaqueType {
        return None;
    }

    Some(unsafe { &(*(object_impl_get(obj) as *const Object)).instance })
}

/// Arguments of a function or a method, the objects of this loader are passed as their instances,
/// so the arguments whose type is a class (i.e: Inner, &Inner or &mut Inner) take their values
///
/// # Safety
/// Every value must be a valid MetaCall value.
pub unsafe fn object_args(values: &[OpaqueType]) -> Vec<MetacallArg> {
    values
        .iter()
        .map(|value| match unsafe { rust_object_instance(*value) } {
            Some(instance) => MetacallArg::Object(instance.clone()),
            None => MetacallArg::Value(*value),
        })
        .collect()
}

/// Sets a field whose type is a class (i.e: the field inner of Outer), the value must be an
/// object of this loader whose value has the type of the field, its value is cloned into the
/// field, it returns 0 on success
unsafe fn object_field_set(
    object: &Object,
    class: &Class,
    name: &str,
    value: OpaqueType,
) -> Option<c_int> {
    let field = class.object_fields().get(name)?;

    // TODO: Return the errors as MetaCall exceptions (throwables)
    if !field.settable() {
        eprintln!(
            "Rust Loader: The attribute {} cannot be set, its class does not implement Clone",
            name
        );
        return Some(1);
    }

    // The type of the value is checked when cloning it into the field
    let ret = match unsafe { rust_object_instance(value) } {
        Some(instance) => field.set(instance, &object.instance),
        None => Err(Error::type_error("expected an object of its class")),
    };

    if let Err(error) = ret {
        eprintln!(
            "Rust Loader: The attribute {} cannot be set, {}: {}",
            name,
            error.label(),
            error.message
        );
        return Some(1);
    }

    Some(0)
}

#[no_mangle]
extern "C" fn object_rs_interface_create(_object: OpaqueType, _object_impl: OpaqueType) -> c_int {
    0
}

#[no_mangle]
extern "C" fn object_rs_interface_set(
    _object: OpaqueType,
    object_impl: OpaqueType,
    accessor: OpaqueType,
    value: OpaqueType,
) -> c_int {
    unsafe {
        let object_impl_ptr = object_impl as *mut object::Object;
        let mut obj = Box::from_raw(object_impl_ptr);
        let class = Box::from_raw(obj.class);
        let name = CStr::from_ptr(attribute_name(accessor_attribute(accessor)))
            .to_str()
            .expect("Unable to get attr name");
        let ret = object_field_set(&obj, &class, name, value).unwrap_or_else(|| {
            // The setter returns an integer, so the error cannot be returned as a throwable
            match obj.instance.set_attr(name, value, &class) {
                Ok(()) => 0,
                Err(error) => {
                    eprintln!(
                        "Rust Loader: The attribute {} cannot be set, {}: {}",
                        name,
                        error.label(),
                        error.message
                    );
                    1
                }
            }
        });

        std::mem::forget(class);
        std::mem::forget(obj);
        ret
    }
}

#[no_mangle]
extern "C" fn object_rs_interface_get(
    _object: OpaqueType,
    object_impl: OpaqueType,
    accessor: OpaqueType,
) -> OpaqueType {
    let ret = unsafe {
        let object_impl_ptr = object_impl as *mut object::Object;
        let obj = Box::from_raw(object_impl_ptr);
        let class = Box::from_raw(obj.class);
        let name = CStr::from_ptr(attribute_name(accessor_attribute(accessor)))
            .to_str()
            .expect("Unable to get attr name");
        // The fields whose type is a class return their child object, it does not exist when
        // the class of the field is not loaded (i.e: Inner<i64> has not been instantiated)
        let ret = match obj.children.get(name) {
            Some(child) => Ok(value_type_copy(*child)),
            None if class.object_fields().contains_key(name) => Err(Error::type_error(format!(
                "the class of the attribute {} is not loaded",
                name
            ))),
            None => obj.instance.get_attr(name, &class),
        };

        std::mem::forget(class);
        std::mem::forget(obj);
        ret
    };
    match ret {
        Ok(ret) => ret,
        Err(error) => error_throwable(&error),
    }
}

#[no_mangle]
extern "C" fn object_rs_interface_method_invoke(
    _object: OpaqueType,
    object_impl: OpaqueType,
    method: OpaqueType,
    args_p: OpaqueTypeList,
    size: usize,
) -> OpaqueType {
    let ret = unsafe {
        let object_impl_ptr = object_impl as *mut object::Object;
        let obj = Box::from_raw(object_impl_ptr);
        let class = Box::from_raw(obj.class);
        let args = object_args(std::slice::from_raw_parts(args_p, size));
        let name = CStr::from_ptr(method_name(method))
            .to_str()
            .expect("Unable to get method name");
        let ret = obj.instance.call(name, args, &class);

        std::mem::forget(class);
        std::mem::forget(obj);
        ret
    };
    match ret {
        Ok(ret) => unsafe { return_value(ret) },
        Err(error) => error_throwable(&error),
    }
}

#[no_mangle]
extern "C" fn object_rs_interface_method_await(
    _object: OpaqueType,
    _object_impl: OpaqueType,
    _method: OpaqueType,
    _args_p: OpaqueTypeList,
    _size: usize,
) -> OpaqueType {
    eprintln!("Rust Loader: Object await not implemented");
    0 as OpaqueType
}
#[no_mangle]
extern "C" fn object_rs_interface_destructor(
    _object: OpaqueType,
    _object_impl: OpaqueType,
) -> c_int {
    eprintln!("Rust Loader: Object destructor not implemented");
    0
}

#[no_mangle]
extern "C" fn object_rs_interface_destroy(_object: OpaqueType, object_impl: OpaqueType) {
    if !object_impl.is_null()
        && !rs_loader_destroyed(unsafe { (*(object_impl as *const Object)).loader_impl })
    {
        unsafe {
            let object = Box::from_raw(object_impl as *mut Object);
            drop(object);
        }
    }
}

#[no_mangle]
pub extern "C" fn object_rs_singleton() -> *const ObjectInterface {
    static SINGLETON: ObjectInterface = ObjectInterface {
        create: object_rs_interface_create,
        get: object_rs_interface_get,
        set: object_rs_interface_set,
        method_invoke: object_rs_interface_method_invoke,
        method_await: object_rs_interface_method_await,
        destructor: object_rs_interface_destructor,
        destroy: object_rs_interface_destroy,
    };

    &SINGLETON
}
