#![allow(dead_code)] // Disable warnings for unused code

use std::any::*;
use std::cell::Ref;
use std::cell::RefCell;
use std::cell::RefMut;
use std::collections::HashMap;
use std::convert::TryInto;
use std::fmt;
use std::mem::ManuallyDrop;
use std::sync::Arc;
type Result<T, E = Error> = core::result::Result<T, E>;
use std::os::raw::{c_char, c_double, c_float, c_int, c_long, c_short, c_void};

unsafe extern "C" {
    fn value_type_count(v: *mut c_void) -> c_int;
    fn value_type_id(v: *mut c_void) -> c_int;
    fn value_type_size(v: *mut c_void) -> usize;
    // fn metacall_value_id(v: *mut c_void) -> c_int;
    fn metacall_value_to_int(v: *mut c_void) -> c_int;
    fn metacall_value_to_bool(v: *mut c_void) -> c_int;
    fn metacall_value_to_char(v: *mut c_void) -> c_char;
    fn metacall_value_to_long(v: *mut c_void) -> c_long;
    fn metacall_value_to_short(v: *mut c_void) -> c_short;
    fn metacall_value_to_float(v: *mut c_void) -> c_float;
    fn metacall_value_to_double(v: *mut c_void) -> c_double;
    fn metacall_value_to_array(v: *mut c_void) -> *mut *mut c_void;
    fn metacall_value_to_map(v: *mut c_void) -> *mut *mut c_void;
    fn metacall_value_to_ptr(v: *mut c_void) -> *mut c_void;
    fn metacall_value_to_string(v: *mut c_void) -> *mut c_char;
    // fn metacall_function(cfn: *const c_char) -> *mut c_void;
    fn metacall_value_create_int(i: c_int) -> *mut c_void;
    fn metacall_value_create_bool(b: c_int) -> *mut c_void;
    fn metacall_value_create_long(l: c_long) -> *mut c_void;
    fn metacall_value_create_char(st: c_char) -> *mut c_void;
    fn metacall_value_create_short(s: c_short) -> *mut c_void;
    fn metacall_value_create_float(f: c_float) -> *mut c_void;
    fn metacall_value_create_double(d: c_double) -> *mut c_void;
    fn metacall_value_create_string(st: *const c_char, ln: usize) -> *mut c_void;
    fn metacall_value_create_array(values: *const *mut c_void, size: usize) -> *mut c_void;
    fn metacall_value_create_map(tuples: *const *mut c_void, size: usize) -> *mut c_void;
    fn metacall_value_create_null() -> *mut c_void;
    fn metacall_value_create_ptr(ptr: *const c_void) -> *mut c_void;
    fn metacall_value_destroy(v: *mut c_void);
    fn type_id_name(id: c_int) -> *const c_char;
}

// Values of enum type_primitive_id used for checking the type of the values before converting them,
// this file is compiled into the crates of the scripts (metacall_class), so it cannot use the ones
// of the loader (api/mod.rs)
const TYPE_STRING: c_int = 7;
const TYPE_ARRAY: c_int = 9;
const TYPE_MAP: c_int = 10;

/// Kind of an error, it is the label of the exception of the throwable returned to the caller
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorKind {
    // A value has another type or it does not fit in the type (i.e: a string for an integer)
    Type,
    // The object is already borrowed (i.e: a re-entrant call or the receiver passed as argument)
    Borrow,
    // The Rust code panicked
    Panic,
}

/// Error of a call, a conversion or an access to an attribute, with the message of the exception
#[derive(Clone, Debug)]
pub struct Error {
    pub kind: ErrorKind,
    pub message: String,
}

impl Error {
    pub fn type_error(message: impl Into<String>) -> Self {
        Self {
            kind: ErrorKind::Type,
            message: message.into(),
        }
    }

    pub fn borrow_error(message: impl Into<String>) -> Self {
        Self {
            kind: ErrorKind::Borrow,
            message: message.into(),
        }
    }

    pub fn panic(message: impl Into<String>) -> Self {
        Self {
            kind: ErrorKind::Panic,
            message: message.into(),
        }
    }

    /// The error of the argument @index of a call (i.e: argument 1: expected a number, got String)
    pub fn argument(self, index: usize) -> Self {
        Self {
            kind: self.kind,
            message: format!("argument {}: {}", index, self.message),
        }
    }

    /// Label of the exception (i.e: TypeError)
    pub fn label(&self) -> &'static str {
        match self.kind {
            ErrorKind::Type => "TypeError",
            ErrorKind::Borrow => "BorrowError",
            ErrorKind::Panic => "Panic",
        }
    }
}

/// Error of a call with less arguments than the signature
fn missing_argument(index: usize, count: usize) -> Error {
    Error::type_error(format!(
        "expected at least {} arguments, got {}",
        index + 1,
        count
    ))
}

/// Runs the Rust code of a function, a method, a constructor or an attribute, a panic is returned
/// as an error instead of unwinding through the C interface (which aborts the process)
fn catch<R>(call: impl FnOnce() -> R) -> Result<R> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(call)).map_err(|payload| {
        let message = payload
            .downcast_ref::<&str>()
            .map(|message| message.to_string())
            .or_else(|| payload.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| String::from("the Rust code panicked"));

        Error::panic(message)
    })
}

/// Name of the type of a MetaCall value (i.e: String) for the messages of the errors
fn value_type_name(val: MetacallValue) -> String {
    let name = unsafe { type_id_name(value_type_id(val)) };

    if name.is_null() {
        return String::from("an unknown type");
    }

    unsafe { std::ffi::CStr::from_ptr(name) }
        .to_string_lossy()
        .into_owned()
}

type Attributes = HashMap<&'static str, AttributeGetter>;
type AttributeSetters = HashMap<&'static str, AttributeSetter>;
type ObjectFields = HashMap<&'static str, ObjectField>;
type InstanceMethods = HashMap<&'static str, InstanceMethod>;
type ClassMethods = HashMap<&'static str, ClassMethod>;
pub type MetacallValue = *mut c_void;

#[repr(C)]
#[derive(Clone)]
pub struct Class {
    /// The class name. Defaults to the `std::any::type_name`
    pub name: String,
    pub type_id: TypeId,
    constructor: Option<Constructor>,
    attributes: Attributes,
    attr_setters: AttributeSetters,
    object_fields: ObjectFields,
    instance_methods: InstanceMethods,
    pub class_methods: ClassMethods,
}

impl Class {
    pub fn builder<T: 'static>() -> ClassBuilder<T> {
        ClassBuilder::new()
    }

    /// Fields whose type is a class (i.e: the field inner of Outer)
    pub fn object_fields(&self) -> &ObjectFields {
        &self.object_fields
    }

    /// Creates an instance with the constructor, it fails if the struct has no constructor (new) or
    /// if the arguments are not valid (i.e: an object of another class or less arguments)
    pub fn init(&self, fields: Vec<MetacallArg>) -> Result<Instance> {
        self.constructor
            .as_ref()
            .ok_or_else(|| Error::type_error("the struct has no constructor (new)"))?
            .invoke(fields)
    }

    pub fn call(&self, attr: &str, args: Vec<MetacallArg>) -> Result<MetacallReturn> {
        let attr = self
            .class_methods
            .get(attr)
            .unwrap_or_else(|| panic!("Unable to get {} from {}", attr, self.name));

        attr.clone().invoke(args)
    }

    fn get_method(&self, name: &str) -> Option<InstanceMethod> {
        self.instance_methods.get(name).cloned()
    }
}

#[derive(Clone)]
pub struct ClassBuilder<T> {
    class: Class,
    /// A type marker. Used to ensure methods have the correct type.
    ty: std::marker::PhantomData<T>,
}

