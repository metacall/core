//! portable C99 FFI declarations matching `<metacall/*.h>`.
//! keep in sync with the C headers; enable the `bindgen` feature to regenerate directly.

use core::ffi::{c_char, c_double, c_float, c_int, c_long, c_short, c_uchar, c_uint, c_void};

pub const METACALL_FLAGS_FORK_SAFE: c_int = 0x01;

// opaque C handle structs (zero-sized extern proxies)
macro_rules! opaque_type {
    ($($c_name:ident => $alias:ident),* $(,)?) => {
        $(
            #[repr(C)]
            #[derive(Debug, Copy, Clone)]
            pub struct $c_name {
                _unused: [u8; 0],
            }
            pub type $alias = $c_name;
        )*
    };
}

opaque_type!(
    value_type => metacall_value_t,
    type_type => metacall_type_t,
    function_type => metacall_function_t,
    class_type => metacall_class_t,
    object_type => metacall_object_t,
    future_type => metacall_future_t,
    exception_type => metacall_exception_t,
    throwable_type => metacall_throwable_t,
    template_type => metacall_template_t,
    loader_impl_type => metacall_loader_t,
    loader_handle_impl_type => metacall_handle_t,
);

#[repr(C)]
#[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
pub enum metacall_allocator_id {
    METACALL_ALLOCATOR_STD = 0,
    METACALL_ALLOCATOR_NGINX = 1,
}

#[repr(C)]
#[derive(Debug, Copy, Clone)]
pub struct metacall_allocator_std_type {
    pub malloc: Option<unsafe extern "C" fn(size: usize) -> *mut c_void>,
    pub realloc: Option<unsafe extern "C" fn(ptr: *mut c_void, size: usize) -> *mut c_void>,
    pub free: Option<unsafe extern "C" fn(ptr: *mut c_void)>,
}

#[repr(C)]
#[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
pub enum metacall_log_id {
    METACALL_LOG_STDIO = 0,
    METACALL_LOG_FILE = 1,
    METACALL_LOG_SOCKET = 2,
    METACALL_LOG_SYSLOG = 3,
    METACALL_LOG_NGINX = 4,
    METACALL_LOG_CUSTOM = 5,
}

#[repr(C)]
#[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
pub enum metacall_value_id {
    METACALL_BOOL = 0,
    METACALL_CHAR = 1,
    METACALL_SHORT = 2,
    METACALL_INT = 3,
    METACALL_LONG = 4,
    METACALL_FLOAT = 5,
    METACALL_DOUBLE = 6,
    METACALL_STRING = 7,
    METACALL_BUFFER = 8,
    METACALL_ARRAY = 9,
    METACALL_MAP = 10,
    METACALL_PTR = 11,
    METACALL_FUTURE = 12,
    METACALL_FUNCTION = 13,
    METACALL_NULL = 14,
    METACALL_CLASS = 15,
    METACALL_OBJECT = 16,
    METACALL_EXCEPTION = 17,
    METACALL_THROWABLE = 18,
    METACALL_TYPE = 19,
    METACALL_TEMPLATE = 20,
    METACALL_SIZE = 21,
    METACALL_INVALID = 22,
}

#[repr(C)]
#[derive(Debug, Copy, Clone)]
pub struct metacall_exception_type {
    pub message: *const c_char,
    pub label: *const c_char,
    pub code: i64,
    pub stacktrace: *const c_char,
}

pub type metacall_error_t = metacall_exception_type;

#[repr(C)]
#[derive(Debug, Copy, Clone)]
pub struct metacall_initialize_configuration_type {
    pub tag: *const c_char,
    pub options: *mut metacall_value_t,
}

pub type metacall_await_callback = Option<
    unsafe extern "C" fn(v: *mut metacall_value_t, data: *mut c_void) -> *mut metacall_value_t,
>;

#[repr(C)]
#[derive(Debug, Copy, Clone)]
pub struct metacall_await_callbacks_type {
    pub resolve: metacall_await_callback,
    pub reject: metacall_await_callback,
}

pub type metacall_await_callbacks_t = metacall_await_callbacks_type;

#[repr(C)]
#[derive(Debug, Copy, Clone)]
pub struct metacall_version_type {
    pub major: c_uint,
    pub minor: c_uint,
    pub patch: c_uint,
    pub revision: *const c_char,
    pub str_: *const c_char,
    pub name: *const c_char,
}

