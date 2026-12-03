#![allow(dead_code)] // Disable warnings for unused code

use std::any::*;
use std::cell::Ref;
use std::cell::RefCell;
use std::cell::RefMut;
use std::collections::HashMap;
use std::convert::TryInto;
use std::ffi::{CStr, CString};
use std::fmt;
use std::os::raw::{c_char, c_double, c_float, c_int, c_long, c_short, c_void};
use std::sync::Arc;

unsafe extern "C" {
    fn value_type_count(v: *mut c_void) -> c_int;
    fn value_type_id(v: *mut c_void) -> c_int;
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
    fn metacall_error_throw(
        label: *const c_char,
        code: i64,
        stacktrace: *const c_char,
        message: *const c_char,
        ...
    ) -> *mut c_void;
    fn metacall_error_from_value(v: *mut c_void, ex: *mut MetacallException) -> c_int;
}

/// The errors are throwable values, so they can be returned to the caller as the result of the call
type Result<T, E = MetacallValue> = core::result::Result<T, E>;

/// Same as metacall_exception_type (see metacall_error.h)
#[repr(C)]
struct MetacallException {
    message: *const c_char,
    label: *const c_char,
    code: i64,
    stacktrace: *const c_char,
}

const ERROR_LABEL: &CStr = c"Rust Loader Error";
const PANIC_LABEL: &CStr = c"Rust Panic";

fn throw(label: &CStr, message: String) -> MetacallValue {
    // The message cannot contain NUL bytes, there are no NUL bytes after the replace
    let message = CString::new(message.replace('\0', "\\0")).unwrap_or_default();

    unsafe {
        metacall_error_throw(
            label.as_ptr(),
            0,
            c"".as_ptr(),
            c"%s".as_ptr(),
            message.as_ptr(),
        )
    }
}

/// Creates the error returned when a call fails (i.e: the arguments cannot be converted)
pub fn error(message: String) -> MetacallValue {
    throw(ERROR_LABEL, message)
}

/// Prints the message of an error and destroys it, for the calls that cannot return the error
///
/// # Safety
/// `error` must be null or a valid MetaCall value owned by the caller, it is destroyed.
pub unsafe fn error_print(error: MetacallValue) {
    if error.is_null() {
        return;
    }

    let mut ex = MetacallException {
        message: std::ptr::null(),
        label: std::ptr::null(),
        code: 0,
        stacktrace: std::ptr::null(),
    };

    unsafe {
        if metacall_error_from_value(error, &mut ex) == 0 && !ex.message.is_null() {
            eprintln!(
                "Rust Loader: {}",
                CStr::from_ptr(ex.message).to_string_lossy()
            );
        }

        metacall_value_destroy(error);
    }
}

fn destroy_values(values: Vec<MetacallValue>) {
    for value in values {
        unsafe { metacall_value_destroy(value) };
    }
}

/// Runs a call into the script, a panic cannot unwind into the caller (C), so it is returned as an error
fn catch_panic<R>(f: impl FnOnce() -> Result<R>) -> Result<R> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|payload| {
        let message = if let Some(message) = payload.downcast_ref::<&str>() {
            message.to_string()
        } else if let Some(message) = payload.downcast_ref::<String>() {
            message.clone()
        } else {
            String::from("Unknown panic")
        };

        Err(throw(PANIC_LABEL, message))
    })
}

type Attributes = HashMap<&'static str, AttributeGetter>;
type AttributeSetters = HashMap<&'static str, AttributeSetter>;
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
    instance_methods: InstanceMethods,
    pub class_methods: ClassMethods,
}