impl<T> ClassBuilder<T>
where
    T: 'static,
{
    /// Create a new class builder.
    fn new() -> Self {
        let fq_name = std::any::type_name::<T>().to_string();
        let short_name = fq_name.split("::").last().expect("type has invalid name");
        Self {
            class: Class {
                name: short_name.to_string(),
                constructor: None,
                attributes: Attributes::new(),
                attr_setters: AttributeSetters::new(),
                object_fields: ObjectFields::new(),
                instance_methods: InstanceMethods::new(),
                class_methods: ClassMethods::new(),
                type_id: TypeId::of::<T>(),
            },
            ty: std::marker::PhantomData,
        }
    }
    /// Set the name of the polar class.
    pub fn name(mut self, name: &str) -> Self {
        self.class.name = name.to_string();
        self
    }

    /// Finish building a build the class
    pub fn build(self) -> Class {
        self.class
    }

    pub fn add_attribute_getter<F, R>(mut self, name: &'static str, f: F) -> Self
    where
        F: Fn(&T) -> R + Send + Sync + 'static,
        R: ToMetaResult,
        T: 'static,
    {
        self.class.attributes.insert(name, AttributeGetter::new(f));
        self
    }

    pub fn add_attribute_setter<F, Arg>(mut self, name: &'static str, f: F) -> Self
    where
        Arg: FromMeta,
        F: Fn(Arg, &mut T) + 'static,
        T: 'static,
    {
        self.class
            .attr_setters
            .insert(name, AttributeSetter::new(f));
        self
    }

    /// Adds a field whose type is a class (i.e: the field inner of Outer), its value is a child
    /// object of the object of the class, @get and @get_mut project the struct into the field
    pub fn add_attribute_object<R, G, M>(mut self, name: &'static str, get: G, get_mut: M) -> Self
    where
        R: Clone + Send + Sync + 'static,
        G: Fn(&T) -> &R + Send + Sync + 'static,
        M: Fn(&mut T) -> &mut R + Send + Sync + 'static,
        T: 'static,
    {
        self.class
            .object_fields
            .insert(name, ObjectField::new::<T, R, G, M>(get, get_mut));
        self
    }

    /// Adds a field whose type is a class which does not implement Clone, its child object can be
    /// used but the field cannot be set (the value of an object cannot be cloned into it)
    pub fn add_attribute_object_readonly<R, G, M>(
        mut self,
        name: &'static str,
        get: G,
        get_mut: M,
    ) -> Self
    where
        R: Send + Sync + 'static,
        G: Fn(&T) -> &R + Send + Sync + 'static,
        M: Fn(&mut T) -> &mut R + Send + Sync + 'static,
        T: 'static,
    {
        self.class
            .object_fields
            .insert(name, ObjectField::new_readonly::<T, R, G, M>(get, get_mut));
        self
    }

    pub fn with_constructor<F, Args>(f: F) -> Self
    where
        F: Functor<Args, Result = T>,
        T: Send + Sync,
        Args: FromMetaList,
    {
        let mut class: ClassBuilder<T> = ClassBuilder::new();
        class = class.set_constructor(f);
        class
    }

    pub fn set_constructor<F, Args>(mut self, f: F) -> Self
    where
        F: Functor<Args, Result = T>,
        T: Send + Sync,
        Args: FromMetaList,
    {
        self.class.constructor = Some(Constructor::new(f));
        self
    }

    pub fn add_method<F, Args, R>(mut self, name: &'static str, f: F) -> Self
    where
        Args: FromMetaList,
        F: Method<T, Args, Result = R>,
        R: ToMetaResult + 'static,
    {
        self.class
            .instance_methods
            .insert(name, InstanceMethod::new(f));
        self
    }

    /// Adds a method which returns a value of a class (i.e: Inner), the loader creates its object
    pub fn add_method_object<F, Args, R>(mut self, name: &'static str, f: F) -> Self
    where
        Args: FromMetaList,
        F: Method<T, Args, Result = R>,
        R: Send + Sync + 'static,
    {
        self.class
            .instance_methods
            .insert(name, InstanceMethod::new_object(f));
        self
    }

    /// Adds a method whose receiver is mutable (&mut self)
    pub fn add_method_mut<F, Args, R>(mut self, name: &'static str, f: F) -> Self
    where
        Args: FromMetaList,
        F: MethodMut<T, Args, Result = R>,
        R: ToMetaResult + 'static,
    {
        self.class
            .instance_methods
            .insert(name, InstanceMethod::new_mut(f));
        self
    }

    /// Adds a method whose receiver is mutable (&mut self) and which returns a value of a class
    /// (i.e: Inner), the loader creates its object
    pub fn add_method_object_mut<F, Args, R>(mut self, name: &'static str, f: F) -> Self
    where
        Args: FromMetaList,
        F: MethodMut<T, Args, Result = R>,
        R: Send + Sync + 'static,
    {
        self.class
            .instance_methods
            .insert(name, InstanceMethod::new_object_mut(f));
        self
    }

    /// Adds a static method which returns a value of a class (i.e: Inner), the loader creates its object
    pub fn add_class_method_object<F, Args, R>(mut self, name: &'static str, f: F) -> Self
    where
        F: Functor<Args, Result = R>,
        Args: FromMetaList,
        R: Send + Sync + 'static,
    {
        self.class
            .class_methods
            .insert(name, ClassMethod::new_object(f));
        self
    }

    pub fn add_class_method<F, Args, R>(mut self, name: &'static str, f: F) -> Self
    where
        F: Functor<Args, Result = R>,
        Args: FromMetaList,
        R: ToMetaResult + std::fmt::Debug + 'static,
    {
        self.class.class_methods.insert(name, ClassMethod::new(f));
        self
    }
}

type ProjectFn = dyn Fn(&(dyn Any + Send + Sync)) -> &(dyn Any + Send + Sync) + Send + Sync;
type ProjectMutFn =
    dyn Fn(&mut (dyn Any + Send + Sync)) -> &mut (dyn Any + Send + Sync) + Send + Sync;

/// Projection of a struct into one of its fields (i.e: from Outer into its field inner)
#[derive(Clone)]
pub struct Projection {
    get: Arc<ProjectFn>,
    get_mut: Arc<ProjectMutFn>,
    // Type of the field, it is the type of the instances which view it
    type_id: TypeId,
    debug_type_name: &'static str,
}

/// Constrains a closure to the signature of a projection, so the reference to the field is
/// coerced into a reference to Any
fn project<F>(f: F) -> F
where
    F: Fn(&(dyn Any + Send + Sync)) -> &(dyn Any + Send + Sync),
{
    f
}

fn project_mut<F>(f: F) -> F
where
    F: Fn(&mut (dyn Any + Send + Sync)) -> &mut (dyn Any + Send + Sync),
{
    f
}

type ObjectFieldSetterFn = dyn Fn(&Instance, &Instance) -> Result<()> + Send + Sync;

/// Field whose type is a class (i.e: the field inner of Outer), its value is a child object
/// which views the field in the storage of the parent object, so both share the value, the
/// class of the field is the implementation of the type of the attribute
#[derive(Clone)]
pub struct ObjectField {
    projection: Projection,
    // Clones the value of an object of the class of the field into the field, it is None when
    // the class does not implement Clone
    setter: Option<Arc<ObjectFieldSetterFn>>,
}

impl ObjectField {
    /// Projection of the struct (T) into the field (R)
    fn projection<T, R, G, M>(get: G, get_mut: M) -> Projection
    where
        T: 'static,
        R: Send + Sync + 'static,
        G: Fn(&T) -> &R + Send + Sync + 'static,
        M: Fn(&mut T) -> &mut R + Send + Sync + 'static,
    {
        Projection {
            get: Arc::new(project(move |value| {
                get(value.downcast_ref::<T>().expect("Unable to downcast"))
            })),
            get_mut: Arc::new(project_mut(move |value| {
                get_mut(value.downcast_mut::<T>().expect("Unable to downcast"))
            })),
            type_id: TypeId::of::<R>(),
            debug_type_name: std::any::type_name::<R>(),
        }
    }

    fn new<T, R, G, M>(get: G, get_mut: M) -> Self
    where
        T: 'static,
        R: Clone + Send + Sync + 'static,
        G: Fn(&T) -> &R + Send + Sync + 'static,
        M: Fn(&mut T) -> &mut R + Send + Sync + 'static,
    {
        let projection = Self::projection::<T, R, G, M>(get, get_mut);
        let field = projection.clone();

        Self {
            projection,
            setter: Some(Arc::new(move |value: &Instance, receiver: &Instance| {
                // The value is cloned before borrowing the receiver, both can share the storage
                // (i.e: setting the field of an object with the object of the same field), it
                // fails if the value is an instance of another type (i.e: an object of another class)
                // or if the value or the receiver are already borrowed (i.e: a re-entrant call)
                let value = value
                    .try_borrow()
                    .ok_or_else(|| Error::borrow_error("the value is already borrowed mutably"))?
                    .downcast_ref::<R>()
                    .ok_or_else(|| {
                        Error::type_error(format!(
                            "expected an object of type {}",
                            std::any::type_name::<R>()
                        ))
                    })?
                    .clone();
                let mut receiver = receiver
                    .try_borrow_mut()
                    .ok_or_else(|| Error::borrow_error("the object is already borrowed"))?;

                *(field.get_mut)(&mut *receiver)
                    .downcast_mut::<R>()
                    .expect("Unable to downcast") = value;

                Ok(())
            })),
        }
    }

    fn new_readonly<T, R, G, M>(get: G, get_mut: M) -> Self
    where
        T: 'static,
        R: Send + Sync + 'static,
        G: Fn(&T) -> &R + Send + Sync + 'static,
        M: Fn(&mut T) -> &mut R + Send + Sync + 'static,
    {
        Self {
            projection: Self::projection::<T, R, G, M>(get, get_mut),
            setter: None,
        }
    }

    /// Instance of the child object, it views the field in the instance of the parent
    pub fn instance(&self, parent: &Instance) -> Instance {
        parent.project(&self.projection)
    }

    /// Clones the value of the instance of an object (@value) into the field of @receiver, it
    /// fails if the value does not have the type of the field
    pub fn set(&self, value: &Instance, receiver: &Instance) -> Result<()> {
        match &self.setter {
            Some(setter) => setter(value, receiver),
            None => Err(Error::type_error(
                "the attribute cannot be set, its class does not implement Clone",
            )),
        }
    }

    /// The field can be set, its class implements Clone
    pub fn settable(&self) -> bool {
        self.setter.is_some()
    }

    /// Type of the field (i.e: Inner for the field inner of Outer)
    pub fn type_id(&self) -> TypeId {
        self.projection.type_id
    }
}

#[repr(C)]
#[derive(Clone)]
pub struct Instance {
    inner: Arc<RefCell<dyn std::any::Any + Send + Sync>>,
    // Projections from the storage into the value, it is empty if the instance owns the value,
    // the instance of a child object (i.e: outer.inner) views a field of the storage of its parent
    path: Vec<Projection>,
    // Type of the value (i.e: Inner), the type of the field for the instances which view a field
    type_id: TypeId,
    debug_type_name: &'static str,
}

impl fmt::Debug for Instance {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "Instance<{}>", self.debug_type_name)
    }
}

impl Instance {
    /// Create a new instance
    pub fn new<T: Send + Sync + 'static>(instance: T) -> Self {
        Self {
            inner: Arc::new(RefCell::new(instance)),
            path: Vec::new(),
            type_id: TypeId::of::<T>(),
            debug_type_name: std::any::type_name::<T>(),
        }
    }

    /// Instance which views a field of this instance, it shares the storage
    fn project(&self, projection: &Projection) -> Self {
        let mut path = self.path.clone();

        path.push(projection.clone());

        Self {
            inner: self.inner.clone(),
            path,
            type_id: projection.type_id,
            debug_type_name: projection.debug_type_name,
        }
    }

    /// Check whether this is an instance of `class`
    pub fn instance_of(&self, class: &Class) -> bool {
        self.type_id() == class.type_id
    }

    /// Type of the value of the instance (i.e: Inner)
    pub fn type_id(&self) -> std::any::TypeId {
        self.type_id
    }

    /// Get the canonical name of this instance.
    pub fn name<'a>(&self) -> &'a str {
        self.debug_type_name
    }

    /// Lookup an attribute on the instance via the registered `Class`
    pub fn get_attr(&self, name: &str, class: &Class) -> Result<MetacallValue> {
        let attr = class
            .attributes
            .get(name)
            .unwrap_or_else(|| panic!("Unable to find attribute {} from {}", name, self.name()))
            .clone();
        attr.invoke(self)
    }
    pub fn set_attr(&mut self, name: &str, value: MetacallValue, class: &Class) -> Result<()> {
        let attr = class
            .attr_setters
            .get(name)
            .unwrap_or_else(|| panic!("Unable to find attribute {} from {}", name, self.name()))
            .clone();
        attr.invoke(value, self)
    }

    /// Borrows the value, it returns None if it is borrowed mutably
    pub fn try_borrow(&self) -> Option<Ref<'_, dyn std::any::Any + Send + Sync>> {
        let value = self.inner.as_ref().try_borrow().ok()?;

        Some(self.path.iter().fold(value, |value, projection| {
            Ref::map(value, |value| (projection.get)(value))
        }))
    }

    /// Borrows the value mutably, it returns None if it is already borrowed
    pub fn try_borrow_mut(&self) -> Option<RefMut<'_, dyn std::any::Any + Send + Sync>> {
        let value = self.inner.as_ref().try_borrow_mut().ok()?;

        Some(self.path.iter().fold(value, |value, projection| {
            RefMut::map(value, |value| (projection.get_mut)(value))
        }))
    }

    pub fn call(
        &self,
        name: &str,
        args: Vec<MetacallArg>,
        class: &Class,
    ) -> Result<MetacallReturn> {
        let method = class
            .get_method(name)
            .unwrap_or_else(|| panic!("Unable to find method {} from {}", name, self.name()));
        method.invoke(self, args)
    }
}

pub trait Functor<Args = ()>: Send + Sync + 'static {
    type Result;

    fn invoke(&self, args: Args) -> Self::Result;
}

/// Similar to a `Functor` but also takes an explicit `receiver`
/// parameter than is the first argument of the call (i.e. the `self` param);
pub trait Method<Receiver, Args = ()>: Send + Sync + 'static {
    type Result;

    fn invoke(&self, receiver: &Receiver, args: Args) -> Self::Result;
}

/// Same as `Method` but the receiver is mutable (i.e. the `&mut self` param)
pub trait MethodMut<Receiver, Args = ()>: Send + Sync + 'static {
    type Result;

    fn invoke(&self, receiver: &mut Receiver, args: Args) -> Self::Result;
}

macro_rules! tuple_impls {
    ( $( $name:ident )* ) => {
        impl<Fun, Res, $($name),*> Functor<($($name,)*)> for Fun
        where
            Fun: Fn($($name),*) -> Res + Send + Sync + 'static
        {
            type Result = Res;

            fn invoke(&self, args: ($($name,)*)) -> Self::Result {
                #[allow(non_snake_case)]
                let ($($name,)*) = args;
                (self)($($name,)*)
            }
        }

        impl<Fun, Res, Receiver, $($name),*> Method<Receiver, ($($name,)*)> for Fun
        where
            Fun: Fn(&Receiver, $($name),*) -> Res + Send + Sync + 'static,
        {
            type Result = Res;

            fn invoke(&self, receiver: &Receiver, args: ($($name,)*)) -> Self::Result {
                #[allow(non_snake_case)]
                let ($($name,)*) = args;
                (self)(receiver, $($name,)*)
            }
        }

        impl<Fun, Res, Receiver, $($name),*> MethodMut<Receiver, ($($name,)*)> for Fun
        where
            Fun: Fn(&mut Receiver, $($name),*) -> Res + Send + Sync + 'static,
        {
            type Result = Res;

            fn invoke(&self, receiver: &mut Receiver, args: ($($name,)*)) -> Self::Result {
                #[allow(non_snake_case)]
                let ($($name,)*) = args;
                (self)(receiver, $($name,)*)
            }
        }
    };
}

tuple_impls! {}
tuple_impls! { A }
tuple_impls! { A B }
tuple_impls! { A B C }
tuple_impls! { A B C D }
tuple_impls! { A B C D E }
tuple_impls! { A B C D E F }
tuple_impls! { A B C D E F G }
tuple_impls! { A B C D E F G H }
tuple_impls! { A B C D E F G H I }
tuple_impls! { A B C D E F G H I J }
tuple_impls! { A B C D E F G H I J K }
tuple_impls! { A B C D E F G H I J K L }
tuple_impls! { A B C D E F G H I J K L M }
tuple_impls! { A B C D E F G H I J K L M N }
tuple_impls! { A B C D E F G H I J K L M N O }
tuple_impls! { A B C D E F G H I J K L M N O P }

fn join<A, B>(left: Result<A>, right: Result<B>) -> Result<(A, B)> {
    left.and_then(|l| right.map(|r| (l, r)))
}

/// Value returned by a function or a method, the values of the classes (i.e: Inner) are returned
/// as instances, the loader creates their objects with the class of the return type of the signature
pub enum MetacallReturn {
    Value(MetacallValue),
    Object(Instance),
}

type TypeErasedFunction<R> = Arc<dyn Fn(Vec<MetacallArg>) -> Result<R> + Send + Sync>;
type TypeErasedMethod<R> = Arc<dyn Fn(&Instance, Vec<MetacallArg>) -> Result<R> + Send + Sync>;

#[repr(C)]
#[derive(Clone)]
pub struct Constructor(TypeErasedFunction<Instance>);

impl Constructor {
    pub fn new<Args, F>(f: F) -> Self
    where
        Args: FromMetaList,
        F: Functor<Args>,
        F::Result: Send + Sync + 'static,
    {
        Constructor(Arc::new(move |args: Vec<MetacallArg>| {
            unsafe { Args::from_meta_list(&args) }
                .and_then(|args| catch(|| f.invoke(args)).map(Instance::new))
        }))
    }

    pub fn invoke(&self, args: Vec<MetacallArg>) -> Result<Instance> {
        self.0(args)
    }
}

type AttributeGetterFn = dyn Fn(&Instance) -> Result<MetacallValue> + Send + Sync;

#[derive(Clone)]
pub struct AttributeGetter(Arc<AttributeGetterFn>);
impl AttributeGetter {
    pub fn new<T, F, R>(f: F) -> Self
    where
        T: 'static,
        F: Fn(&T) -> R + Send + Sync + 'static,
        R: ToMetaResult,
    {
        Self(Arc::new(move |receiver| {
            // The object is borrowed mutably (i.e: a re-entrant call from a method with &mut self)
            let borrowed_receiver = receiver
                .try_borrow()
                .ok_or_else(|| Error::borrow_error("the object is already borrowed mutably"))?;
            let receiver = borrowed_receiver
                .downcast_ref::<T>()
                .expect("Unable to downcast");
            catch(|| f(receiver))?.to_meta_result()
        }))
    }

    pub fn invoke(&self, receiver: &Instance) -> Result<MetacallValue> {
        self.0(receiver)
    }
}

type AttributeSetterFn = dyn Fn(MetacallValue, &mut Instance) -> Result<()>;

#[derive(Clone)]
pub struct AttributeSetter(Arc<AttributeSetterFn>);
impl AttributeSetter {
    pub fn new<T, F, Arg>(f: F) -> Self
    where
        T: 'static,
        Arg: FromMeta,
        F: Fn(Arg, &mut T) + 'static,
    {
        Self(Arc::new(move |value, receiver| {
            // The value is converted before borrowing the receiver, it fails if the value has
            // another type or if the object is already borrowed (i.e: a re-entrant call)
            let value = unsafe { FromMeta::from_meta(value) }?;
            let mut borrowed_receiver = receiver
                .try_borrow_mut()
                .ok_or_else(|| Error::borrow_error("the object is already borrowed"))?;
            let receiver = borrowed_receiver
                .downcast_mut::<T>()
                .expect("Unable to downcast");

            catch(|| f(value, receiver))
        }))
    }

    pub fn invoke(&self, value: MetacallValue, receiver: &mut Instance) -> Result<()> {
        self.0(value, receiver)
    }
}

#[derive(Clone)]
pub struct InstanceMethod(TypeErasedMethod<MetacallReturn>);

impl InstanceMethod {
    pub fn new<T, F, Args>(f: F) -> Self
    where
        Args: FromMetaList,
        F: Method<T, Args>,
        F::Result: ToMetaResult,
        T: 'static,
    {
        Self(Arc::new(
            move |receiver: &Instance, args: Vec<MetacallArg>| {
                // The object is borrowed mutably (i.e: a re-entrant call from a method with &mut self)
                let borrowed_receiver = receiver
                    .try_borrow()
                    .ok_or_else(|| Error::borrow_error("the object is already borrowed mutably"))?;
                let receiver = Ok(borrowed_receiver
                    .downcast_ref::<T>()
                    .expect("Unable to downcast"));

                let args = unsafe { Args::from_meta_list(&args) };

                join(receiver, args).and_then(|(receiver, args)| {
                    catch(|| f.invoke(receiver, args))?
                        .to_meta_result()
                        .map(MetacallReturn::Value)
                })
            },
        ))
    }

    /// Method which returns a value of a class, it is returned as an instance
    pub fn new_object<T, F, Args>(f: F) -> Self
    where
        Args: FromMetaList,
        F: Method<T, Args>,
        F::Result: Send + Sync + 'static,
        T: 'static,
    {
        Self(Arc::new(
            move |receiver: &Instance, args: Vec<MetacallArg>| {
                // The object is borrowed mutably (i.e: a re-entrant call from a method with &mut self)
                let borrowed_receiver = receiver
                    .try_borrow()
                    .ok_or_else(|| Error::borrow_error("the object is already borrowed mutably"))?;
                let receiver = Ok(borrowed_receiver
                    .downcast_ref::<T>()
                    .expect("Unable to downcast"));

                let args = unsafe { Args::from_meta_list(&args) };

                join(receiver, args).and_then(|(receiver, args)| {
                    catch(|| f.invoke(receiver, args))
                        .map(|value| MetacallReturn::Object(Instance::new(value)))
                })
            },
        ))
    }

    /// Method whose receiver is mutable (&mut self), the receiver is borrowed mutably before the
    /// arguments are converted, so the call fails instead of panicking when the object is already
    /// borrowed (i.e: re-entrant call) or when it is also an argument of the call (i.e: a.f(a))
    pub fn new_mut<T, F, Args>(f: F) -> Self
    where
        Args: FromMetaList,
        F: MethodMut<T, Args>,
        F::Result: ToMetaResult,
        T: 'static,
    {
        Self(Arc::new(
            move |receiver: &Instance, args: Vec<MetacallArg>| {
                let mut borrowed_receiver = receiver
                    .try_borrow_mut()
                    .ok_or_else(|| Error::borrow_error("the object is already borrowed"))?;
                let receiver = borrowed_receiver
                    .downcast_mut::<T>()
                    .expect("Unable to downcast");

                let args = unsafe { Args::from_meta_list(&args) }?;

                catch(|| f.invoke(receiver, args))?
                    .to_meta_result()
                    .map(MetacallReturn::Value)
            },
        ))
    }

    /// Method whose receiver is mutable (&mut self) which returns a value of a class, it is
    /// returned as an instance (see new_mut)
    pub fn new_object_mut<T, F, Args>(f: F) -> Self
    where
        Args: FromMetaList,
        F: MethodMut<T, Args>,
        F::Result: Send + Sync + 'static,
        T: 'static,
    {
        Self(Arc::new(
            move |receiver: &Instance, args: Vec<MetacallArg>| {
                let mut borrowed_receiver = receiver
                    .try_borrow_mut()
                    .ok_or_else(|| Error::borrow_error("the object is already borrowed"))?;
                let receiver = borrowed_receiver
                    .downcast_mut::<T>()
                    .expect("Unable to downcast");

                let args = unsafe { Args::from_meta_list(&args) }?;

                catch(|| f.invoke(receiver, args))
                    .map(|value| MetacallReturn::Object(Instance::new(value)))
            },
        ))
    }

    pub fn invoke(&self, receiver: &Instance, args: Vec<MetacallArg>) -> Result<MetacallReturn> {
        self.0(receiver, args)
    }
}

#[derive(Clone)]
pub struct ClassMethod(TypeErasedFunction<MetacallReturn>);

impl ClassMethod {
    pub fn new<F, Args>(f: F) -> Self
    where
        Args: FromMetaList,
        F: Functor<Args>,
        F::Result: ToMetaResult + std::fmt::Debug,
    {
        Self(Arc::new(move |args: Vec<MetacallArg>| {
            unsafe { Args::from_meta_list(&args) }.and_then(|args| {
                catch(|| f.invoke(args))?
                    .to_meta_result()
                    .map(MetacallReturn::Value)
            })
        }))
    }

    /// Function which returns a value of a class, it is returned as an instance
    pub fn new_object<F, Args>(f: F) -> Self
    where
        Args: FromMetaList,
        F: Functor<Args>,
        F::Result: Send + Sync + 'static,
    {
        Self(Arc::new(move |args: Vec<MetacallArg>| {
            unsafe { Args::from_meta_list(&args) }.and_then(|args| {
                catch(|| f.invoke(args)).map(|value| MetacallReturn::Object(Instance::new(value)))
            })
        }))
    }

    pub fn invoke(&self, args: Vec<MetacallArg>) -> Result<MetacallReturn> {
        self.0(args)
    }
}

#[repr(C)]
#[derive(Clone)]
pub struct Function(TypeErasedFunction<MetacallReturn>);

impl Function {
    pub fn new<F, Args>(f: F) -> Self
    where
        Args: FromMetaList,
        F: Functor<Args>,
        F::Result: ToMetaResult + std::fmt::Debug,
    {
        Self(Arc::new(move |args: Vec<MetacallArg>| {
            unsafe { Args::from_meta_list(&args) }.and_then(|args| {
                catch(|| f.invoke(args))?
                    .to_meta_result()
                    .map(MetacallReturn::Value)
            })
        }))
    }

    /// Function which returns a value of a class, it is returned as an instance
    pub fn new_object<F, Args>(f: F) -> Self
    where
        Args: FromMetaList,
        F: Functor<Args>,
        F::Result: Send + Sync + 'static,
    {
        Self(Arc::new(move |args: Vec<MetacallArg>| {
            unsafe { Args::from_meta_list(&args) }.and_then(|args| {
                catch(|| f.invoke(args)).map(|value| MetacallReturn::Object(Instance::new(value)))
            })
        }))
    }

    pub fn invoke(&self, args: Vec<MetacallArg>) -> Result<MetacallReturn> {
        self.0(args)
    }
}

pub trait ToMetaResult {
    fn to_meta_result(self) -> Result<MetacallValue>;
}

impl ToMetaResult for () {
    fn to_meta_result(self) -> Result<MetacallValue> {
        Ok(unsafe { metacall_value_create_null() })
    }
}

/// None is the null value, the value of Some is converted as its type
impl<T> ToMetaResult for Option<T>
where
    T: ToMetaResult,
{
    fn to_meta_result(self) -> Result<MetacallValue> {
        match self {
            Some(value) => value.to_meta_result(),
            None => Ok(unsafe { metacall_value_create_null() }),
        }
    }
}

impl<T> ToMetaResult for *const T {
    fn to_meta_result(self) -> Result<MetacallValue> {
        Ok(unsafe { metacall_value_create_ptr(self as *const c_void) })
    }
}

impl<T> ToMetaResult for *mut T {
    fn to_meta_result(self) -> Result<MetacallValue> {
        Ok(unsafe { metacall_value_create_ptr(self as *const c_void) })
    }
}

impl ToMetaResult for bool {
    fn to_meta_result(self) -> Result<MetacallValue> {
        Ok(unsafe { metacall_value_create_bool(self as i32) })
    }
}

/// A char is a Unicode scalar value (code point), it always fits in an int
impl ToMetaResult for char {
    fn to_meta_result(self) -> Result<MetacallValue> {
        Ok(unsafe { metacall_value_create_int(self as i32) })
    }
}

impl ToMetaResult for u8 {
    fn to_meta_result(self) -> Result<MetacallValue> {
        Ok(unsafe { metacall_value_create_short(i16::from(self)) })
    }
}

impl ToMetaResult for u16 {
    fn to_meta_result(self) -> Result<MetacallValue> {
        Ok(unsafe { metacall_value_create_int(i32::from(self)) })
    }
}

impl ToMetaResult for u32 {
    fn to_meta_result(self) -> Result<MetacallValue> {
        i64::from(self).to_meta_result()
    }
}

/// The integers without an equivalent in MetaCall are converted into a long,
/// it fails if the value does not fit (same as i64 in 32 bits platforms)
macro_rules! to_meta_result_long {
    ($($t:ty),*) => {$(
        impl ToMetaResult for $t {
            fn to_meta_result(self) -> Result<MetacallValue> {
                i64::try_from(self)
                    .map_err(|_| Error::type_error(format!("{} does not fit in a long", self)))?
                    .to_meta_result()
            }
        }
    )*};
}

to_meta_result_long!(u64, u128, usize, i128, isize);

impl ToMetaResult for i8 {
    fn to_meta_result(self) -> Result<MetacallValue> {
        Ok(unsafe { metacall_value_create_char(self as c_char) })
    }
}

impl ToMetaResult for i16 {
    fn to_meta_result(self) -> Result<MetacallValue> {
        Ok(unsafe { metacall_value_create_short(self) })
    }
}

impl ToMetaResult for i32 {
    fn to_meta_result(self) -> Result<MetacallValue> {
        Ok(unsafe { metacall_value_create_int(self) })
    }
}

impl ToMetaResult for i64 {
    fn to_meta_result(self) -> Result<MetacallValue> {
        // TODO: This issue happens because we do not have a clear type definition in the Core
        // We are not sure yet if we should use fixed sizes in the core, or adapt all the loaders
        // and ports to the standard C int type definition. We should define this but it's not yet.
        // Meanwhile as a workaround, the conversion fails if it does not fit.
        // Here the error is wrose than in rs_port because the bindings.rs are hardcoded,
        // and not regenerated for each target platform so they will break ABI when using this.
        #[cfg(any(target_pointer_width = "32", windows))]
        {
            let value = self
                .try_into()
                .map_err(|_| Error::type_error(format!("{} does not fit in a long", self)))?;

            Ok(unsafe { metacall_value_create_long(value) })
        }
        #[cfg(not(any(target_pointer_width = "32", windows)))]
        {
            Ok(unsafe { metacall_value_create_long(self) })
        }
    }
}

impl ToMetaResult for f32 {
    fn to_meta_result(self) -> Result<MetacallValue> {
        Ok(unsafe { metacall_value_create_float(self) })
    }
}

impl ToMetaResult for f64 {
    fn to_meta_result(self) -> Result<MetacallValue> {
        Ok(unsafe { metacall_value_create_double(self) })
    }
}

/// A MetaCall string keeps its size (the length plus the terminator), so the NUL bytes inside the
/// string are kept, the terminator is added because the string is copied with it
impl ToMetaResult for String {
    fn to_meta_result(self) -> Result<MetacallValue> {
        let length = self.len();
        let mut bytes = self.into_bytes();

        bytes.push(0);

        Ok(unsafe { metacall_value_create_string(bytes.as_ptr() as *const c_char, length) })
    }
}

impl ToMetaResult for &str {
    fn to_meta_result(self) -> Result<MetacallValue> {
        self.to_owned().to_meta_result()
    }
}

/// Destroys the values converted before an element of a container fails, the containers take
/// the ownership of their elements, so they are only destroyed when the container is not created
fn destroy_values(values: Vec<MetacallValue>) {
    for value in values {
        unsafe { metacall_value_destroy(value) };
    }
}

impl<T> ToMetaResult for Vec<T>
where
    T: Clone + ToMetaResult,
{
    fn to_meta_result(self) -> Result<MetacallValue> {
        let mut values = Vec::with_capacity(self.len());

        for value in self {
            match value.to_meta_result() {
                Ok(value) => values.push(value),
                Err(error) => {
                    destroy_values(values);
                    return Err(error);
                }
            }
        }

        Ok(unsafe { metacall_value_create_array(values.as_ptr(), values.len()) })
    }
}

impl<K, V> ToMetaResult for HashMap<K, V>
where
    K: Clone + ToMetaResult,
    V: Clone + ToMetaResult,
{
    fn to_meta_result(self) -> Result<MetacallValue> {
        let mut pairs = Vec::with_capacity(self.len());

        for (key, value) in self {
            let pair = key
                .to_meta_result()
                .and_then(|key| match value.to_meta_result() {
                    Ok(value) => Ok([key, value]),
                    Err(error) => {
                        destroy_values(vec![key]);
                        Err(error)
                    }
                });

            match pair {
                Ok(pair) => {
                    pairs.push(unsafe { metacall_value_create_array(pair.as_ptr(), pair.len()) })
                }
                Err(error) => {
                    destroy_values(pairs);
                    return Err(error);
                }
            }
        }

        Ok(unsafe { metacall_value_create_map(pairs.as_ptr(), pairs.len()) })
    }
}
pub trait FromMetaList {
    /// # Safety
    /// Every value must be a valid MetaCall value pointer for the conversion.
    unsafe fn from_meta_list(values: &[MetacallArg]) -> Result<Self>
    where
        Self: Sized;
}

/// Argument of a function or a method, the objects of the classes of this loader (i.e: an object
/// of Inner) are passed as instances, the loader takes them from the objects
pub enum MetacallArg {
    Value(MetacallValue),
    Object(Instance),
}

/// Conversion of an argument, the values are converted with FromMeta, the objects are only
/// accepted by the arguments whose type is a class (ObjectValue, ObjectRef and ObjectMut)
pub trait FromMetaArg: Sized {
    /// # Safety
    /// The value of the argument must be a valid MetaCall value pointer of a compatible type.
    unsafe fn from_arg(arg: &MetacallArg) -> Result<Self>;
}

impl<T: FromMeta> FromMetaArg for T {
    unsafe fn from_arg(arg: &MetacallArg) -> Result<Self> {
        match arg {
            MetacallArg::Value(value) => unsafe { T::from_meta(*value) },
            MetacallArg::Object(_) => Err(Error::type_error("expected a value, got an object")),
        }
    }
}

/// Argument whose type is a class passed by value (i.e: Inner), the value of the object is
/// cloned, so the object of the caller is not modified
pub struct ObjectValue<T>(T);

impl<T> ObjectValue<T> {
    pub fn into_inner(self) -> T {
        self.0
    }
}

impl<T: Clone + 'static> FromMetaArg for ObjectValue<T> {
    unsafe fn from_arg(arg: &MetacallArg) -> Result<Self> {
        let MetacallArg::Object(instance) = arg else {
            return Err(Error::type_error(format!(
                "expected an object of type {}",
                std::any::type_name::<T>()
            )));
        };

        // The object is borrowed mutably (i.e: by another argument) or it is an object of another class
        let value = instance
            .try_borrow()
            .ok_or_else(|| Error::borrow_error("the object is already borrowed mutably"))?;

        Ok(ObjectValue(
            value
                .downcast_ref::<T>()
                .ok_or_else(|| {
                    Error::type_error(format!(
                        "expected an object of type {}",
                        std::any::type_name::<T>()
                    ))
                })?
                .clone(),
        ))
    }
}