#[repr(C)]
#[derive(Debug, Copy, Clone)]
pub struct metacall_loader_type {
    pub name: *const c_char,
    pub id: metacall_value_id,
    pub t: *mut metacall_type_t,
}

// matches `int` on Windows and 32-bit `pid_t` on Linux, macOS, BSD, and Haiku
pub type metacall_pid = c_int;
pub type metacall_pre_fork_callback_ptr = Option<unsafe extern "C" fn(ctx: *mut c_void) -> c_int>;
pub type metacall_post_fork_callback_ptr =
    Option<unsafe extern "C" fn(pid: metacall_pid, ctx: *mut c_void) -> c_int>;

extern "C" {
    pub static mut metacall_null_args: [*mut metacall_value_t; 1];

    // allocator
    pub fn metacall_allocator_create(
        allocator_id: metacall_allocator_id,
        ctx: *mut c_void,
    ) -> *mut c_void;
    pub fn metacall_allocator_alloc(allocator: *mut c_void, size: usize) -> *mut c_void;
    pub fn metacall_allocator_realloc(
        allocator: *mut c_void,
        data: *mut c_void,
        size: usize,
        new_size: usize,
    ) -> *mut c_void;
    pub fn metacall_allocator_free(allocator: *mut c_void, data: *mut c_void);
    pub fn metacall_allocator_destroy(allocator: *mut c_void);

    // error
    pub fn metacall_error_exception(
        message: *const c_char,
        label: *const c_char,
        code: i64,
        stacktrace: *const c_char,
    ) -> *mut metacall_value_t;
    pub fn metacall_error_throw(
        label: *const c_char,
        code: i64,
        stacktrace: *const c_char,
        message: *const c_char,
        ...
    ) -> *mut metacall_value_t;
    pub fn metacall_error_from_value(v: *mut metacall_value_t, ex: *mut metacall_error_t) -> c_int;
    pub fn metacall_error_last(ex: *mut metacall_error_t) -> c_int;
    pub fn metacall_error_clear();

    // link
    pub fn metacall_link_initialize() -> c_int;
    pub fn metacall_link_register(
        tag: *const c_char,
        library: *const c_char,
        symbol: *const c_char,
        fn_: Option<unsafe extern "C" fn()>,
    ) -> c_int;
    pub fn metacall_link_register_loader(
        loader: *mut metacall_loader_t,
        library: *const c_char,
        symbol: *const c_char,
        fn_: Option<unsafe extern "C" fn()>,
    ) -> c_int;
    pub fn metacall_link_unregister(
        tag: *const c_char,
        library: *const c_char,
        symbol: *const c_char,
    ) -> c_int;
    pub fn metacall_link_destroy();

    // log
    pub fn metacall_log(log_id: metacall_log_id, ctx: *mut c_void) -> c_int;

    // fork
    pub fn metacall_fork_initialize() -> c_int;
    pub fn metacall_fork(
        pre_callback: metacall_pre_fork_callback_ptr,
        post_callback: metacall_post_fork_callback_ptr,
    );
    pub fn metacall_fork_destroy();

    // value create
    pub fn metacall_value_create(id: metacall_value_id) -> *mut metacall_value_t;
    pub fn metacall_value_create_bool(b: c_uchar) -> *mut metacall_value_t;
    pub fn metacall_value_create_char(c: c_char) -> *mut metacall_value_t;
    pub fn metacall_value_create_short(s: c_short) -> *mut metacall_value_t;
    pub fn metacall_value_create_int(i: c_int) -> *mut metacall_value_t;
    pub fn metacall_value_create_long(l: c_long) -> *mut metacall_value_t;
    pub fn metacall_value_create_float(f: c_float) -> *mut metacall_value_t;
    pub fn metacall_value_create_double(d: c_double) -> *mut metacall_value_t;
    pub fn metacall_value_create_string(
        str_: *const c_char,
        length: usize,
    ) -> *mut metacall_value_t;
    pub fn metacall_value_create_buffer(
        buffer: *const c_void,
        size: usize,
    ) -> *mut metacall_value_t;
    pub fn metacall_value_create_array(
        values: *const *mut metacall_value_t,
        size: usize,
    ) -> *mut metacall_value_t;
    pub fn metacall_value_create_map(
        tuples: *const *mut metacall_value_t,
        size: usize,
    ) -> *mut metacall_value_t;
    pub fn metacall_value_create_ptr(ptr: *const c_void) -> *mut metacall_value_t;
    pub fn metacall_value_create_future(f: *mut metacall_future_t) -> *mut metacall_value_t;
    pub fn metacall_value_create_function(f: *mut metacall_function_t) -> *mut metacall_value_t;
    pub fn metacall_value_create_function_closure(
        f: *mut metacall_function_t,
        c: *mut c_void,
    ) -> *mut metacall_value_t;
    pub fn metacall_value_create_null() -> *mut metacall_value_t;
    pub fn metacall_value_create_class(c: *mut metacall_class_t) -> *mut metacall_value_t;
    pub fn metacall_value_create_object(o: *mut metacall_object_t) -> *mut metacall_value_t;
    pub fn metacall_value_create_exception(ex: *mut metacall_exception_t) -> *mut metacall_value_t;
    pub fn metacall_value_create_throwable(th: *mut metacall_throwable_t) -> *mut metacall_value_t;
    pub fn metacall_value_create_type(t: *mut metacall_type_t) -> *mut metacall_value_t;
    pub fn metacall_value_create_template(tpl: *mut metacall_template_t) -> *mut metacall_value_t;

    // value metadata and ownership
    pub fn metacall_value_size(v: *mut metacall_value_t) -> usize;
    pub fn metacall_value_count(v: *mut metacall_value_t) -> usize;
    pub fn metacall_value_id(v: *mut metacall_value_t) -> metacall_value_id;
    pub fn metacall_value_id_name(id: metacall_value_id) -> *const c_char;
    pub fn metacall_value_type_name(v: *mut metacall_value_t) -> *const c_char;
    pub fn metacall_value_copy(v: *mut metacall_value_t) -> *mut metacall_value_t;
    pub fn metacall_value_reference(v: *mut metacall_value_t) -> *mut metacall_value_t;
    pub fn metacall_value_dereference(v: *mut metacall_value_t) -> *mut metacall_value_t;
    pub fn metacall_value_move(src: *mut metacall_value_t, dest: *mut metacall_value_t);
    pub fn metacall_value_destroy(v: *mut metacall_value_t);

    // value read
    pub fn metacall_value_to_bool(v: *mut metacall_value_t) -> c_uchar;
    pub fn metacall_value_to_char(v: *mut metacall_value_t) -> c_char;
    pub fn metacall_value_to_short(v: *mut metacall_value_t) -> c_short;
    pub fn metacall_value_to_int(v: *mut metacall_value_t) -> c_int;
    pub fn metacall_value_to_long(v: *mut metacall_value_t) -> c_long;
    pub fn metacall_value_to_float(v: *mut metacall_value_t) -> c_float;
    pub fn metacall_value_to_double(v: *mut metacall_value_t) -> c_double;
    pub fn metacall_value_to_string(v: *mut metacall_value_t) -> *mut c_char;
    pub fn metacall_value_to_buffer(v: *mut metacall_value_t) -> *mut c_void;
    pub fn metacall_value_to_array(v: *mut metacall_value_t) -> *mut *mut metacall_value_t;
    pub fn metacall_value_to_map(v: *mut metacall_value_t) -> *mut *mut metacall_value_t;
    pub fn metacall_value_to_ptr(v: *mut metacall_value_t) -> *mut c_void;
    pub fn metacall_value_to_future(v: *mut metacall_value_t) -> *mut metacall_future_t;
    pub fn metacall_value_to_function(v: *mut metacall_value_t) -> *mut metacall_function_t;
    pub fn metacall_value_to_null(v: *mut metacall_value_t) -> *mut c_void;
    pub fn metacall_value_to_class(v: *mut metacall_value_t) -> *mut metacall_class_t;
    pub fn metacall_value_to_object(v: *mut metacall_value_t) -> *mut metacall_object_t;
    pub fn metacall_value_to_exception(v: *mut metacall_value_t) -> *mut metacall_exception_t;
    pub fn metacall_value_to_throwable(v: *mut metacall_value_t) -> *mut metacall_throwable_t;
    pub fn metacall_value_to_type(v: *mut metacall_value_t) -> *mut metacall_type_t;
    pub fn metacall_value_to_template(v: *mut metacall_value_t) -> *mut metacall_template_t;

    // value assign
    pub fn metacall_value_from_bool(v: *mut metacall_value_t, b: c_uchar) -> *mut metacall_value_t;
    pub fn metacall_value_from_char(v: *mut metacall_value_t, c: c_char) -> *mut metacall_value_t;
    pub fn metacall_value_from_short(v: *mut metacall_value_t, s: c_short)
        -> *mut metacall_value_t;
    pub fn metacall_value_from_int(v: *mut metacall_value_t, i: c_int) -> *mut metacall_value_t;
    pub fn metacall_value_from_long(v: *mut metacall_value_t, l: c_long) -> *mut metacall_value_t;
    pub fn metacall_value_from_float(v: *mut metacall_value_t, f: c_float)
        -> *mut metacall_value_t;
    pub fn metacall_value_from_double(
        v: *mut metacall_value_t,
        d: c_double,
    ) -> *mut metacall_value_t;
    pub fn metacall_value_from_string(
        v: *mut metacall_value_t,
        str_: *const c_char,
        length: usize,
    ) -> *mut metacall_value_t;
    pub fn metacall_value_from_buffer(
        v: *mut metacall_value_t,
        buffer: *const c_void,
        size: usize,
    ) -> *mut metacall_value_t;
    pub fn metacall_value_from_array(
        v: *mut metacall_value_t,
        values: *const *mut metacall_value_t,
        size: usize,
    ) -> *mut metacall_value_t;
    pub fn metacall_value_from_map(
        v: *mut metacall_value_t,
        tuples: *const *mut metacall_value_t,
        size: usize,
    ) -> *mut metacall_value_t;
    pub fn metacall_value_from_ptr(
        v: *mut metacall_value_t,
        ptr: *const c_void,
    ) -> *mut metacall_value_t;
    pub fn metacall_value_from_future(
        v: *mut metacall_value_t,
        f: *mut metacall_future_t,
    ) -> *mut metacall_value_t;
    pub fn metacall_value_from_function(
        v: *mut metacall_value_t,
        f: *mut metacall_function_t,
    ) -> *mut metacall_value_t;
    pub fn metacall_value_from_null(v: *mut metacall_value_t) -> *mut metacall_value_t;
    pub fn metacall_value_from_class(
        v: *mut metacall_value_t,
        c: *mut metacall_class_t,
    ) -> *mut metacall_value_t;
    pub fn metacall_value_from_object(
        v: *mut metacall_value_t,
        o: *mut metacall_object_t,
    ) -> *mut metacall_value_t;
    pub fn metacall_value_from_exception(
        v: *mut metacall_value_t,
        ex: *mut metacall_exception_t,
    ) -> *mut metacall_value_t;
    pub fn metacall_value_from_throwable(
        v: *mut metacall_value_t,
        th: *mut metacall_throwable_t,
    ) -> *mut metacall_value_t;
    pub fn metacall_value_from_type(
        v: *mut metacall_value_t,
        t: *mut metacall_type_t,
    ) -> *mut metacall_value_t;
    pub fn metacall_value_from_template(
        v: *mut metacall_value_t,
        tpl: *mut metacall_template_t,
    ) -> *mut metacall_value_t;

    // value cast
    pub fn metacall_value_cast(
        v: *mut metacall_value_t,
        id: metacall_value_id,
    ) -> *mut metacall_value_t;
    pub fn metacall_value_cast_bool(v: *mut *mut metacall_value_t) -> c_uchar;
    pub fn metacall_value_cast_char(v: *mut *mut metacall_value_t) -> c_char;
    pub fn metacall_value_cast_short(v: *mut *mut metacall_value_t) -> c_short;
    pub fn metacall_value_cast_int(v: *mut *mut metacall_value_t) -> c_int;
    pub fn metacall_value_cast_long(v: *mut *mut metacall_value_t) -> c_long;
    pub fn metacall_value_cast_float(v: *mut *mut metacall_value_t) -> c_float;
    pub fn metacall_value_cast_double(v: *mut *mut metacall_value_t) -> c_double;
    pub fn metacall_value_cast_string(v: *mut *mut metacall_value_t) -> *mut c_char;
    pub fn metacall_value_cast_buffer(v: *mut *mut metacall_value_t) -> *mut c_void;
    pub fn metacall_value_cast_array(v: *mut *mut metacall_value_t) -> *mut *mut metacall_value_t;
    pub fn metacall_value_cast_map(v: *mut *mut metacall_value_t) -> *mut *mut metacall_value_t;
    pub fn metacall_value_cast_ptr(v: *mut *mut metacall_value_t) -> *mut c_void;
    pub fn metacall_value_cast_future(v: *mut *mut metacall_value_t) -> *mut metacall_future_t;
    pub fn metacall_value_cast_function(v: *mut *mut metacall_value_t) -> *mut metacall_function_t;
    pub fn metacall_value_cast_null(v: *mut *mut metacall_value_t) -> *mut c_void;
    pub fn metacall_value_cast_class(v: *mut *mut metacall_value_t) -> *mut metacall_class_t;
    pub fn metacall_value_cast_object(v: *mut *mut metacall_value_t) -> *mut metacall_object_t;
    pub fn metacall_value_cast_exception(
        v: *mut *mut metacall_value_t,
    ) -> *mut metacall_exception_t;
    pub fn metacall_value_cast_throwable(
        v: *mut *mut metacall_value_t,
    ) -> *mut metacall_throwable_t;
    pub fn metacall_value_cast_type(v: *mut *mut metacall_value_t) -> *mut metacall_type_t;
    pub fn metacall_value_cast_template(v: *mut *mut metacall_value_t) -> *mut metacall_template_t;

    // lifecycle and configuration
    pub fn metacall_serial() -> *const c_char;
    pub fn metacall_detour() -> *const c_char;
    pub fn metacall_log_null();
    pub fn metacall_flags(flags: c_int);
    pub fn metacall_initialize() -> c_int;
    pub fn metacall_initialize_ex(
        initialize_config: *mut metacall_initialize_configuration_type,
    ) -> c_int;
    pub fn metacall_initialize_args(argc: c_int, argv: *mut *mut c_char);
    pub fn metacall_argc() -> c_int;
    pub fn metacall_argv() -> *mut *mut c_char;
    pub fn metacall_is_initialized(tag: *const c_char) -> c_int;
    pub fn metacall_args_size() -> usize;
    pub fn metacall_destroy();

    // loader types
    pub fn metacall_loader(tag: *const c_char) -> *mut metacall_loader_t;
    pub fn metacall_loader_types(
        tag: *const c_char,
        out_array: *mut *mut metacall_loader_type,
        size: *mut usize,
    ) -> c_int;
    pub fn metacall_loader_type(
        tag: *const c_char,
        name: *const c_char,
        out: *mut metacall_loader_type,
    ) -> c_int;

    // loading
    pub fn metacall_execution_path(tag: *const c_char, path: *const c_char) -> c_int;
    pub fn metacall_execution_path_s(
        tag: *const c_char,
        tag_length: usize,
        path: *const c_char,
        path_length: usize,
    ) -> c_int;
    pub fn metacall_load_from_file(
        tag: *const c_char,
        paths: *mut *const c_char,
        size: usize,
        handle: *mut *mut metacall_handle_t,
    ) -> c_int;
    pub fn metacall_load_from_file_ex(
        tag: *const c_char,
        paths: *mut *const c_char,
        size: usize,
        handle: *mut *mut metacall_handle_t,
        data: *mut metacall_value_t,
    ) -> c_int;
    pub fn metacall_load_from_memory(
        tag: *const c_char,
        buffer: *const c_char,
        size: usize,
        handle: *mut *mut metacall_handle_t,
    ) -> c_int;
    pub fn metacall_load_from_memory_ex(
        tag: *const c_char,
        buffer: *const c_char,
        size: usize,
        handle: *mut *mut metacall_handle_t,
        data: *mut metacall_value_t,
    ) -> c_int;
    pub fn metacall_load_from_package(
        tag: *const c_char,
        path: *const c_char,
        handle: *mut *mut metacall_handle_t,
    ) -> c_int;
    pub fn metacall_load_from_package_ex(
        tag: *const c_char,
        path: *const c_char,
        handle: *mut *mut metacall_handle_t,
        data: *mut metacall_value_t,
    ) -> c_int;
    pub fn metacall_load_from_configuration(
        path: *const c_char,
        handle: *mut *mut metacall_handle_t,
        allocator: *mut c_void,
    ) -> c_int;

    // handles
    pub fn metacall_handle(tag: *const c_char, name: *const c_char) -> *mut metacall_handle_t;
    pub fn metacall_handle_id(handle: *mut metacall_handle_t) -> *const c_char;
    pub fn metacall_handle_export(handle: *mut metacall_handle_t) -> *mut metacall_value_t;
    pub fn metacall_handle_initialize(
        loader: *mut metacall_loader_t,
        name: *const c_char,
        handle_ptr: *mut *mut metacall_handle_t,
    ) -> c_int;
    pub fn metacall_handle_populate(
        handle_dest: *mut metacall_handle_t,
        handle_src: *mut metacall_handle_t,
    ) -> c_int;
    pub fn metacall_clear(handle: *mut metacall_handle_t) -> c_int;

    // calls
    pub fn metacallv(
        name: *const c_char,
        args: *mut *mut metacall_value_t,
    ) -> *mut metacall_value_t;
    pub fn metacallv_s(
        name: *const c_char,
        args: *mut *mut metacall_value_t,
        size: usize,
    ) -> *mut metacall_value_t;
    pub fn metacallhv(
        handle: *mut metacall_handle_t,
        name: *const c_char,
        args: *mut *mut metacall_value_t,
    ) -> *mut metacall_value_t;
    pub fn metacallhv_s(
        handle: *mut metacall_handle_t,
        name: *const c_char,
        args: *mut *mut metacall_value_t,
        size: usize,
    ) -> *mut metacall_value_t;
    pub fn metacall(name: *const c_char, ...) -> *mut metacall_value_t;
    pub fn metacallt(
        name: *const c_char,
        ids: *const metacall_value_id,
        ...
    ) -> *mut metacall_value_t;
    pub fn metacallt_s(
        name: *const c_char,
        ids: *const metacall_value_id,
        size: usize,
        ...
    ) -> *mut metacall_value_t;
    pub fn metacallht_s(
        handle: *mut metacall_handle_t,
        name: *const c_char,
        ids: *const metacall_value_id,
        size: usize,
        ...
    ) -> *mut metacall_value_t;

    // functions
    pub fn metacall_function(name: *const c_char) -> *mut metacall_function_t;
    pub fn metacall_handle_function(
        handle: *mut metacall_handle_t,
        name: *const c_char,
    ) -> *mut metacall_function_t;
    pub fn metacall_function_parameter_type(
        func: *mut metacall_function_t,
        parameter: usize,
        id: *mut metacall_value_id,
    ) -> c_int;
    pub fn metacall_function_return_type(
        func: *mut metacall_function_t,
        id: *mut metacall_value_id,
    ) -> c_int;
    pub fn metacall_function_size(func: *mut metacall_function_t) -> usize;
    pub fn metacall_function_async(func: *mut metacall_function_t) -> c_int;
    pub fn metacallfv(
        func: *mut metacall_function_t,
        args: *mut *mut metacall_value_t,
    ) -> *mut metacall_value_t;
    pub fn metacallfv_s(
        func: *mut metacall_function_t,
        args: *mut *mut metacall_value_t,
        size: usize,
    ) -> *mut metacall_value_t;
    pub fn metacallf(func: *mut metacall_function_t, ...) -> *mut metacall_value_t;
    pub fn metacallfs(
        func: *mut metacall_function_t,
        buffer: *const c_char,
        size: usize,
        allocator: *mut c_void,
    ) -> *mut metacall_value_t;
    pub fn metacallfmv(
        func: *mut metacall_function_t,
        keys: *mut *mut metacall_value_t,
        values: *mut *mut metacall_value_t,
    ) -> *mut metacall_value_t;
    pub fn metacallfms(
        func: *mut metacall_function_t,
        buffer: *const c_char,
        size: usize,
        allocator: *mut c_void,
    ) -> *mut metacall_value_t;

    // registration
    pub fn metacall_register(
        name: *const c_char,
        invoke: Option<
            unsafe extern "C" fn(
                argc: usize,
                args: *mut *mut metacall_value_t,
                data: *mut c_void,
            ) -> *mut metacall_value_t,
        >,
        func: *mut *mut metacall_value_t,
        return_type: metacall_value_id,
        size: usize,
        ...
    ) -> c_int;
    pub fn metacall_registerv(
        name: *const c_char,
        invoke: Option<
            unsafe extern "C" fn(
                argc: usize,
                args: *mut *mut metacall_value_t,
                data: *mut c_void,
            ) -> *mut metacall_value_t,
        >,
        func: *mut *mut metacall_value_t,
        return_type: metacall_value_id,
        size: usize,
        types: *mut metacall_value_id,
    ) -> c_int;
    pub fn metacall_registerv_closure(
        name: *const c_char,
        invoke: Option<
            unsafe extern "C" fn(
                argc: usize,
                args: *mut *mut metacall_value_t,
                data: *mut c_void,
            ) -> *mut metacall_value_t,
        >,
        func: *mut *mut metacall_value_t,
        return_type: metacall_value_id,
        size: usize,
        types: *mut metacall_value_id,
        data: *mut c_void,
    ) -> c_int;
    pub fn metacall_register_loaderv(
        loader: *mut metacall_loader_t,
        handle: *mut metacall_handle_t,
        name: *const c_char,
        invoke: Option<
            unsafe extern "C" fn(
                argc: usize,
                args: *mut *mut metacall_value_t,
                data: *mut c_void,
            ) -> *mut metacall_value_t,
        >,
        return_type: metacall_value_id,
        size: usize,
        types: *mut metacall_value_id,
        data: *mut c_void,
    ) -> c_int;

    // templates
    pub fn metacall_template(name: *const c_char) -> *mut metacall_template_t;
    pub fn metacall_handle_template(
        handle: *mut metacall_handle_t,
        name: *const c_char,
    ) -> *mut metacall_template_t;
    pub fn metacall_template_size(tpl: *mut metacall_template_t) -> usize;
    pub fn metacall_template_parameter(
        tpl: *mut metacall_template_t,
        index: usize,
    ) -> *const c_char;
    pub fn metacall_template_instantiate(
        tpl: *mut metacall_template_t,
        args: *mut *mut metacall_value_t,
        size: usize,
    ) -> *mut metacall_value_t;

    // async / futures
    pub fn metacall_await(
        name: *const c_char,
        args: *mut *mut metacall_value_t,
        resolve_callback: metacall_await_callback,
        reject_callback: metacall_await_callback,
        data: *mut c_void,
    ) -> *mut metacall_value_t;
    pub fn metacall_await_future(
        f: *mut metacall_future_t,
        resolve_callback: metacall_await_callback,
        reject_callback: metacall_await_callback,
        data: *mut c_void,
    ) -> *mut metacall_value_t;
    pub fn metacall_await_s(
        name: *const c_char,
        args: *mut *mut metacall_value_t,
        size: usize,
        resolve_callback: metacall_await_callback,
        reject_callback: metacall_await_callback,
        data: *mut c_void,
    ) -> *mut metacall_value_t;
    pub fn metacallfv_await(
        func: *mut metacall_function_t,
        args: *mut *mut metacall_value_t,
        resolve_callback: metacall_await_callback,
        reject_callback: metacall_await_callback,
        data: *mut c_void,
    ) -> *mut metacall_value_t;
    pub fn metacallfv_await_s(
        func: *mut metacall_function_t,
        args: *mut *mut metacall_value_t,
        size: usize,
        resolve_callback: metacall_await_callback,
        reject_callback: metacall_await_callback,
        data: *mut c_void,
    ) -> *mut metacall_value_t;
    pub fn metacallfv_await_struct_s(
        func: *mut metacall_function_t,
        args: *mut *mut metacall_value_t,
        size: usize,
        cb: metacall_await_callbacks_t,
        data: *mut c_void,
    ) -> *mut metacall_value_t;
    pub fn metacallfmv_await(
        func: *mut metacall_function_t,
        keys: *mut *mut metacall_value_t,
        values: *mut *mut metacall_value_t,
        resolve_callback: metacall_await_callback,
        reject_callback: metacall_await_callback,
        data: *mut c_void,
    ) -> *mut metacall_value_t;
    pub fn metacallfmv_await_s(
        func: *mut metacall_function_t,
        keys: *mut *mut metacall_value_t,
        values: *mut *mut metacall_value_t,
        size: usize,
        resolve_callback: metacall_await_callback,
        reject_callback: metacall_await_callback,
        data: *mut c_void,
    ) -> *mut metacall_value_t;
    pub fn metacallfs_await(
        func: *mut metacall_function_t,
        buffer: *const c_char,
        size: usize,
        allocator: *mut c_void,
        resolve_callback: metacall_await_callback,
        reject_callback: metacall_await_callback,
        data: *mut c_void,
    ) -> *mut metacall_value_t;
    pub fn metacallfms_await(
        func: *mut metacall_function_t,
        buffer: *const c_char,
        size: usize,
        allocator: *mut c_void,
        resolve_callback: metacall_await_callback,
        reject_callback: metacall_await_callback,
        data: *mut c_void,
    ) -> *mut metacall_value_t;

    // classes and objects
    pub fn metacall_class(name: *const c_char) -> *mut metacall_class_t;
    pub fn metacall_handle_class(
        handle: *mut metacall_handle_t,
        name: *const c_char,
    ) -> *mut metacall_class_t;
    pub fn metacallv_class(
        cls: *mut metacall_class_t,
        name: *const c_char,
        args: *mut *mut metacall_value_t,
        size: usize,
    ) -> *mut metacall_value_t;
    pub fn metacallt_class(
        cls: *mut metacall_class_t,
        name: *const c_char,
        ret: metacall_value_id,
        args: *mut *mut metacall_value_t,
        size: usize,
    ) -> *mut metacall_value_t;
    pub fn metacall_class_new(
        cls: *mut metacall_class_t,
        name: *const c_char,
        args: *mut *mut metacall_value_t,
        size: usize,
    ) -> *mut metacall_value_t;
    pub fn metacall_class_static_get(
        cls: *mut metacall_class_t,
        key: *const c_char,
    ) -> *mut metacall_value_t;
    pub fn metacall_class_static_set(
        cls: *mut metacall_class_t,
        key: *const c_char,
        v: *mut metacall_value_t,
    ) -> c_int;
    pub fn metacallv_object(
        obj: *mut metacall_object_t,
        name: *const c_char,
        args: *mut *mut metacall_value_t,
        size: usize,
    ) -> *mut metacall_value_t;
    pub fn metacallt_object(
        obj: *mut metacall_object_t,
        name: *const c_char,
        ret: metacall_value_id,
        args: *mut *mut metacall_value_t,
        size: usize,
    ) -> *mut metacall_value_t;
    pub fn metacall_object_get(
        obj: *mut metacall_object_t,
        key: *const c_char,
    ) -> *mut metacall_value_t;
    pub fn metacall_object_set(
        obj: *mut metacall_object_t,
        key: *const c_char,
        v: *mut metacall_value_t,
    ) -> c_int;

    // throwable, inspect, serial, plugins, version
    pub fn metacall_throwable_value(th: *mut metacall_throwable_t) -> *mut metacall_value_t;
    pub fn metacall_inspect(size: *mut usize, allocator: *mut c_void) -> *mut c_char;
    pub fn metacall_inspect_value() -> *mut metacall_value_t;
    pub fn metacall_serialize(
        name: *const c_char,
        v: *mut metacall_value_t,
        size: *mut usize,
        allocator: *mut c_void,
    ) -> *mut c_char;
    pub fn metacall_deserialize(
        name: *const c_char,
        buffer: *const c_char,
        size: usize,
        allocator: *mut c_void,
    ) -> *mut metacall_value_t;
    pub fn metacall_plugin_extension() -> *mut metacall_handle_t;
    pub fn metacall_plugin_core() -> *mut metacall_handle_t;
    pub fn metacall_plugin_path() -> *const c_char;
    pub fn metacall_version() -> *const metacall_version_type;
    pub fn metacall_version_hex_make(major: c_uint, minor: c_uint, patch: c_uint) -> u32;
    pub fn metacall_version_hex() -> u32;
    pub fn metacall_version_str() -> *const c_char;
    pub fn metacall_version_revision() -> *const c_char;
    pub fn metacall_version_name() -> *const c_char;
    pub fn metacall_print_info() -> *const c_char;
}