impl Class {
    pub fn builder<T: 'static>() -> ClassBuilder<T> {
        ClassBuilder::new()
    }

    pub fn init(&self, fields: Vec<MetacallValue>) -> Result<Instance> {
        match self.constructor.as_ref() {
            Some(constructor) => constructor.invoke(fields),
            None => Err(error(format!("Class {} has no constructor", self.name))),
        }
    }

    pub fn call(&self, attr: &str, args: Vec<MetacallValue>) -> Result<MetacallValue> {
        let method = self
            .class_methods
            .get(attr)
            .ok_or_else(|| error(format!("Unable to find method {} from {}", attr, self.name)))?;

        method.clone().invoke(args)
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

    pub fn add_class_method<F, Args, R>(mut self, name: &'static str, f: F) -> Self
    where
        F: Functor<Args, Result = R>,
        Args: FromMetaList + std::fmt::Debug,
        R: ToMetaResult + std::fmt::Debug + 'static,
    {
        self.class.class_methods.insert(name, ClassMethod::new(f));
        self
    }
}

#[repr(C)]
#[derive(Clone)]
pub struct Instance {
    inner: Arc<RefCell<dyn std::any::Any + Send + Sync>>,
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
            debug_type_name: std::any::type_name::<T>(),
        }
    }

    /// Check whether this is an instance of `class`
    pub fn instance_of(&self, class: &Class) -> bool {
        self.type_id() == class.type_id
    }

    pub fn type_id(&self) -> std::any::TypeId {
        self.inner.as_ref().type_id()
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
            .ok_or_else(|| {
                error(format!(
                    "Unable to find attribute {} from {}",
                    name,
                    self.name()
                ))
            })?
            .clone();
        attr.invoke(self)
    }
    pub fn set_attr(&mut self, name: &str, value: MetacallValue, class: &Class) -> Result<()> {
        let attr = class
            .attr_setters
            .get(name)
            .ok_or_else(|| {
                error(format!(
                    "Unable to find attribute {} from {}",
                    name,
                    self.name()
                ))
            })?
            .clone();
        attr.invoke(value, self)
    }

    pub fn borrow(&self) -> Ref<'_, dyn std::any::Any + Send + Sync> {
        self.inner.as_ref().borrow()
    }

    pub fn borrow_mut(&self) -> RefMut<'_, dyn std::any::Any + Send + Sync> {
        self.inner.as_ref().borrow_mut()
    }

    pub fn call(
        &self,
        name: &str,
        args: Vec<MetacallValue>,
        class: &Class,
    ) -> Result<MetacallValue> {
        let method = class.get_method(name).ok_or_else(|| {
            error(format!(
                "Unable to find method {} from {}",
                name,
                self.name()
            ))
        })?;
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

fn downcast_error<T>() -> MetacallValue {
    error(format!(
        "Unable to downcast the instance to {}",
        std::any::type_name::<T>()
    ))
}

type TypeErasedFunction<R> = Arc<dyn Fn(Vec<MetacallValue>) -> Result<R> + Send + Sync>;
type TypeErasedMethod<R> = Arc<dyn Fn(&Instance, Vec<MetacallValue>) -> Result<R> + Send + Sync>;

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
        Constructor(Arc::new(move |args: Vec<MetacallValue>| {
            catch_panic(|| {
                let args = unsafe { Args::from_meta_list(&args) }?;
                Ok(Instance::new(f.invoke(args)))
            })
        }))
    }

    pub fn invoke(&self, args: Vec<MetacallValue>) -> Result<Instance> {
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
            catch_panic(|| {
                let borrowed_receiver = receiver.borrow();
                let receiver = borrowed_receiver
                    .downcast_ref::<T>()
                    .ok_or_else(downcast_error::<T>)?;
                f(receiver).to_meta_result()
            })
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
            catch_panic(|| {
                let value = unsafe { FromMeta::from_meta(value) }?;
                let mut borrowed_receiver = receiver.borrow_mut();
                let receiver = borrowed_receiver
                    .downcast_mut::<T>()
                    .ok_or_else(downcast_error::<T>)?;
                f(value, receiver);
                Ok(())
            })
        }))
    }

    pub fn invoke(&self, value: MetacallValue, receiver: &mut Instance) -> Result<()> {
        self.0(value, receiver)
    }
}

#[derive(Clone)]
pub struct InstanceMethod(TypeErasedMethod<MetacallValue>);

impl InstanceMethod {
    pub fn new<T, F, Args>(f: F) -> Self
    where
        Args: FromMetaList,
        F: Method<T, Args>,
        F::Result: ToMetaResult,
        T: 'static,
    {
        Self(Arc::new(
            move |receiver: &Instance, args: Vec<MetacallValue>| {
                catch_panic(|| {
                    let borrowed_receiver = receiver.borrow();
                    let receiver = borrowed_receiver
                        .downcast_ref::<T>()
                        .ok_or_else(downcast_error::<T>)?;
                    let args = unsafe { Args::from_meta_list(&args) }?;

                    f.invoke(receiver, args).to_meta_result()
                })
            },
        ))
    }

    pub fn invoke(&self, receiver: &Instance, args: Vec<MetacallValue>) -> Result<MetacallValue> {
        self.0(receiver, args)
    }
}