/// Argument whose type is a reference to a class (i.e: &Inner), it borrows the value of the object
///
/// The borrow is kept along with the instance which holds the storage it borrows (owning reference),
/// its lifetime is extended to 'static, it is sound because:
/// - The borrow points to the storage in the heap (Arc<RefCell<_>>), which does not move when the
///   instance is moved, and the instance keeps it alive while the borrow exists.
/// - The borrow is released before the instance (see Drop), whatever the order of the fields.
/// - The fields are private and Deref ties the reference to the lifetime of ObjectRef, so the
///   borrow cannot outlive it (forgetting it only leaks the storage and keeps it borrowed).
/// - The RefCell checks the borrows, so the same object cannot be borrowed mutably and immutably
///   in the same call (i.e: by two arguments), the conversion of the argument fails instead.
pub struct ObjectRef<T: 'static> {
    value: ManuallyDrop<Ref<'static, T>>,
    _instance: Instance,
}

impl<T: 'static> Drop for ObjectRef<T> {
    fn drop(&mut self) {
        // SAFETY: The borrow is released once, before the fields (the instance) are dropped
        unsafe { ManuallyDrop::drop(&mut self.value) };
    }
}

impl<T: 'static> std::ops::Deref for ObjectRef<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.value
    }
}

impl<T: 'static> FromMetaArg for ObjectRef<T> {
    unsafe fn from_arg(arg: &MetacallArg) -> Result<Self> {
        let MetacallArg::Object(instance) = arg else {
            return Err(Error::type_error(format!(
                "expected an object of type {}",
                std::any::type_name::<T>()
            )));
        };

        let instance = instance.clone();

        // The object is borrowed mutably (i.e: by another argument) or it is an object of another class
        let value = instance
            .try_borrow()
            .ok_or_else(|| Error::borrow_error("the object is already borrowed mutably"))?;
        let value = Ref::filter_map(value, |value| value.downcast_ref::<T>()).map_err(|_| {
            Error::type_error(format!(
                "expected an object of type {}",
                std::any::type_name::<T>()
            ))
        })?;

        // SAFETY: The instance holds the storage, it is kept with the borrow and dropped after it
        let value = unsafe { std::mem::transmute::<Ref<'_, T>, Ref<'static, T>>(value) };

        Ok(ObjectRef {
            value: ManuallyDrop::new(value),
            _instance: instance,
        })
    }
}

/// Argument whose type is a mutable reference to a class (i.e: &mut Inner), it borrows the value
/// of the object mutably, so the object of the caller is modified, it is sound for the same
/// reasons as ObjectRef (DerefMut ties the mutable reference to the lifetime of ObjectMut)
pub struct ObjectMut<T: 'static> {
    value: ManuallyDrop<RefMut<'static, T>>,
    _instance: Instance,
}

impl<T: 'static> Drop for ObjectMut<T> {
    fn drop(&mut self) {
        // SAFETY: The borrow is released once, before the fields (the instance) are dropped
        unsafe { ManuallyDrop::drop(&mut self.value) };
    }
}

impl<T: 'static> std::ops::Deref for ObjectMut<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.value
    }
}

impl<T: 'static> std::ops::DerefMut for ObjectMut<T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.value
    }
}

impl<T: 'static> FromMetaArg for ObjectMut<T> {
    unsafe fn from_arg(arg: &MetacallArg) -> Result<Self> {
        let MetacallArg::Object(instance) = arg else {
            return Err(Error::type_error(format!(
                "expected an object of type {}",
                std::any::type_name::<T>()
            )));
        };

        let instance = instance.clone();

        // The object is already borrowed (i.e: it is the receiver of the method or another
        // argument) or it is an object of another class
        let value = instance
            .try_borrow_mut()
            .ok_or_else(|| Error::borrow_error("the object is already borrowed"))?;
        let value = RefMut::filter_map(value, |value| value.downcast_mut::<T>()).map_err(|_| {
            Error::type_error(format!(
                "expected an object of type {}",
                std::any::type_name::<T>()
            ))
        })?;

        // SAFETY: The instance holds the storage, it is kept with the borrow and dropped after it
        let value = unsafe { std::mem::transmute::<RefMut<'_, T>, RefMut<'static, T>>(value) };

        Ok(ObjectMut {
            value: ManuallyDrop::new(value),
            _instance: instance,
        })
    }
}