#[derive(Clone)]
pub struct ClassMethod(TypeErasedFunction<MetacallValue>);

impl ClassMethod {
    pub fn new<F, Args>(f: F) -> Self
    where
        Args: FromMetaList + std::fmt::Debug,
        F: Functor<Args>,
        F::Result: ToMetaResult + std::fmt::Debug,
    {
        Self(Arc::new(move |args: Vec<MetacallValue>| {
            catch_panic(|| {
                let args = unsafe { Args::from_meta_list(&args) }?;
                f.invoke(args).to_meta_result()
            })
        }))
    }

    pub fn invoke(&self, args: Vec<MetacallValue>) -> Result<MetacallValue> {
        self.0(args)
    }
}

#[repr(C)]
#[derive(Clone)]
pub struct Function(TypeErasedFunction<MetacallValue>);

impl Function {
    pub fn new<F, Args>(f: F) -> Self
    where
        Args: FromMetaList + std::fmt::Debug,
        F: Functor<Args>,
        F::Result: ToMetaResult + std::fmt::Debug,
    {
        Self(Arc::new(move |args: Vec<MetacallValue>| {
            catch_panic(|| {
                let args = unsafe { Args::from_meta_list(&args) }?;
                f.invoke(args).to_meta_result()
            })
        }))
    }