pub trait FromMeta: Clone {
    /// # Safety
    /// `val` must be a valid MetaCall value pointer of a compatible type.
    unsafe fn from_meta(val: MetacallValue) -> Result<Self>;
}

/// The null value is None, any other value is the value of Some
impl<T> FromMeta for Option<T>
where
    T: FromMeta,
{
    unsafe fn from_meta(val: MetacallValue) -> Result<Self> {
        // TYPE_NULL (see reflect_type_id.h)
        if unsafe { value_type_id(val) } == 14 {
            Ok(None)
        } else {
            unsafe { T::from_meta(val) }.map(Some)
        }
    }
}
impl<T> FromMeta for *const T {
    unsafe fn from_meta(val: MetacallValue) -> Result<Self> {
        Ok(unsafe { metacall_value_to_ptr(val) } as *const T)
    }
}
impl<T> FromMeta for *mut T {
    unsafe fn from_meta(val: MetacallValue) -> Result<Self> {
        Ok(unsafe { metacall_value_to_ptr(val) } as *mut T)
    }
}
impl FromMeta for () {
    unsafe fn from_meta(_val: MetacallValue) -> Result<Self> {
        Ok(())
    }
}
impl FromMeta for bool {
    unsafe fn from_meta(val: MetacallValue) -> Result<Self> {
        Ok(unsafe { metacall_value_to_bool(val) != 0 })
    }
}

// TODO: Finish the whole list of types
enum PrimitiveMetacallProtocolTypes {
    // Bool = 0,
    // Char = 1,
    Short = 2,
    Int = 3,
    Long = 4,
    Float = 5,
    Double = 6,
    // String = 7,
    // Buffer = 8,
    // Array = 9,
    // Map = 10,
    // Pointer = 11,
    // Future = 12,
    // Function = 13,
    // Null = 14,
    // Class = 15,
    // Object = 16,
}

use std::convert::TryFrom;

impl TryFrom<i32> for PrimitiveMetacallProtocolTypes {
    type Error = ();

    fn try_from(v: i32) -> Result<Self, Self::Error> {
        match v {
            x if x == PrimitiveMetacallProtocolTypes::Short as i32 => {
                Ok(PrimitiveMetacallProtocolTypes::Short)
            }
            x if x == PrimitiveMetacallProtocolTypes::Int as i32 => {
                Ok(PrimitiveMetacallProtocolTypes::Int)
            }
            x if x == PrimitiveMetacallProtocolTypes::Long as i32 => {
                Ok(PrimitiveMetacallProtocolTypes::Long)
            }
            x if x == PrimitiveMetacallProtocolTypes::Float as i32 => {
                Ok(PrimitiveMetacallProtocolTypes::Float)
            }
            x if x == PrimitiveMetacallProtocolTypes::Double as i32 => {
                Ok(PrimitiveMetacallProtocolTypes::Double)
            }
            _ => Err(()),
        }
    }
}

macro_rules! convert_to {
    ($t:ty, $val:expr) => {
        unsafe {
            let id = value_type_id($val);

            match id.try_into() {
                Ok(PrimitiveMetacallProtocolTypes::Short) => {
                    Ok(metacall_value_to_short($val) as $t)
                }
                Ok(PrimitiveMetacallProtocolTypes::Int) => Ok(metacall_value_to_int($val) as $t),
                Ok(PrimitiveMetacallProtocolTypes::Long) => Ok(metacall_value_to_long($val) as $t),
                Ok(PrimitiveMetacallProtocolTypes::Float) => {
                    Ok(metacall_value_to_float($val) as $t)
                }
                Ok(PrimitiveMetacallProtocolTypes::Double) => {
                    Ok(metacall_value_to_double($val) as $t)
                }
                // The value is not a number (i.e: a string for an integer)
                Err(_) => Err(Error::type_error(format!(
                    "expected a number, got {}",
                    value_type_name($val)
                ))),
            }
        }
    };
}

impl FromMeta for i8 {
    unsafe fn from_meta(val: MetacallValue) -> Result<Self> {
        Ok(unsafe { metacall_value_to_char(val) as i8 })
    }
}
impl FromMeta for i16 {
    unsafe fn from_meta(val: MetacallValue) -> Result<Self> {
        convert_to!(i16, val)
    }
}
impl FromMeta for i32 {
    unsafe fn from_meta(val: MetacallValue) -> Result<Self> {
        convert_to!(i32, val)
    }
}
impl FromMeta for i64 {
    unsafe fn from_meta(val: MetacallValue) -> Result<Self> {
        convert_to!(i64, val)
    }
}

/// The integers without an equivalent in MetaCall are converted from the number,
/// it fails if the value does not fit (i.e: a negative value into an unsigned)
macro_rules! from_meta_integer {
    ($($t:ty),*) => {$(
        impl FromMeta for $t {
            unsafe fn from_meta(val: MetacallValue) -> Result<Self> {
                convert_to!(i64, val).and_then(|v| {
                    <$t>::try_from(v).map_err(|_| {
                        Error::type_error(format!("{} does not fit in {}", v, stringify!($t)))
                    })
                })
            }
        }
    )*};
}

from_meta_integer!(u8, u16, u32, u64, u128, usize, i128, isize);

/// A char is a Unicode scalar value (code point), it fails if the value is not a valid one
impl FromMeta for char {
    unsafe fn from_meta(val: MetacallValue) -> Result<Self> {
        convert_to!(i64, val).and_then(|v| {
            u32::try_from(v)
                .ok()
                .and_then(char::from_u32)
                .ok_or_else(|| Error::type_error(format!("{} is not a valid char", v)))
        })
    }
}
impl FromMeta for f32 {
    unsafe fn from_meta(val: MetacallValue) -> Result<Self> {
        convert_to!(f32, val)
    }
}
impl FromMeta for f64 {
    unsafe fn from_meta(val: MetacallValue) -> Result<Self> {
        convert_to!(f64, val)
    }
}

impl FromMeta for String {
    unsafe fn from_meta(val: MetacallValue) -> Result<Self> {
        unsafe { <&str>::from_meta(val) }.map(str::to_owned)
    }
}

/// The value must be a string in UTF-8, the data of the other types is not a string, the string
/// is read with its size (without the terminator), so the NUL bytes inside the string are kept
impl FromMeta for &str {
    unsafe fn from_meta(val: MetacallValue) -> Result<Self> {
        if unsafe { value_type_id(val) } != TYPE_STRING {
            return Err(Error::type_error(format!(
                "expected a string, got {}",
                value_type_name(val)
            )));
        }

        let length = unsafe { value_type_size(val) }.saturating_sub(1);
        let bytes = unsafe {
            std::slice::from_raw_parts(metacall_value_to_string(val) as *const u8, length)
        };

        std::str::from_utf8(bytes).map_err(|_| Error::type_error("the string is not valid UTF-8"))
    }
}