    pub fn invoke(&self, args: Vec<MetacallValue>) -> Result<MetacallValue> {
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
                    .map_err(|_| {
                        error(format!("{} {} does not fit in a long", stringify!($t), self))
                    })?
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
        // Meanwhile as a workaround, we just return an error if it does not fit.
        // Here the error is wrose than in rs_port because the bindings.rs are hardcoded,
        // and not regenerated for each target platform so they will break ABI when using this.
        #[cfg(any(target_pointer_width = "32", windows))]
        {
            let value: c_long = self
                .try_into()
                .map_err(|_| error(format!("i64 {} does not fit in a long", self)))?;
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

impl ToMetaResult for String {
    fn to_meta_result(self) -> Result<MetacallValue> {
        let length = self.len();
        let cstring = CString::new(self).map_err(|e| {
            error(format!(
                "String contains a NUL byte at {}",
                e.nul_position()
            ))
        })?;
        let ptr = cstring.as_ptr();
        Ok(unsafe { metacall_value_create_string(ptr, length) })
    }
}

impl ToMetaResult for &str {
    fn to_meta_result(self) -> Result<MetacallValue> {
        let cstring = CString::new(self).map_err(|e| {
            error(format!(
                "String contains a NUL byte at {}",
                e.nul_position()
            ))
        })?;
        let ptr = cstring.as_ptr();
        Ok(unsafe { metacall_value_create_string(ptr, self.len()) })
    }
}

impl<T> ToMetaResult for Vec<T>
where
    T: Clone + ToMetaResult,
{
    fn to_meta_result(self) -> Result<MetacallValue> {
        let mut ret_vec = Vec::with_capacity(self.len());
        for val in self {
            match val.to_meta_result() {
                Ok(val) => ret_vec.push(val),
                Err(error) => {
                    destroy_values(ret_vec);
                    return Err(error);
                }
            }
        }
        Ok(unsafe { metacall_value_create_array(ret_vec.as_ptr(), ret_vec.len()) })
    }
}

impl<K, V> ToMetaResult for HashMap<K, V>
where
    K: Clone + ToMetaResult,
    V: Clone + ToMetaResult,
{
    fn to_meta_result(self) -> Result<MetacallValue> {
        let mut ret_map = Vec::with_capacity(self.len());
        for (key, val) in self {
            let key = match key.to_meta_result() {
                Ok(key) => key,
                Err(error) => {
                    destroy_values(ret_map);
                    return Err(error);
                }
            };
            let val = match val.to_meta_result() {
                Ok(val) => val,
                Err(error) => {
                    destroy_values(ret_map);
                    destroy_values(vec![key]);
                    return Err(error);
                }
            };
            let pair = [key, val];
            ret_map.push(unsafe { metacall_value_create_array(pair.as_ptr(), pair.len()) });
        }
        Ok(unsafe { metacall_value_create_map(ret_map.as_ptr(), ret_map.len()) })
    }
}
pub trait FromMetaList {
    /// # Safety
    /// Every value must be a valid MetaCall value pointer for the conversion.
    unsafe fn from_meta_list(values: &[MetacallValue]) -> Result<Self>
    where
        Self: Sized;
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
/// Checks the type of a value before reading it, the value is read as the expected type without checks otherwise
unsafe fn check_type(val: MetacallValue, expected: c_int, name: &str) -> Result<()> {
    let id = unsafe { value_type_id(val) };

    if id != expected {
        return Err(error(format!(
            "Value with type id #{} cannot be converted to {}",
            id, name
        )));
    }

    Ok(())
}

const TYPE_ID_BOOL: c_int = 0;
const TYPE_ID_STRING: c_int = 7;
const TYPE_ID_ARRAY: c_int = 9;
const TYPE_ID_MAP: c_int = 10;

impl FromMeta for () {
    unsafe fn from_meta(_val: MetacallValue) -> Result<Self> {
        Ok(())
    }
}
impl FromMeta for bool {
    unsafe fn from_meta(val: MetacallValue) -> Result<Self> {
        unsafe { check_type(val, TYPE_ID_BOOL, "bool")? };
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
                Err(_) => Err(error(format!(
                    "Value with type id #{} cannot be converted to {}",
                    id,
                    stringify!($t)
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
                let v = convert_to!(i64, val)?;
                <$t>::try_from(v)
                    .map_err(|_| error(format!("{} does not fit in a {}", v, stringify!($t))))
            }
        }
    )*};
}

from_meta_integer!(u8, u16, u32, u64, u128, usize, i128, isize);

/// A char is a Unicode scalar value (code point), it fails if the value is not a valid one
impl FromMeta for char {
    unsafe fn from_meta(val: MetacallValue) -> Result<Self> {
        let v = convert_to!(i64, val)?;
        u32::try_from(v)
            .ok()
            .and_then(char::from_u32)
            .ok_or_else(|| error(format!("{} is not a valid char", v)))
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
        unsafe { check_type(val, TYPE_ID_STRING, "String")? };
        let s = unsafe { CStr::from_ptr(metacall_value_to_string(val)) };
        s.to_str()
            .map(str::to_owned)
            .map_err(|e| error(format!("String is not valid UTF-8: {}", e)))
    }
}

impl FromMeta for &str {
    unsafe fn from_meta(val: MetacallValue) -> Result<Self> {
        unsafe { check_type(val, TYPE_ID_STRING, "&str")? };
        let s = unsafe { CStr::from_ptr(metacall_value_to_string(val)) };
        s.to_str()
            .map_err(|e| error(format!("String is not valid UTF-8: {}", e)))
    }
}

impl<T> FromMeta for Vec<T>
where
    T: Clone + FromMeta,
{
    unsafe fn from_meta(val: MetacallValue) -> Result<Self> {
        unsafe { check_type(val, TYPE_ID_ARRAY, "Vec")? };
        let count = unsafe { value_type_count(val) } as usize;
        if count == 0 {
            return Ok(Vec::new());
        }
        let arr = unsafe { metacall_value_to_array(val) };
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
        unsafe { check_type(val, TYPE_ID_MAP, "HashMap")? };
        let count = unsafe { value_type_count(val) } as usize;
        if count == 0 {
            return Ok(HashMap::new());
        }
        let map = unsafe { std::slice::from_raw_parts(metacall_value_to_map(val), count) };
        let mut r_map: HashMap<K, V> = HashMap::new();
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

/// Checks the number of arguments of the call before converting them
fn check_arguments(values: &[MetacallValue], expected: usize) -> Result<()> {
    if values.len() != expected {
        return Err(error(format!(
            "Invalid number of arguments, expected {} but received {}",
            expected,
            values.len()
        )));
    }

    Ok(())
}

/// Converts the next argument of the call, the number of arguments is checked before
fn next_arg<T: FromMeta>(iter: &mut std::slice::Iter<'_, MetacallValue>) -> Result<T> {
    match iter.next() {
        // SAFETY: Only called from from_meta_list, which receives the argument values of the call
        Some(value) => unsafe { T::from_meta(*value) },
        None => Err(error(String::from("Invalid number of arguments"))),
    }
}

#[allow(unused)]
impl FromMetaList for () {
    unsafe fn from_meta_list(values: &[MetacallValue]) -> Result<Self> {
        check_arguments(values, 0)?;
        let mut iter = values.iter();
        Ok(())
    }
}
#[allow(unused)]
impl<TupleElement0: FromMeta> FromMetaList for (TupleElement0,) {
    unsafe fn from_meta_list(values: &[MetacallValue]) -> Result<Self> {
        check_arguments(values, 1)?;
        let mut iter = values.iter();
        Ok((next_arg::<TupleElement0>(&mut iter)?,))
    }
}
#[allow(unused)]
impl<TupleElement0: FromMeta, TupleElement1: FromMeta> FromMetaList
    for (TupleElement0, TupleElement1)
{
    unsafe fn from_meta_list(values: &[MetacallValue]) -> Result<Self> {
        check_arguments(values, 2)?;
        let mut iter = values.iter();
        Ok((
            next_arg::<TupleElement0>(&mut iter)?,
            next_arg::<TupleElement1>(&mut iter)?,
        ))
    }
}
#[allow(unused)]
impl<TupleElement0: FromMeta, TupleElement1: FromMeta, TupleElement2: FromMeta> FromMetaList
    for (TupleElement0, TupleElement1, TupleElement2)
{
    unsafe fn from_meta_list(values: &[MetacallValue]) -> Result<Self> {
        check_arguments(values, 3)?;
        let mut iter = values.iter();
        Ok((
            next_arg::<TupleElement0>(&mut iter)?,
            next_arg::<TupleElement1>(&mut iter)?,
            next_arg::<TupleElement2>(&mut iter)?,
        ))
    }
}
#[allow(unused)]
impl<
        TupleElement0: FromMeta,
        TupleElement1: FromMeta,
        TupleElement2: FromMeta,
        TupleElement3: FromMeta,
    > FromMetaList for (TupleElement0, TupleElement1, TupleElement2, TupleElement3)
{
    unsafe fn from_meta_list(values: &[MetacallValue]) -> Result<Self> {
        check_arguments(values, 4)?;
        let mut iter = values.iter();
        Ok((
            next_arg::<TupleElement0>(&mut iter)?,
            next_arg::<TupleElement1>(&mut iter)?,
            next_arg::<TupleElement2>(&mut iter)?,
            next_arg::<TupleElement3>(&mut iter)?,
        ))
    }
}
#[allow(unused)]
impl<
        TupleElement0: FromMeta,
        TupleElement1: FromMeta,
        TupleElement2: FromMeta,
        TupleElement3: FromMeta,
        TupleElement4: FromMeta,
    > FromMetaList
    for (
        TupleElement0,
        TupleElement1,
        TupleElement2,
        TupleElement3,
        TupleElement4,
    )
{
    unsafe fn from_meta_list(values: &[MetacallValue]) -> Result<Self> {
        check_arguments(values, 5)?;
        let mut iter = values.iter();
        Ok((
            next_arg::<TupleElement0>(&mut iter)?,
            next_arg::<TupleElement1>(&mut iter)?,
            next_arg::<TupleElement2>(&mut iter)?,
            next_arg::<TupleElement3>(&mut iter)?,
            next_arg::<TupleElement4>(&mut iter)?,
        ))
    }
}
#[allow(unused)]
impl<
        TupleElement0: FromMeta,
        TupleElement1: FromMeta,
        TupleElement2: FromMeta,
        TupleElement3: FromMeta,
        TupleElement4: FromMeta,
        TupleElement5: FromMeta,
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
    unsafe fn from_meta_list(values: &[MetacallValue]) -> Result<Self> {
        check_arguments(values, 6)?;
        let mut iter = values.iter();
        Ok((
            next_arg::<TupleElement0>(&mut iter)?,
            next_arg::<TupleElement1>(&mut iter)?,
            next_arg::<TupleElement2>(&mut iter)?,
            next_arg::<TupleElement3>(&mut iter)?,
            next_arg::<TupleElement4>(&mut iter)?,
            next_arg::<TupleElement5>(&mut iter)?,
        ))
    }
}
#[allow(unused)]
impl<
        TupleElement0: FromMeta,
        TupleElement1: FromMeta,
        TupleElement2: FromMeta,
        TupleElement3: FromMeta,
        TupleElement4: FromMeta,
        TupleElement5: FromMeta,
        TupleElement6: FromMeta,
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
    unsafe fn from_meta_list(values: &[MetacallValue]) -> Result<Self> {
        check_arguments(values, 7)?;
        let mut iter = values.iter();
        Ok((
            next_arg::<TupleElement0>(&mut iter)?,
            next_arg::<TupleElement1>(&mut iter)?,
            next_arg::<TupleElement2>(&mut iter)?,
            next_arg::<TupleElement3>(&mut iter)?,
            next_arg::<TupleElement4>(&mut iter)?,
            next_arg::<TupleElement5>(&mut iter)?,
            next_arg::<TupleElement6>(&mut iter)?,
        ))
    }
}
#[allow(unused)]
impl<
        TupleElement0: FromMeta,
        TupleElement1: FromMeta,
        TupleElement2: FromMeta,
        TupleElement3: FromMeta,
        TupleElement4: FromMeta,
        TupleElement5: FromMeta,
        TupleElement6: FromMeta,
        TupleElement7: FromMeta,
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
    unsafe fn from_meta_list(values: &[MetacallValue]) -> Result<Self> {
        check_arguments(values, 8)?;
        let mut iter = values.iter();
        Ok((
            next_arg::<TupleElement0>(&mut iter)?,
            next_arg::<TupleElement1>(&mut iter)?,
            next_arg::<TupleElement2>(&mut iter)?,
            next_arg::<TupleElement3>(&mut iter)?,
            next_arg::<TupleElement4>(&mut iter)?,
            next_arg::<TupleElement5>(&mut iter)?,
            next_arg::<TupleElement6>(&mut iter)?,
            next_arg::<TupleElement7>(&mut iter)?,
        ))
    }
}
#[allow(unused)]
impl<
        TupleElement0: FromMeta,
        TupleElement1: FromMeta,
        TupleElement2: FromMeta,
        TupleElement3: FromMeta,
        TupleElement4: FromMeta,
        TupleElement5: FromMeta,
        TupleElement6: FromMeta,
        TupleElement7: FromMeta,
        TupleElement8: FromMeta,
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
    unsafe fn from_meta_list(values: &[MetacallValue]) -> Result<Self> {
        check_arguments(values, 9)?;
        let mut iter = values.iter();
        Ok((
            next_arg::<TupleElement0>(&mut iter)?,
            next_arg::<TupleElement1>(&mut iter)?,
            next_arg::<TupleElement2>(&mut iter)?,
            next_arg::<TupleElement3>(&mut iter)?,
            next_arg::<TupleElement4>(&mut iter)?,
            next_arg::<TupleElement5>(&mut iter)?,
            next_arg::<TupleElement6>(&mut iter)?,
            next_arg::<TupleElement7>(&mut iter)?,
            next_arg::<TupleElement8>(&mut iter)?,
        ))
    }
}
#[allow(unused)]
impl<
        TupleElement0: FromMeta,
        TupleElement1: FromMeta,
        TupleElement2: FromMeta,
        TupleElement3: FromMeta,
        TupleElement4: FromMeta,
        TupleElement5: FromMeta,
        TupleElement6: FromMeta,
        TupleElement7: FromMeta,
        TupleElement8: FromMeta,
        TupleElement9: FromMeta,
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
    unsafe fn from_meta_list(values: &[MetacallValue]) -> Result<Self> {
        check_arguments(values, 10)?;
        let mut iter = values.iter();
        Ok((
            next_arg::<TupleElement0>(&mut iter)?,
            next_arg::<TupleElement1>(&mut iter)?,
            next_arg::<TupleElement2>(&mut iter)?,
            next_arg::<TupleElement3>(&mut iter)?,
            next_arg::<TupleElement4>(&mut iter)?,
            next_arg::<TupleElement5>(&mut iter)?,
            next_arg::<TupleElement6>(&mut iter)?,
            next_arg::<TupleElement7>(&mut iter)?,
            next_arg::<TupleElement8>(&mut iter)?,
            next_arg::<TupleElement9>(&mut iter)?,
        ))
    }
}
#[allow(unused)]
impl<
        TupleElement0: FromMeta,
        TupleElement1: FromMeta,
        TupleElement2: FromMeta,
        TupleElement3: FromMeta,
        TupleElement4: FromMeta,
        TupleElement5: FromMeta,
        TupleElement6: FromMeta,
        TupleElement7: FromMeta,
        TupleElement8: FromMeta,
        TupleElement9: FromMeta,
        TupleElement10: FromMeta,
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
    unsafe fn from_meta_list(values: &[MetacallValue]) -> Result<Self> {
        check_arguments(values, 11)?;
        let mut iter = values.iter();
        Ok((
            next_arg::<TupleElement0>(&mut iter)?,
            next_arg::<TupleElement1>(&mut iter)?,
            next_arg::<TupleElement2>(&mut iter)?,
            next_arg::<TupleElement3>(&mut iter)?,
            next_arg::<TupleElement4>(&mut iter)?,
            next_arg::<TupleElement5>(&mut iter)?,
            next_arg::<TupleElement6>(&mut iter)?,
            next_arg::<TupleElement7>(&mut iter)?,
            next_arg::<TupleElement8>(&mut iter)?,
            next_arg::<TupleElement9>(&mut iter)?,
            next_arg::<TupleElement10>(&mut iter)?,
        ))
    }
}
#[allow(unused)]
impl<
        TupleElement0: FromMeta,
        TupleElement1: FromMeta,
        TupleElement2: FromMeta,
        TupleElement3: FromMeta,
        TupleElement4: FromMeta,
        TupleElement5: FromMeta,
        TupleElement6: FromMeta,
        TupleElement7: FromMeta,
        TupleElement8: FromMeta,
        TupleElement9: FromMeta,
        TupleElement10: FromMeta,
        TupleElement11: FromMeta,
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
    unsafe fn from_meta_list(values: &[MetacallValue]) -> Result<Self> {
        check_arguments(values, 12)?;
        let mut iter = values.iter();
        Ok((
            next_arg::<TupleElement0>(&mut iter)?,
            next_arg::<TupleElement1>(&mut iter)?,
            next_arg::<TupleElement2>(&mut iter)?,
            next_arg::<TupleElement3>(&mut iter)?,
            next_arg::<TupleElement4>(&mut iter)?,
            next_arg::<TupleElement5>(&mut iter)?,
            next_arg::<TupleElement6>(&mut iter)?,
            next_arg::<TupleElement7>(&mut iter)?,
            next_arg::<TupleElement8>(&mut iter)?,
            next_arg::<TupleElement9>(&mut iter)?,
            next_arg::<TupleElement10>(&mut iter)?,
            next_arg::<TupleElement11>(&mut iter)?,
        ))
    }
}
#[allow(unused)]
impl<
        TupleElement0: FromMeta,
        TupleElement1: FromMeta,
        TupleElement2: FromMeta,
        TupleElement3: FromMeta,
        TupleElement4: FromMeta,
        TupleElement5: FromMeta,
        TupleElement6: FromMeta,
        TupleElement7: FromMeta,
        TupleElement8: FromMeta,
        TupleElement9: FromMeta,
        TupleElement10: FromMeta,
        TupleElement11: FromMeta,
        TupleElement12: FromMeta,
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
    unsafe fn from_meta_list(values: &[MetacallValue]) -> Result<Self> {
        check_arguments(values, 13)?;
        let mut iter = values.iter();
        Ok((
            next_arg::<TupleElement0>(&mut iter)?,
            next_arg::<TupleElement1>(&mut iter)?,
            next_arg::<TupleElement2>(&mut iter)?,
            next_arg::<TupleElement3>(&mut iter)?,
            next_arg::<TupleElement4>(&mut iter)?,
            next_arg::<TupleElement5>(&mut iter)?,
            next_arg::<TupleElement6>(&mut iter)?,
            next_arg::<TupleElement7>(&mut iter)?,
            next_arg::<TupleElement8>(&mut iter)?,
            next_arg::<TupleElement9>(&mut iter)?,
            next_arg::<TupleElement10>(&mut iter)?,
            next_arg::<TupleElement11>(&mut iter)?,
            next_arg::<TupleElement12>(&mut iter)?,
        ))
    }
}
#[allow(unused)]
impl<
        TupleElement0: FromMeta,
        TupleElement1: FromMeta,
        TupleElement2: FromMeta,
        TupleElement3: FromMeta,
        TupleElement4: FromMeta,
        TupleElement5: FromMeta,
        TupleElement6: FromMeta,
        TupleElement7: FromMeta,
        TupleElement8: FromMeta,
        TupleElement9: FromMeta,
        TupleElement10: FromMeta,
        TupleElement11: FromMeta,
        TupleElement12: FromMeta,
        TupleElement13: FromMeta,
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
    unsafe fn from_meta_list(values: &[MetacallValue]) -> Result<Self> {
        check_arguments(values, 14)?;
        let mut iter = values.iter();
        Ok((
            next_arg::<TupleElement0>(&mut iter)?,
            next_arg::<TupleElement1>(&mut iter)?,
            next_arg::<TupleElement2>(&mut iter)?,
            next_arg::<TupleElement3>(&mut iter)?,
            next_arg::<TupleElement4>(&mut iter)?,
            next_arg::<TupleElement5>(&mut iter)?,
            next_arg::<TupleElement6>(&mut iter)?,
            next_arg::<TupleElement7>(&mut iter)?,
            next_arg::<TupleElement8>(&mut iter)?,
            next_arg::<TupleElement9>(&mut iter)?,
            next_arg::<TupleElement10>(&mut iter)?,
            next_arg::<TupleElement11>(&mut iter)?,
            next_arg::<TupleElement12>(&mut iter)?,
            next_arg::<TupleElement13>(&mut iter)?,
        ))
    }
}
#[allow(unused)]
impl<
        TupleElement0: FromMeta,
        TupleElement1: FromMeta,
        TupleElement2: FromMeta,
        TupleElement3: FromMeta,
        TupleElement4: FromMeta,
        TupleElement5: FromMeta,
        TupleElement6: FromMeta,
        TupleElement7: FromMeta,
        TupleElement8: FromMeta,
        TupleElement9: FromMeta,
        TupleElement10: FromMeta,
        TupleElement11: FromMeta,
        TupleElement12: FromMeta,
        TupleElement13: FromMeta,
        TupleElement14: FromMeta,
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
    unsafe fn from_meta_list(values: &[MetacallValue]) -> Result<Self> {
        check_arguments(values, 15)?;
        let mut iter = values.iter();
        Ok((
            next_arg::<TupleElement0>(&mut iter)?,
            next_arg::<TupleElement1>(&mut iter)?,
            next_arg::<TupleElement2>(&mut iter)?,
            next_arg::<TupleElement3>(&mut iter)?,
            next_arg::<TupleElement4>(&mut iter)?,
            next_arg::<TupleElement5>(&mut iter)?,
            next_arg::<TupleElement6>(&mut iter)?,
            next_arg::<TupleElement7>(&mut iter)?,
            next_arg::<TupleElement8>(&mut iter)?,
            next_arg::<TupleElement9>(&mut iter)?,
            next_arg::<TupleElement10>(&mut iter)?,
            next_arg::<TupleElement11>(&mut iter)?,
            next_arg::<TupleElement12>(&mut iter)?,
            next_arg::<TupleElement13>(&mut iter)?,
            next_arg::<TupleElement14>(&mut iter)?,
        ))
    }
}
#[allow(unused)]
impl<
        TupleElement0: FromMeta,
        TupleElement1: FromMeta,
        TupleElement2: FromMeta,
        TupleElement3: FromMeta,
        TupleElement4: FromMeta,
        TupleElement5: FromMeta,
        TupleElement6: FromMeta,
        TupleElement7: FromMeta,
        TupleElement8: FromMeta,
        TupleElement9: FromMeta,
        TupleElement10: FromMeta,
        TupleElement11: FromMeta,
        TupleElement12: FromMeta,
        TupleElement13: FromMeta,
        TupleElement14: FromMeta,
        TupleElement15: FromMeta,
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
    unsafe fn from_meta_list(values: &[MetacallValue]) -> Result<Self> {
        check_arguments(values, 16)?;
        let mut iter = values.iter();
        Ok((
            next_arg::<TupleElement0>(&mut iter)?,
            next_arg::<TupleElement1>(&mut iter)?,
            next_arg::<TupleElement2>(&mut iter)?,
            next_arg::<TupleElement3>(&mut iter)?,
            next_arg::<TupleElement4>(&mut iter)?,
            next_arg::<TupleElement5>(&mut iter)?,
            next_arg::<TupleElement6>(&mut iter)?,
            next_arg::<TupleElement7>(&mut iter)?,
            next_arg::<TupleElement8>(&mut iter)?,
            next_arg::<TupleElement9>(&mut iter)?,
            next_arg::<TupleElement10>(&mut iter)?,
            next_arg::<TupleElement11>(&mut iter)?,
            next_arg::<TupleElement12>(&mut iter)?,
            next_arg::<TupleElement13>(&mut iter)?,
            next_arg::<TupleElement14>(&mut iter)?,
            next_arg::<TupleElement15>(&mut iter)?,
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