impl<T> FromMeta for Vec<T>
where
    T: Clone + FromMeta,
{
    unsafe fn from_meta(val: MetacallValue) -> Result<Self> {
        if unsafe { value_type_id(val) } != TYPE_ARRAY {
            return Err(Error::type_error(format!(
                "expected an array, got {}",
                value_type_name(val)
            )));
        }

        let count = unsafe { value_type_count(val) } as usize;
        if count == 0 {
            return Ok(Vec::new());
        }
        let arr = unsafe { metacall_value_to_array(val) };

        // It fails if an element cannot be converted (i.e: 300 into an u8)
        unsafe { std::slice::from_raw_parts(arr, count) }
            .iter()
            .map(|p| unsafe { FromMeta::from_meta(*p) })
            .collect()
    }
}

impl<K, V> FromMeta for HashMap<K, V>
where
    K: Clone + FromMeta + std::cmp::Eq + std::hash::Hash,
    V: Clone + FromMeta,
{
    unsafe fn from_meta(val: MetacallValue) -> Result<Self> {
        if unsafe { value_type_id(val) } != TYPE_MAP {
            return Err(Error::type_error(format!(
                "expected a map, got {}",
                value_type_name(val)
            )));
        }

        let count = unsafe { value_type_count(val) } as usize;
        if count == 0 {
            return Ok(HashMap::new());
        }
        let map = unsafe { std::slice::from_raw_parts(metacall_value_to_map(val), count) };
        let mut r_map: HashMap<K, V> = HashMap::new();

        // It fails if a key or a value cannot be converted (i.e: 300 into an u8)
        for map_value in map {
            let m_pair =
                unsafe { std::slice::from_raw_parts(metacall_value_to_array(*map_value), 2) };
            let key = unsafe { FromMeta::from_meta(m_pair[0]) }?;
            let val = unsafe { FromMeta::from_meta(m_pair[1]) }?;
            r_map.insert(key, val);
        }

        Ok(r_map)
    }
}

// impl FromMeta for &mut Vec<i32> {
//     fn from_meta(val: MetacallValue) -> Result<Self> {
//         Ok(unsafe {
//             let arr = metacall_value_to_array(val);
//             let count = value_type_count(val);
//             let vec = std::slice::from_raw_parts(arr, count as usize)
//                 .iter()
//                 .map(|p| metacall_value_to_int(*p))
//                 .collect::<Vec<i32>>();
//             vec
//         })
//     }
// }

#[allow(unused)]
impl FromMetaList for () {
    unsafe fn from_meta_list(values: &[MetacallArg]) -> Result<Self> {
        let mut iter = values.iter();
        Ok(())
    }
}
#[allow(unused)]
impl<TupleElement0: FromMetaArg> FromMetaList for (TupleElement0,) {
    unsafe fn from_meta_list(values: &[MetacallArg]) -> Result<Self> {
        let mut iter = values.iter();
        Ok((unsafe {
            TupleElement0::from_arg(
                iter.next()
                    .ok_or_else(|| missing_argument(0, values.len()))?,
            )
        }
        .map_err(|error| error.argument(0))?,))
    }
}
#[allow(unused)]
impl<TupleElement0: FromMetaArg, TupleElement1: FromMetaArg> FromMetaList
    for (TupleElement0, TupleElement1)
{
    unsafe fn from_meta_list(values: &[MetacallArg]) -> Result<Self> {
        let mut iter = values.iter();
        Ok((
            unsafe {
                TupleElement0::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(0, values.len()))?,
                )
            }
            .map_err(|error| error.argument(0))?,
            unsafe {
                TupleElement1::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(1, values.len()))?,
                )
            }
            .map_err(|error| error.argument(1))?,
        ))
    }
}
#[allow(unused)]
impl<TupleElement0: FromMetaArg, TupleElement1: FromMetaArg, TupleElement2: FromMetaArg>
    FromMetaList for (TupleElement0, TupleElement1, TupleElement2)
{
    unsafe fn from_meta_list(values: &[MetacallArg]) -> Result<Self> {
        let mut iter = values.iter();
        Ok((
            unsafe {
                TupleElement0::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(0, values.len()))?,
                )
            }
            .map_err(|error| error.argument(0))?,
            unsafe {
                TupleElement1::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(1, values.len()))?,
                )
            }
            .map_err(|error| error.argument(1))?,
            unsafe {
                TupleElement2::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(2, values.len()))?,
                )
            }
            .map_err(|error| error.argument(2))?,
        ))
    }
}
#[allow(unused)]
impl<
        TupleElement0: FromMetaArg,
        TupleElement1: FromMetaArg,
        TupleElement2: FromMetaArg,
        TupleElement3: FromMetaArg,
    > FromMetaList for (TupleElement0, TupleElement1, TupleElement2, TupleElement3)
{
    unsafe fn from_meta_list(values: &[MetacallArg]) -> Result<Self> {
        let mut iter = values.iter();
        Ok((
            unsafe {
                TupleElement0::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(0, values.len()))?,
                )
            }
            .map_err(|error| error.argument(0))?,
            unsafe {
                TupleElement1::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(1, values.len()))?,
                )
            }
            .map_err(|error| error.argument(1))?,
            unsafe {
                TupleElement2::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(2, values.len()))?,
                )
            }
            .map_err(|error| error.argument(2))?,
            unsafe {
                TupleElement3::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(3, values.len()))?,
                )
            }
            .map_err(|error| error.argument(3))?,
        ))
    }
}
#[allow(unused)]
impl<
        TupleElement0: FromMetaArg,
        TupleElement1: FromMetaArg,
        TupleElement2: FromMetaArg,
        TupleElement3: FromMetaArg,
        TupleElement4: FromMetaArg,
    > FromMetaList
    for (
        TupleElement0,
        TupleElement1,
        TupleElement2,
        TupleElement3,
        TupleElement4,
    )
{
    unsafe fn from_meta_list(values: &[MetacallArg]) -> Result<Self> {
        let mut iter = values.iter();
        Ok((
            unsafe {
                TupleElement0::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(0, values.len()))?,
                )
            }
            .map_err(|error| error.argument(0))?,
            unsafe {
                TupleElement1::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(1, values.len()))?,
                )
            }
            .map_err(|error| error.argument(1))?,
            unsafe {
                TupleElement2::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(2, values.len()))?,
                )
            }
            .map_err(|error| error.argument(2))?,
            unsafe {
                TupleElement3::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(3, values.len()))?,
                )
            }
            .map_err(|error| error.argument(3))?,
            unsafe {
                TupleElement4::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(4, values.len()))?,
                )
            }
            .map_err(|error| error.argument(4))?,
        ))
    }
}
#[allow(unused)]
impl<
        TupleElement0: FromMetaArg,
        TupleElement1: FromMetaArg,
        TupleElement2: FromMetaArg,
        TupleElement3: FromMetaArg,
        TupleElement4: FromMetaArg,
        TupleElement5: FromMetaArg,
    > FromMetaList
    for (
        TupleElement0,
        TupleElement1,
        TupleElement2,
        TupleElement3,
        TupleElement4,
        TupleElement5,
    )
{
    unsafe fn from_meta_list(values: &[MetacallArg]) -> Result<Self> {
        let mut iter = values.iter();
        Ok((
            unsafe {
                TupleElement0::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(0, values.len()))?,
                )
            }
            .map_err(|error| error.argument(0))?,
            unsafe {
                TupleElement1::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(1, values.len()))?,
                )
            }
            .map_err(|error| error.argument(1))?,
            unsafe {
                TupleElement2::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(2, values.len()))?,
                )
            }
            .map_err(|error| error.argument(2))?,
            unsafe {
                TupleElement3::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(3, values.len()))?,
                )
            }
            .map_err(|error| error.argument(3))?,
            unsafe {
                TupleElement4::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(4, values.len()))?,
                )
            }
            .map_err(|error| error.argument(4))?,
            unsafe {
                TupleElement5::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(5, values.len()))?,
                )
            }
            .map_err(|error| error.argument(5))?,
        ))
    }
}
#[allow(unused)]
impl<
        TupleElement0: FromMetaArg,
        TupleElement1: FromMetaArg,
        TupleElement2: FromMetaArg,
        TupleElement3: FromMetaArg,
        TupleElement4: FromMetaArg,
        TupleElement5: FromMetaArg,
        TupleElement6: FromMetaArg,
    > FromMetaList
    for (
        TupleElement0,
        TupleElement1,
        TupleElement2,
        TupleElement3,
        TupleElement4,
        TupleElement5,
        TupleElement6,
    )
{
    unsafe fn from_meta_list(values: &[MetacallArg]) -> Result<Self> {
        let mut iter = values.iter();
        Ok((
            unsafe {
                TupleElement0::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(0, values.len()))?,
                )
            }
            .map_err(|error| error.argument(0))?,
            unsafe {
                TupleElement1::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(1, values.len()))?,
                )
            }
            .map_err(|error| error.argument(1))?,
            unsafe {
                TupleElement2::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(2, values.len()))?,
                )
            }
            .map_err(|error| error.argument(2))?,
            unsafe {
                TupleElement3::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(3, values.len()))?,
                )
            }
            .map_err(|error| error.argument(3))?,
            unsafe {
                TupleElement4::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(4, values.len()))?,
                )
            }
            .map_err(|error| error.argument(4))?,
            unsafe {
                TupleElement5::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(5, values.len()))?,
                )
            }
            .map_err(|error| error.argument(5))?,
            unsafe {
                TupleElement6::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(6, values.len()))?,
                )
            }
            .map_err(|error| error.argument(6))?,
        ))
    }
}
#[allow(unused)]
impl<
        TupleElement0: FromMetaArg,
        TupleElement1: FromMetaArg,
        TupleElement2: FromMetaArg,
        TupleElement3: FromMetaArg,
        TupleElement4: FromMetaArg,
        TupleElement5: FromMetaArg,
        TupleElement6: FromMetaArg,
        TupleElement7: FromMetaArg,
    > FromMetaList
    for (
        TupleElement0,
        TupleElement1,
        TupleElement2,
        TupleElement3,
        TupleElement4,
        TupleElement5,
        TupleElement6,
        TupleElement7,
    )
{
    unsafe fn from_meta_list(values: &[MetacallArg]) -> Result<Self> {
        let mut iter = values.iter();
        Ok((
            unsafe {
                TupleElement0::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(0, values.len()))?,
                )
            }
            .map_err(|error| error.argument(0))?,
            unsafe {
                TupleElement1::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(1, values.len()))?,
                )
            }
            .map_err(|error| error.argument(1))?,
            unsafe {
                TupleElement2::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(2, values.len()))?,
                )
            }
            .map_err(|error| error.argument(2))?,
            unsafe {
                TupleElement3::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(3, values.len()))?,
                )
            }
            .map_err(|error| error.argument(3))?,
            unsafe {
                TupleElement4::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(4, values.len()))?,
                )
            }
            .map_err(|error| error.argument(4))?,
            unsafe {
                TupleElement5::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(5, values.len()))?,
                )
            }
            .map_err(|error| error.argument(5))?,
            unsafe {
                TupleElement6::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(6, values.len()))?,
                )
            }
            .map_err(|error| error.argument(6))?,
            unsafe {
                TupleElement7::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(7, values.len()))?,
                )
            }
            .map_err(|error| error.argument(7))?,
        ))
    }
}
#[allow(unused)]
impl<
        TupleElement0: FromMetaArg,
        TupleElement1: FromMetaArg,
        TupleElement2: FromMetaArg,
        TupleElement3: FromMetaArg,
        TupleElement4: FromMetaArg,
        TupleElement5: FromMetaArg,
        TupleElement6: FromMetaArg,
        TupleElement7: FromMetaArg,
        TupleElement8: FromMetaArg,
    > FromMetaList
    for (
        TupleElement0,
        TupleElement1,
        TupleElement2,
        TupleElement3,
        TupleElement4,
        TupleElement5,
        TupleElement6,
        TupleElement7,
        TupleElement8,
    )
{
    unsafe fn from_meta_list(values: &[MetacallArg]) -> Result<Self> {
        let mut iter = values.iter();
        Ok((
            unsafe {
                TupleElement0::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(0, values.len()))?,
                )
            }
            .map_err(|error| error.argument(0))?,
            unsafe {
                TupleElement1::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(1, values.len()))?,
                )
            }
            .map_err(|error| error.argument(1))?,
            unsafe {
                TupleElement2::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(2, values.len()))?,
                )
            }
            .map_err(|error| error.argument(2))?,
            unsafe {
                TupleElement3::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(3, values.len()))?,
                )
            }
            .map_err(|error| error.argument(3))?,
            unsafe {
                TupleElement4::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(4, values.len()))?,
                )
            }
            .map_err(|error| error.argument(4))?,
            unsafe {
                TupleElement5::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(5, values.len()))?,
                )
            }
            .map_err(|error| error.argument(5))?,
            unsafe {
                TupleElement6::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(6, values.len()))?,
                )
            }
            .map_err(|error| error.argument(6))?,
            unsafe {
                TupleElement7::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(7, values.len()))?,
                )
            }
            .map_err(|error| error.argument(7))?,
            unsafe {
                TupleElement8::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(8, values.len()))?,
                )
            }
            .map_err(|error| error.argument(8))?,
        ))
    }
}
#[allow(unused)]
impl<
        TupleElement0: FromMetaArg,
        TupleElement1: FromMetaArg,
        TupleElement2: FromMetaArg,
        TupleElement3: FromMetaArg,
        TupleElement4: FromMetaArg,
        TupleElement5: FromMetaArg,
        TupleElement6: FromMetaArg,
        TupleElement7: FromMetaArg,
        TupleElement8: FromMetaArg,
        TupleElement9: FromMetaArg,
    > FromMetaList
    for (
        TupleElement0,
        TupleElement1,
        TupleElement2,
        TupleElement3,
        TupleElement4,
        TupleElement5,
        TupleElement6,
        TupleElement7,
        TupleElement8,
        TupleElement9,
    )
{
    unsafe fn from_meta_list(values: &[MetacallArg]) -> Result<Self> {
        let mut iter = values.iter();
        Ok((
            unsafe {
                TupleElement0::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(0, values.len()))?,
                )
            }
            .map_err(|error| error.argument(0))?,
            unsafe {
                TupleElement1::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(1, values.len()))?,
                )
            }
            .map_err(|error| error.argument(1))?,
            unsafe {
                TupleElement2::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(2, values.len()))?,
                )
            }
            .map_err(|error| error.argument(2))?,
            unsafe {
                TupleElement3::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(3, values.len()))?,
                )
            }
            .map_err(|error| error.argument(3))?,
            unsafe {
                TupleElement4::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(4, values.len()))?,
                )
            }
            .map_err(|error| error.argument(4))?,
            unsafe {
                TupleElement5::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(5, values.len()))?,
                )
            }
            .map_err(|error| error.argument(5))?,
            unsafe {
                TupleElement6::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(6, values.len()))?,
                )
            }
            .map_err(|error| error.argument(6))?,
            unsafe {
                TupleElement7::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(7, values.len()))?,
                )
            }
            .map_err(|error| error.argument(7))?,
            unsafe {
                TupleElement8::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(8, values.len()))?,
                )
            }
            .map_err(|error| error.argument(8))?,
            unsafe {
                TupleElement9::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(9, values.len()))?,
                )
            }
            .map_err(|error| error.argument(9))?,
        ))
    }
}
#[allow(unused)]
impl<
        TupleElement0: FromMetaArg,
        TupleElement1: FromMetaArg,
        TupleElement2: FromMetaArg,
        TupleElement3: FromMetaArg,
        TupleElement4: FromMetaArg,
        TupleElement5: FromMetaArg,
        TupleElement6: FromMetaArg,
        TupleElement7: FromMetaArg,
        TupleElement8: FromMetaArg,
        TupleElement9: FromMetaArg,
        TupleElement10: FromMetaArg,
    > FromMetaList
    for (
        TupleElement0,
        TupleElement1,
        TupleElement2,
        TupleElement3,
        TupleElement4,
        TupleElement5,
        TupleElement6,
        TupleElement7,
        TupleElement8,
        TupleElement9,
        TupleElement10,
    )
{
    unsafe fn from_meta_list(values: &[MetacallArg]) -> Result<Self> {
        let mut iter = values.iter();
        Ok((
            unsafe {
                TupleElement0::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(0, values.len()))?,
                )
            }
            .map_err(|error| error.argument(0))?,
            unsafe {
                TupleElement1::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(1, values.len()))?,
                )
            }
            .map_err(|error| error.argument(1))?,
            unsafe {
                TupleElement2::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(2, values.len()))?,
                )
            }
            .map_err(|error| error.argument(2))?,
            unsafe {
                TupleElement3::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(3, values.len()))?,
                )
            }
            .map_err(|error| error.argument(3))?,
            unsafe {
                TupleElement4::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(4, values.len()))?,
                )
            }
            .map_err(|error| error.argument(4))?,
            unsafe {
                TupleElement5::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(5, values.len()))?,
                )
            }
            .map_err(|error| error.argument(5))?,
            unsafe {
                TupleElement6::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(6, values.len()))?,
                )
            }
            .map_err(|error| error.argument(6))?,
            unsafe {
                TupleElement7::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(7, values.len()))?,
                )
            }
            .map_err(|error| error.argument(7))?,
            unsafe {
                TupleElement8::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(8, values.len()))?,
                )
            }
            .map_err(|error| error.argument(8))?,
            unsafe {
                TupleElement9::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(9, values.len()))?,
                )
            }
            .map_err(|error| error.argument(9))?,
            unsafe {
                TupleElement10::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(10, values.len()))?,
                )
            }
            .map_err(|error| error.argument(10))?,
        ))
    }
}
#[allow(unused)]
impl<
        TupleElement0: FromMetaArg,
        TupleElement1: FromMetaArg,
        TupleElement2: FromMetaArg,
        TupleElement3: FromMetaArg,
        TupleElement4: FromMetaArg,
        TupleElement5: FromMetaArg,
        TupleElement6: FromMetaArg,
        TupleElement7: FromMetaArg,
        TupleElement8: FromMetaArg,
        TupleElement9: FromMetaArg,
        TupleElement10: FromMetaArg,
        TupleElement11: FromMetaArg,
    > FromMetaList
    for (
        TupleElement0,
        TupleElement1,
        TupleElement2,
        TupleElement3,
        TupleElement4,
        TupleElement5,
        TupleElement6,
        TupleElement7,
        TupleElement8,
        TupleElement9,
        TupleElement10,
        TupleElement11,
    )
{
    unsafe fn from_meta_list(values: &[MetacallArg]) -> Result<Self> {
        let mut iter = values.iter();
        Ok((
            unsafe {
                TupleElement0::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(0, values.len()))?,
                )
            }
            .map_err(|error| error.argument(0))?,
            unsafe {
                TupleElement1::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(1, values.len()))?,
                )
            }
            .map_err(|error| error.argument(1))?,
            unsafe {
                TupleElement2::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(2, values.len()))?,
                )
            }
            .map_err(|error| error.argument(2))?,
            unsafe {
                TupleElement3::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(3, values.len()))?,
                )
            }
            .map_err(|error| error.argument(3))?,
            unsafe {
                TupleElement4::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(4, values.len()))?,
                )
            }
            .map_err(|error| error.argument(4))?,
            unsafe {
                TupleElement5::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(5, values.len()))?,
                )
            }
            .map_err(|error| error.argument(5))?,
            unsafe {
                TupleElement6::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(6, values.len()))?,
                )
            }
            .map_err(|error| error.argument(6))?,
            unsafe {
                TupleElement7::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(7, values.len()))?,
                )
            }
            .map_err(|error| error.argument(7))?,
            unsafe {
                TupleElement8::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(8, values.len()))?,
                )
            }
            .map_err(|error| error.argument(8))?,
            unsafe {
                TupleElement9::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(9, values.len()))?,
                )
            }
            .map_err(|error| error.argument(9))?,
            unsafe {
                TupleElement10::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(10, values.len()))?,
                )
            }
            .map_err(|error| error.argument(10))?,
            unsafe {
                TupleElement11::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(11, values.len()))?,
                )
            }
            .map_err(|error| error.argument(11))?,
        ))
    }
}
#[allow(unused)]
impl<
        TupleElement0: FromMetaArg,
        TupleElement1: FromMetaArg,
        TupleElement2: FromMetaArg,
        TupleElement3: FromMetaArg,
        TupleElement4: FromMetaArg,
        TupleElement5: FromMetaArg,
        TupleElement6: FromMetaArg,
        TupleElement7: FromMetaArg,
        TupleElement8: FromMetaArg,
        TupleElement9: FromMetaArg,
        TupleElement10: FromMetaArg,
        TupleElement11: FromMetaArg,
        TupleElement12: FromMetaArg,
    > FromMetaList
    for (
        TupleElement0,
        TupleElement1,
        TupleElement2,
        TupleElement3,
        TupleElement4,
        TupleElement5,
        TupleElement6,
        TupleElement7,
        TupleElement8,
        TupleElement9,
        TupleElement10,
        TupleElement11,
        TupleElement12,
    )
{
    unsafe fn from_meta_list(values: &[MetacallArg]) -> Result<Self> {
        let mut iter = values.iter();
        Ok((
            unsafe {
                TupleElement0::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(0, values.len()))?,
                )
            }
            .map_err(|error| error.argument(0))?,
            unsafe {
                TupleElement1::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(1, values.len()))?,
                )
            }
            .map_err(|error| error.argument(1))?,
            unsafe {
                TupleElement2::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(2, values.len()))?,
                )
            }
            .map_err(|error| error.argument(2))?,
            unsafe {
                TupleElement3::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(3, values.len()))?,
                )
            }
            .map_err(|error| error.argument(3))?,
            unsafe {
                TupleElement4::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(4, values.len()))?,
                )
            }
            .map_err(|error| error.argument(4))?,
            unsafe {
                TupleElement5::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(5, values.len()))?,
                )
            }
            .map_err(|error| error.argument(5))?,
            unsafe {
                TupleElement6::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(6, values.len()))?,
                )
            }
            .map_err(|error| error.argument(6))?,
            unsafe {
                TupleElement7::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(7, values.len()))?,
                )
            }
            .map_err(|error| error.argument(7))?,
            unsafe {
                TupleElement8::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(8, values.len()))?,
                )
            }
            .map_err(|error| error.argument(8))?,
            unsafe {
                TupleElement9::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(9, values.len()))?,
                )
            }
            .map_err(|error| error.argument(9))?,
            unsafe {
                TupleElement10::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(10, values.len()))?,
                )
            }
            .map_err(|error| error.argument(10))?,
            unsafe {
                TupleElement11::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(11, values.len()))?,
                )
            }
            .map_err(|error| error.argument(11))?,
            unsafe {
                TupleElement12::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(12, values.len()))?,
                )
            }
            .map_err(|error| error.argument(12))?,
        ))
    }
}
#[allow(unused)]
impl<
        TupleElement0: FromMetaArg,
        TupleElement1: FromMetaArg,
        TupleElement2: FromMetaArg,
        TupleElement3: FromMetaArg,
        TupleElement4: FromMetaArg,
        TupleElement5: FromMetaArg,
        TupleElement6: FromMetaArg,
        TupleElement7: FromMetaArg,
        TupleElement8: FromMetaArg,
        TupleElement9: FromMetaArg,
        TupleElement10: FromMetaArg,
        TupleElement11: FromMetaArg,
        TupleElement12: FromMetaArg,
        TupleElement13: FromMetaArg,
    > FromMetaList
    for (
        TupleElement0,
        TupleElement1,
        TupleElement2,
        TupleElement3,
        TupleElement4,
        TupleElement5,
        TupleElement6,
        TupleElement7,
        TupleElement8,
        TupleElement9,
        TupleElement10,
        TupleElement11,
        TupleElement12,
        TupleElement13,
    )
{
    unsafe fn from_meta_list(values: &[MetacallArg]) -> Result<Self> {
        let mut iter = values.iter();
        Ok((
            unsafe {
                TupleElement0::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(0, values.len()))?,
                )
            }
            .map_err(|error| error.argument(0))?,
            unsafe {
                TupleElement1::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(1, values.len()))?,
                )
            }
            .map_err(|error| error.argument(1))?,
            unsafe {
                TupleElement2::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(2, values.len()))?,
                )
            }
            .map_err(|error| error.argument(2))?,
            unsafe {
                TupleElement3::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(3, values.len()))?,
                )
            }
            .map_err(|error| error.argument(3))?,
            unsafe {
                TupleElement4::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(4, values.len()))?,
                )
            }
            .map_err(|error| error.argument(4))?,
            unsafe {
                TupleElement5::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(5, values.len()))?,
                )
            }
            .map_err(|error| error.argument(5))?,
            unsafe {
                TupleElement6::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(6, values.len()))?,
                )
            }
            .map_err(|error| error.argument(6))?,
            unsafe {
                TupleElement7::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(7, values.len()))?,
                )
            }
            .map_err(|error| error.argument(7))?,
            unsafe {
                TupleElement8::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(8, values.len()))?,
                )
            }
            .map_err(|error| error.argument(8))?,
            unsafe {
                TupleElement9::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(9, values.len()))?,
                )
            }
            .map_err(|error| error.argument(9))?,
            unsafe {
                TupleElement10::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(10, values.len()))?,
                )
            }
            .map_err(|error| error.argument(10))?,
            unsafe {
                TupleElement11::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(11, values.len()))?,
                )
            }
            .map_err(|error| error.argument(11))?,
            unsafe {
                TupleElement12::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(12, values.len()))?,
                )
            }
            .map_err(|error| error.argument(12))?,
            unsafe {
                TupleElement13::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(13, values.len()))?,
                )
            }
            .map_err(|error| error.argument(13))?,
        ))
    }
}
#[allow(unused)]
impl<
        TupleElement0: FromMetaArg,
        TupleElement1: FromMetaArg,
        TupleElement2: FromMetaArg,
        TupleElement3: FromMetaArg,
        TupleElement4: FromMetaArg,
        TupleElement5: FromMetaArg,
        TupleElement6: FromMetaArg,
        TupleElement7: FromMetaArg,
        TupleElement8: FromMetaArg,
        TupleElement9: FromMetaArg,
        TupleElement10: FromMetaArg,
        TupleElement11: FromMetaArg,
        TupleElement12: FromMetaArg,
        TupleElement13: FromMetaArg,
        TupleElement14: FromMetaArg,
    > FromMetaList
    for (
        TupleElement0,
        TupleElement1,
        TupleElement2,
        TupleElement3,
        TupleElement4,
        TupleElement5,
        TupleElement6,
        TupleElement7,
        TupleElement8,
        TupleElement9,
        TupleElement10,
        TupleElement11,
        TupleElement12,
        TupleElement13,
        TupleElement14,
    )
{
    unsafe fn from_meta_list(values: &[MetacallArg]) -> Result<Self> {
        let mut iter = values.iter();
        Ok((
            unsafe {
                TupleElement0::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(0, values.len()))?,
                )
            }
            .map_err(|error| error.argument(0))?,
            unsafe {
                TupleElement1::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(1, values.len()))?,
                )
            }
            .map_err(|error| error.argument(1))?,
            unsafe {
                TupleElement2::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(2, values.len()))?,
                )
            }
            .map_err(|error| error.argument(2))?,
            unsafe {
                TupleElement3::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(3, values.len()))?,
                )
            }
            .map_err(|error| error.argument(3))?,
            unsafe {
                TupleElement4::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(4, values.len()))?,
                )
            }
            .map_err(|error| error.argument(4))?,
            unsafe {
                TupleElement5::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(5, values.len()))?,
                )
            }
            .map_err(|error| error.argument(5))?,
            unsafe {
                TupleElement6::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(6, values.len()))?,
                )
            }
            .map_err(|error| error.argument(6))?,
            unsafe {
                TupleElement7::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(7, values.len()))?,
                )
            }
            .map_err(|error| error.argument(7))?,
            unsafe {
                TupleElement8::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(8, values.len()))?,
                )
            }
            .map_err(|error| error.argument(8))?,
            unsafe {
                TupleElement9::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(9, values.len()))?,
                )
            }
            .map_err(|error| error.argument(9))?,
            unsafe {
                TupleElement10::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(10, values.len()))?,
                )
            }
            .map_err(|error| error.argument(10))?,
            unsafe {
                TupleElement11::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(11, values.len()))?,
                )
            }
            .map_err(|error| error.argument(11))?,
            unsafe {
                TupleElement12::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(12, values.len()))?,
                )
            }
            .map_err(|error| error.argument(12))?,
            unsafe {
                TupleElement13::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(13, values.len()))?,
                )
            }
            .map_err(|error| error.argument(13))?,
            unsafe {
                TupleElement14::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(14, values.len()))?,
                )
            }
            .map_err(|error| error.argument(14))?,
        ))
    }
}
#[allow(unused)]
impl<
        TupleElement0: FromMetaArg,
        TupleElement1: FromMetaArg,
        TupleElement2: FromMetaArg,
        TupleElement3: FromMetaArg,
        TupleElement4: FromMetaArg,
        TupleElement5: FromMetaArg,
        TupleElement6: FromMetaArg,
        TupleElement7: FromMetaArg,
        TupleElement8: FromMetaArg,
        TupleElement9: FromMetaArg,
        TupleElement10: FromMetaArg,
        TupleElement11: FromMetaArg,
        TupleElement12: FromMetaArg,
        TupleElement13: FromMetaArg,
        TupleElement14: FromMetaArg,
        TupleElement15: FromMetaArg,
    > FromMetaList
    for (
        TupleElement0,
        TupleElement1,
        TupleElement2,
        TupleElement3,
        TupleElement4,
        TupleElement5,
        TupleElement6,
        TupleElement7,
        TupleElement8,
        TupleElement9,
        TupleElement10,
        TupleElement11,
        TupleElement12,
        TupleElement13,
        TupleElement14,
        TupleElement15,
    )
{
    unsafe fn from_meta_list(values: &[MetacallArg]) -> Result<Self> {
        let mut iter = values.iter();
        Ok((
            unsafe {
                TupleElement0::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(0, values.len()))?,
                )
            }
            .map_err(|error| error.argument(0))?,
            unsafe {
                TupleElement1::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(1, values.len()))?,
                )
            }
            .map_err(|error| error.argument(1))?,
            unsafe {
                TupleElement2::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(2, values.len()))?,
                )
            }
            .map_err(|error| error.argument(2))?,
            unsafe {
                TupleElement3::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(3, values.len()))?,
                )
            }
            .map_err(|error| error.argument(3))?,
            unsafe {
                TupleElement4::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(4, values.len()))?,
                )
            }
            .map_err(|error| error.argument(4))?,
            unsafe {
                TupleElement5::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(5, values.len()))?,
                )
            }
            .map_err(|error| error.argument(5))?,
            unsafe {
                TupleElement6::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(6, values.len()))?,
                )
            }
            .map_err(|error| error.argument(6))?,
            unsafe {
                TupleElement7::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(7, values.len()))?,
                )
            }
            .map_err(|error| error.argument(7))?,
            unsafe {
                TupleElement8::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(8, values.len()))?,
                )
            }
            .map_err(|error| error.argument(8))?,
            unsafe {
                TupleElement9::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(9, values.len()))?,
                )
            }
            .map_err(|error| error.argument(9))?,
            unsafe {
                TupleElement10::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(10, values.len()))?,
                )
            }
            .map_err(|error| error.argument(10))?,
            unsafe {
                TupleElement11::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(11, values.len()))?,
                )
            }
            .map_err(|error| error.argument(11))?,
            unsafe {
                TupleElement12::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(12, values.len()))?,
                )
            }
            .map_err(|error| error.argument(12))?,
            unsafe {
                TupleElement13::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(13, values.len()))?,
                )
            }
            .map_err(|error| error.argument(13))?,
            unsafe {
                TupleElement14::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(14, values.len()))?,
                )
            }
            .map_err(|error| error.argument(14))?,
            unsafe {
                TupleElement15::from_arg(
                    iter.next()
                        .ok_or_else(|| missing_argument(15, values.len()))?,
                )
            }
            .map_err(|error| error.argument(15))?,
        ))
    }
}

// #[impl_for_tuples(16)]
// #[tuple_types_custom_trait_bound(FromMeta)]
// impl FromMetaList for Tuple {
//     fn from_meta_list(values: &[MetacallValue]) -> Result<Self> {
//         let mut iter = values.iter();
//         let result = Ok((for_tuples!(
//             #( Tuple::from_meta(iter.next().unwrap().clone())? ),*
//         )));
//         result
//     }
// }
