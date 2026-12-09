/*
 *	Loader Library by Parra Studios
 *	A plugin for loading python code at run-time into a process.
 *
 *	Copyright (C) 2016 - 2026 Vicente Eduardo Ferrer Garcia <vic798@gmail.com>
 *
 *	Licensed under the Apache License, Version 2.0 (the "License");
 *	you may not use this file except in compliance with the License.
 *	You may obtain a copy of the License at
 *
 *		http://www.apache.org/licenses/LICENSE-2.0
 *
 *	Unless required by applicable law or agreed to in writing, software
 *	distributed under the License is distributed on an "AS IS" BASIS,
 *	WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
 *	See the License for the specific language governing permissions and
 *	limitations under the License.
 *
 */

#include <py_loader/py_loader_class.h>
#include <py_loader/py_loader_dict.h>
#include <py_loader/py_loader_func.h>
#include <py_loader/py_loader_impl.h>
#include <py_loader/py_loader_object.h>
#include <py_loader/py_loader_port.h>
#include <py_loader/py_loader_symbol_fallback.h>
#include <py_loader/py_loader_threading.h>

#include <loader/loader.h>
#include <loader/loader_impl.h>

#include <portability/portability_executable_path.h>
#include <portability/portability_path.h>

#include <reflect/reflect_class.h>
#include <reflect/reflect_context.h>
#include <reflect/reflect_function.h>
#include <reflect/reflect_object.h>
#include <reflect/reflect_scope.h>
#include <reflect/reflect_type.h>

#include <log/log.h>

#include <adt/adt_set.h>

#include <memory/memory_sanitizer.h>

#include <threading/threading_thread.h>
#include <threading/threading_thread_id.h>

#include <metacall/metacall.h>

#include <stdbool.h>
#include <stdlib.h>

#if (!defined(NDEBUG) || defined(DEBUG) || defined(_DEBUG) || defined(__DEBUG) || defined(__DEBUG__))
	#define DEBUG_ENABLED 1
#else
	#define DEBUG_ENABLED 0
#endif

/* Set this variable to 1 in order to debug garbage collection data
* and threading flow for improving the debug of memory leaks and async bugs.
* Set it to 0 in order to remove all the noise.
*/
#define DEBUG_PRINT_ENABLED 0

/* Arguments up to this size are converted into the stack, avoiding the allocation in each method call */
#define PY_LOADER_IMPL_METHOD_ARGS_STACK_SIZE 16

struct loader_impl_py_function_type
{
	PyObject *func;
	PyObject **values; // Cache and re-use the values array
	struct loader_impl_type *impl;
};

struct loader_impl_py_future_type
{
	struct loader_impl_type *impl;
	struct loader_impl_py_type *py_impl;
	PyObject *future;
};

struct loader_impl_py_class_type
{
	PyObject *cls;
	struct loader_impl_type *impl;
};

struct loader_impl_py_object_type
{
	PyObject *obj;
	struct loader_impl_type *impl;
};

struct loader_impl_py_handle_module_type
{
	PyObject *instance;
	PyObject *name;
};

struct loader_impl_py_handle_type
{
	struct loader_impl_py_handle_module_type *modules;
	size_t size;
};

struct loader_impl_py_type
{
	PyObject *inspect_module;
	PyObject *inspect_signature;
	PyObject *inspect_getattr_static;
	PyObject *inspect_getfullargspec;
	PyObject *inspect_ismethod;
	PyObject *inspect_isclass;
	PyObject *builtins_module;
	PyObject *traceback_module;
	PyObject *traceback_format_exception;
	PyObject *import_module;
	PyObject *import_function;

	/* Cache of classes indexed by Python type, it holds a strong reference to each type, so the address cannot be reused */
	struct set_type *class_cache;

	/* Start asyncio required modules */
	PyObject *asyncio_module;
	PyObject *asyncio_iscoroutinefunction;
	PyObject *asyncio_get_running_loop;
	PyObject *asyncio_loop;
	struct threading_thread_type asyncio_thread;
	PyObject *thread_background_future_check;
	PyObject *thread_background_future_create;
	PyObject *thread_background_future_resolve;
	PyObject *thread_background_future_reject;
	PyObject *thread_background_module;
	PyObject *thread_background_start;
	PyObject *thread_background_run;
	PyObject *thread_background_send;
	PyObject *thread_background_stop;
	PyObject *thread_background_register_atexit;
	PyObject *py_task_callback_handler;
	/* End asyncio required modules */

#if DEBUG_ENABLED
	PyObject *gc_module;
	PyObject *gc_set_debug;
	PyObject *gc_debug_leak;
	PyObject *gc_debug_stats;
#endif
};

struct loader_impl_py_await_invoke_callback_state_type
{
	struct loader_impl_type *impl;
	struct value_type *func_val;
	function_resolve_callback resolve_callback;
	function_reject_callback reject_callback;
	void *context;
	PyObject *coroutine;
};

static int py_loader_impl_check_class(struct loader_impl_py_type *py_impl, PyObject *obj);

static void py_loader_impl_error_print(struct loader_impl_py_type *py_impl);

static struct value_type *py_loader_impl_throwable_value(struct loader_impl_py_type *py_impl);

static struct value_type *py_loader_impl_exception_value(struct loader_impl_py_type *py_impl, PyObject *type_obj, PyObject *value_obj, PyObject *traceback_obj);

static struct value_type *py_loader_impl_throwable_from_exception(struct loader_impl_py_type *py_impl, PyObject *exc);

#if DEBUG_ENABLED && DEBUG_PRINT_ENABLED
	#if (defined(__ADDRESS_SANITIZER__) || defined(__MEMORY_SANITIZER__))
static void py_loader_impl_gc_print(struct loader_impl_py_type *py_impl);
	#endif

static void py_loader_impl_sys_path_print(PyObject *sys_path_list);
#endif

static struct function_interface_type *function_py_singleton(void);

static struct type_interface_type *type_py_singleton(void);

static struct object_interface_type *py_object_interface_singleton(void);

static struct class_interface_type *py_class_interface_singleton(void);

static size_t py_loader_impl_discover_callable_args_count(struct loader_impl_py_type *py_impl, PyObject *callable);

static int py_loader_impl_discover_func(struct loader_impl_type *impl, PyObject *func, struct function_type *f);

static int py_loader_impl_discover_method(struct loader_impl_type *impl, PyObject *callable, struct method_type *m, bool is_static);

static struct type_type *py_loader_impl_get_type(struct loader_impl_type *impl, PyObject *obj);

static int py_loader_impl_discover_constructor(struct loader_impl_type *impl, PyObject *py_class, struct class_type *c);

static int py_loader_impl_discover_class(struct loader_impl_type *impl, PyObject *read_only_dict, struct class_type *c);

static struct value_type *py_loader_impl_class_value(struct loader_impl_type *impl, struct loader_impl_py_type *py_impl, PyObject *py_class);

static void py_loader_impl_class_cache_destroy(struct loader_impl_py_type *py_impl);

static void py_loader_impl_value_ptr_finalize(struct value_type *v, void *data);

static int py_loader_impl_finalize(struct loader_impl_py_type *py_impl, const int host);

static PyObject *py_loader_impl_load_from_memory_compile(struct loader_impl_py_type *py_impl, const loader_name name, const char *buffer);

/* Implements: if __name__ == "__main__": */
static int py_loader_impl_run_main = 1;
static char *py_loader_impl_main_module = NULL;

/* Implements PyCapsules with null value internally */
static const char py_loader_capsule_null_id[] = "__metacall_capsule_null__";

PyObject *py_loader_impl_capsule_new_null(void)
{
	/* We want to create a new capsule with contents set to NULL, but PyCapsule
	* does not allow that, instead we are going to identify our NULL capsule with
	* this configuration (setting the capsule to Py_None) */
	return PyCapsule_New((void *)Py_NonePtr(), py_loader_capsule_null_id, NULL);
}

void py_loader_impl_value_ptr_finalize(struct value_type *v, void *data)
{
	type_id id = value_type_id(v);

	if (id == TYPE_PTR)
	{
		if (data != NULL)
		{
			struct loader_impl_type *impl = (struct loader_impl_type *)data;

			if (loader_is_destroyed(impl) != 0)
			{
				PyObject *obj = (PyObject *)value_to_ptr(v);

				py_loader_thread_delayed_destroy(obj);
			}
		}
	}
}

int type_py_interface_create(struct type_type *t, type_impl impl)
{
	(void)t;
	(void)impl;

	return 0;
}

void type_py_interface_destroy(struct type_type *t, type_impl impl)
{
	PyObject *builtin = (PyObject *)impl;

	(void)t;

	if (Py_IsInitialized() != 0)
	{
		py_loader_thread_acquire();
		Py_DecRef(builtin);
		py_loader_thread_release();
	}
}

struct type_interface_type *type_py_singleton(void)
{
	static struct type_interface_type py_type_interface = {
		&type_py_interface_create,
		&type_py_interface_destroy
	};

	return &py_type_interface;
}

int function_py_interface_create(struct function_type *func, function_impl impl)
{
	struct loader_impl_py_function_type *py_func = (struct loader_impl_py_function_type *)impl;

	struct signature_type *s = function_signature(func);

	const size_t args_size = signature_count(s);

	if (args_size > 0)
	{
		py_func->values = malloc(sizeof(PyObject *) * args_size);

		if (py_func->values == NULL)
		{
			return 1;
		}

		for (size_t iterator = 0; iterator < args_size; ++iterator)
		{
			py_func->values[iterator] = NULL;
		}
	}
	else
	{
		py_func->values = NULL;
	}

	return 0;
}

int future_py_interface_create(struct future_type *f, future_impl impl)
{
	(void)f;
	(void)impl;

	return 0;
}

void future_py_interface_destroy(struct future_type *f, future_impl impl)
{
	struct loader_impl_py_future_type *py_future = (struct loader_impl_py_future_type *)impl;

	(void)f;

	if (py_future != NULL)
	{
		if (loader_is_destroyed(py_future->impl) != 0)
		{
			py_loader_thread_delayed_destroy(py_future->future);
		}

		free(py_future);
	}
}

struct future_interface_type *future_py_singleton(void)
{
	static struct future_interface_type py_future_interface = {
		&future_py_interface_create,
		NULL,
		&future_py_interface_destroy
	};

	return &py_future_interface;
}

int py_object_interface_create(struct object_type *obj, object_impl impl)
{
	(void)obj;

	struct loader_impl_py_object_type *py_obj = impl;

	py_obj->impl = NULL;
	py_obj->obj = NULL;

	return 0;
}

/* TODO: get and set is actually the same as static_get and static_set but applied to an object instead of a class */
struct value_type *py_object_interface_get(struct object_type *obj, object_impl impl, struct accessor_type *accessor)
{
	(void)obj;

	py_loader_thread_acquire();

	struct loader_impl_py_object_type *py_object = (struct loader_impl_py_object_type *)impl;
	PyObject *pyobject_object = py_object->obj;
	PyObject *key_py_str = PyUnicode_FromString(attribute_name(accessor->data.attr));
	PyObject *generic_attr = PyObject_GenericGetAttr(pyobject_object, key_py_str);
	Py_DecRef(key_py_str);

	if (generic_attr == NULL)
	{
		py_loader_impl_error_print(loader_impl_get(py_object->impl));
		py_loader_thread_release();
		return NULL;
	}

	struct value_type *v = py_loader_impl_capi_to_value(py_object->impl, generic_attr, py_loader_impl_capi_to_value_type(py_object->impl, generic_attr));
	Py_DecRef(generic_attr);

	py_loader_thread_release();

	return v;
}

int py_object_interface_set(struct object_type *obj, object_impl impl, struct accessor_type *accessor, struct value_type *v)
{
	(void)obj;

	py_loader_thread_acquire();

	struct loader_impl_py_object_type *py_object = (struct loader_impl_py_object_type *)impl;
	PyObject *pyobject_object = py_object->obj;
	PyObject *py_value = NULL;

	if (py_loader_impl_value_to_capi(py_object->impl, value_type_id(v), v, &py_value) != 0)
	{
		py_loader_impl_exception_log(py_value);
		py_loader_thread_release();
		return 1;
	}

	PyObject *key_py_str = PyUnicode_FromString(attribute_name(accessor->data.attr));

	if (key_py_str == NULL)
	{
		py_loader_impl_error_print(loader_impl_get(py_object->impl));
		Py_DecRef(py_value);
		py_loader_thread_release();
		return 1;
	}

	int result = PyObject_GenericSetAttr(pyobject_object, key_py_str, py_value);

	Py_DecRef(key_py_str);
	Py_DecRef(py_value);

	if (result != 0)
	{
		py_loader_impl_error_print(loader_impl_get(py_object->impl));
	}

	py_loader_thread_release();

	return result;
}

struct value_type *py_object_interface_method_invoke(struct object_type *obj, object_impl impl, struct method_type *m, struct value_type *args[], size_t argc)
{
	(void)obj;

	struct loader_impl_py_object_type *obj_impl = (struct loader_impl_py_object_type *)impl;

	if (obj_impl == NULL || obj_impl->obj == NULL)
	{
		return NULL;
	}

	struct value_type *ret = NULL;
	PyObject *stack_args[PY_LOADER_IMPL_METHOD_ARGS_STACK_SIZE];
	PyObject **py_args = argc < PY_LOADER_IMPL_METHOD_ARGS_STACK_SIZE ? stack_args : malloc(sizeof(PyObject *) * (argc + 1));

	if (py_args == NULL)
	{
		return NULL;
	}

	py_loader_thread_acquire();

	PyObject *name = PyUnicode_FromString(method_name(m));

	if (name == NULL)
	{
		goto release;
	}

	/* The first argument is the instance itself */
	py_args[0] = obj_impl->obj;

	for (size_t args_count = 0; args_count < argc; ++args_count)
	{
		PyObject *arg = NULL;

		if (py_loader_impl_value_to_capi(obj_impl->impl, value_type_id(args[args_count]), args[args_count], &arg) != 0)
		{
			for (size_t cleanup_count = 0; cleanup_count < args_count; ++cleanup_count)
			{
				Py_DecRef(py_args[cleanup_count + 1]);
			}

			Py_DecRef(name);
			ret = py_loader_impl_throwable_from_exception(loader_impl_get(obj_impl->impl), arg);
			goto release;
		}

		py_args[args_count + 1] = arg;
	}

#if PY_VERSION_HEX >= 0x03090000
	/* Call the method without building the arguments tuple nor the bound method */
	PyObject *result = PyObject_VectorcallMethod(name, py_args, argc + 1, NULL);
#else
	PyObject *result = NULL;
	PyObject *callable = PyObject_GetAttr(obj_impl->obj, name);

	if (callable != NULL)
	{
		PyObject *args_tuple = PyTuple_New(argc);

		if (args_tuple != NULL)
		{
			for (size_t args_count = 0; args_count < argc; ++args_count)
			{
				Py_IncRef(py_args[args_count + 1]);
				PyTuple_SET_ITEM(args_tuple, args_count, py_args[args_count + 1]);
			}

			result = PyObject_Call(callable, args_tuple, NULL);

			Py_DecRef(args_tuple);
		}

		Py_DecRef(callable);
	}
#endif

	for (size_t args_count = 0; args_count < argc; ++args_count)
	{
		Py_DecRef(py_args[args_count + 1]);
	}

	Py_DecRef(name);

	if (result == NULL)
	{
		ret = py_loader_impl_throwable_value(loader_impl_get(obj_impl->impl));
		goto release;
	}

	ret = py_loader_impl_capi_to_value(obj_impl->impl, result, py_loader_impl_capi_to_value_type(obj_impl->impl, result));

	Py_DecRef(result);

release:
	py_loader_thread_release();

	if (py_args != stack_args)
	{
		free(py_args);
	}

	return ret;
}

struct value_type *py_object_interface_method_await(struct object_type *obj, object_impl impl, struct method_type *m, struct value_type *args[], size_t size, object_resolve_callback resolve, object_reject_callback reject, void *ctx)
{
	// TODO
	(void)obj;
	(void)impl;
	(void)m;
	(void)args;
	(void)size;
	(void)resolve;
	(void)reject;
	(void)ctx;

	return NULL;
}

int py_object_interface_destructor(struct object_type *obj, object_impl impl)
{
	(void)obj;
	(void)impl;

	/* Python destructors are automatically called when ref count is zero and GC happens */

	return 0;
}

void py_object_interface_destroy(struct object_type *obj, object_impl impl)
{
	(void)obj;

	struct loader_impl_py_object_type *py_object = (struct loader_impl_py_object_type *)impl;

	if (py_object != NULL)
	{
		if (loader_is_destroyed(py_object->impl) != 0)
		{
			if (py_object->obj != NULL)
			{
				py_loader_thread_delayed_destroy(py_object->obj);
			}
		}

		free(py_object);
	}
}

struct object_interface_type *py_object_interface_singleton(void)
{
	static struct object_interface_type py_object_interface = {
		&py_object_interface_create,
		&py_object_interface_get,
		&py_object_interface_set,
		&py_object_interface_method_invoke,
		&py_object_interface_method_await,
		&py_object_interface_destructor,
		&py_object_interface_destroy
	};

	return &py_object_interface;
}

int py_class_interface_create(struct class_type *cls, class_impl impl)
{
	(void)cls;

	struct loader_impl_py_class_type *py_cls = impl;

	py_cls->cls = NULL;
	py_cls->impl = NULL;

	return 0;
}

struct object_type *py_class_interface_constructor(struct class_type *cls, class_impl impl, const char *name, struct constructor_type *ctor, struct value_type *args[], size_t argc)
{
	(void)ctor;

	struct loader_impl_py_class_type *py_cls = impl;

	struct loader_impl_py_object_type *py_obj = malloc(sizeof(struct loader_impl_py_object_type));

	if (py_obj == NULL)
	{
		return NULL;
	}

	struct object_type *obj = object_create(name, ACCESSOR_TYPE_STATIC, py_obj, &py_object_interface_singleton, cls);

	if (obj == NULL)
	{
		free(py_obj);
		return NULL;
	}

	/* Get loader implementation from class */
	py_obj->impl = py_cls->impl;
	py_obj->obj = NULL;

	py_loader_thread_acquire();

	PyObject *args_tuple = PyTuple_New(argc);

	if (args_tuple == NULL)
	{
		py_loader_thread_release();
		object_destroy(obj);
		return NULL;
	}

	for (size_t i = 0; i < argc; i++)
	{
		PyObject *arg = NULL;

		if (py_loader_impl_value_to_capi(py_cls->impl, value_type_id(args[i]), args[i], &arg) != 0)
		{
			py_loader_impl_exception_log(arg);
			Py_DecRef(args_tuple);
			py_loader_thread_release();
			object_destroy(obj);
			return NULL;
		}

		PyTuple_SET_ITEM(args_tuple, i, arg);
	}

	/* Calling the class will create an instance (object) */
	PyObject *python_object = PyObject_Call(py_cls->cls, args_tuple, NULL);

	Py_DecRef(args_tuple);

	if (python_object == NULL)
	{
		py_loader_impl_error_print(loader_impl_get(py_cls->impl));
		py_loader_thread_release();
		object_destroy(obj);
		return NULL;
	}

	py_loader_thread_release();
	py_obj->obj = python_object;

	return obj;
}

struct value_type *py_class_interface_static_get(struct class_type *cls, class_impl impl, struct accessor_type *accessor)
{
	(void)cls;

	struct loader_impl_py_class_type *py_class = (struct loader_impl_py_class_type *)impl;
	PyObject *pyobject_class = py_class->cls;
	char *attr_name = attribute_name(accessor->data.attr);

	if (attr_name == NULL)
	{
		return NULL;
	}

	py_loader_thread_acquire();

	PyObject *key_py_str = PyUnicode_FromString(attr_name);
	PyObject *generic_attr = PyObject_GenericGetAttr(pyobject_class, key_py_str);
	Py_DecRef(key_py_str);

	if (generic_attr == NULL)
	{
		py_loader_impl_error_print(loader_impl_get(py_class->impl));
		py_loader_thread_release();
		return NULL;
	}

	struct value_type *v = py_loader_impl_capi_to_value(py_class->impl, generic_attr, py_loader_impl_capi_to_value_type(py_class->impl, generic_attr));
	Py_DecRef(generic_attr);

	py_loader_thread_release();

	return v;
}

int py_class_interface_static_set(struct class_type *cls, class_impl impl, struct accessor_type *accessor, struct value_type *v)
{
	(void)cls;

	struct loader_impl_py_class_type *py_class = (struct loader_impl_py_class_type *)impl;
	char *attr_name = attribute_name(accessor->data.attr);

	if (attr_name == NULL)
	{
		return 1;
	}

	py_loader_thread_acquire();

	PyObject *py_value = NULL;

	if (py_loader_impl_value_to_capi(py_class->impl, value_type_id(v), v, &py_value) != 0)
	{
		py_loader_impl_exception_log(py_value);
		py_loader_thread_release();
		return 1;
	}

	PyObject *key_py_str = PyUnicode_FromString(attr_name);

	if (key_py_str == NULL)
	{
		py_loader_impl_error_print(loader_impl_get(py_class->impl));
		Py_DecRef(py_value);
		py_loader_thread_release();
		return 1;
	}

	int result = PyObject_SetAttr(py_class->cls, key_py_str, py_value);

	Py_DecRef(key_py_str);
	Py_DecRef(py_value);

	py_loader_thread_release();

	return result;
}

struct value_type *py_class_interface_static_invoke(struct class_type *cls, class_impl impl, struct method_type *m, struct value_type *args[], size_t argc)
{
	(void)cls;

	struct loader_impl_py_class_type *cls_impl = (struct loader_impl_py_class_type *)impl;

	if (cls_impl == NULL || cls_impl->cls == NULL)
	{
		return NULL;
	}

	struct value_type *ret = NULL;
	char *static_method_name = method_name(m);

	py_loader_thread_acquire();

	PyObject *method = PyObject_GetAttrString(cls_impl->cls, static_method_name);

	if (method == NULL)
	{
		goto cleanup;
	}

	PyObject *args_tuple = PyTuple_New(argc);

	if (args_tuple == NULL)
	{
		goto cleanup;
	}

	for (size_t i = 0; i < argc; i++)
	{
		PyObject *arg = NULL;

		if (py_loader_impl_value_to_capi(cls_impl->impl, value_type_id(args[i]), args[i], &arg) != 0)
		{
			Py_DecRef(args_tuple);
			Py_DecRef(method);
			ret = py_loader_impl_throwable_from_exception(loader_impl_get(cls_impl->impl), arg);
			goto cleanup;
		}

		PyTuple_SET_ITEM(args_tuple, i, arg);
	}

	PyObject *python_object = PyObject_Call(method, args_tuple, NULL);

	Py_DecRef(args_tuple);
	Py_DecRef(method);

	if (python_object == NULL)
	{
		goto cleanup;
	}

	ret = py_loader_impl_capi_to_value(impl, python_object, py_loader_impl_capi_to_value_type(cls_impl->impl, python_object));

	Py_DecRef(python_object);

cleanup:
	py_loader_thread_release();
	return ret;
}

struct value_type *py_class_interface_static_await(struct class_type *cls, class_impl impl, struct method_type *m, struct value_type *args[], size_t size, class_resolve_callback resolve, class_reject_callback reject, void *ctx)
{
	// TODO
	(void)cls;
	(void)impl;
	(void)m;
	(void)args;
	(void)size;
	(void)resolve;
	(void)reject;
	(void)ctx;

	return NULL;
}

void py_class_interface_destroy(struct class_type *cls, class_impl impl)
{
	struct loader_impl_py_class_type *py_class = (struct loader_impl_py_class_type *)impl;

	(void)cls;

	if (py_class != NULL)
	{
		if (loader_is_destroyed(py_class->impl) != 0)
		{
			py_loader_thread_delayed_destroy(py_class->cls);
		}

		free(py_class);
	}
}

struct class_interface_type *py_class_interface_singleton(void)
{
	static struct class_interface_type py_class_interface = {
		&py_class_interface_create,
		&py_class_interface_constructor,
		&py_class_interface_static_get,
		&py_class_interface_static_set,
		&py_class_interface_static_invoke,
		&py_class_interface_static_await,
		&py_class_interface_destroy
	};

	return &py_class_interface;
}

int py_loader_impl_check_future(struct loader_impl_py_type *py_impl, PyObject *obj)
{
	PyObject *args_tuple = PyTuple_New(1);

	Py_IncRef(obj);

	PyTuple_SetItem(args_tuple, 0, obj);

	PyObject *result = PyObject_Call(py_impl->thread_background_future_check, args_tuple, NULL);

	Py_DecRef(args_tuple);

	if (result == NULL)
	{
		if (PyErr_Occurred() != NULL)
		{
			py_loader_impl_error_print(py_impl);
		}

		return 0;
	}

	int ret = PyObject_IsTrue(result);

	Py_DecRef(result);

	return ret;
}

PyObject *py_loader_impl_get_running_loop(struct loader_impl_py_type *py_impl)
{
	return PyObject_CallFunctionObjArgs(py_impl->asyncio_get_running_loop, NULL);
}

PyObject *py_loader_impl_future_create(struct loader_impl_py_type *py_impl, PyObject *loop)
{
	return PyObject_CallFunctionObjArgs(py_impl->thread_background_future_create, loop, NULL);
}

static int py_loader_impl_future_settle(struct loader_impl_py_type *py_impl, PyObject *func, PyObject *loop, PyObject *f, PyObject *obj)
{
	PyObject *result = PyObject_CallFunctionObjArgs(func, loop, f, obj, NULL);

	if (result == NULL)
	{
		if (PyErr_Occurred() != NULL)
		{
			py_loader_impl_error_print(py_impl);
		}

		return 1;
	}

	Py_DecRef(result);

	return 0;
}

int py_loader_impl_future_resolve(struct loader_impl_py_type *py_impl, PyObject *loop, PyObject *f, PyObject *value)
{
	return py_loader_impl_future_settle(py_impl, py_impl->thread_background_future_resolve, loop, f, value);
}

int py_loader_impl_future_reject(struct loader_impl_py_type *py_impl, PyObject *loop, PyObject *f, PyObject *exception)
{
	return py_loader_impl_future_settle(py_impl, py_impl->thread_background_future_reject, loop, f, exception);
}

int py_loader_impl_check_async(struct loader_impl_py_type *py_impl, PyObject *func)
{
	PyObject *result = PyObject_CallFunctionObjArgs(py_impl->asyncio_iscoroutinefunction, func, NULL);

	if (result == NULL)
	{
		if (PyErr_Occurred() != NULL)
		{
			py_loader_impl_error_print(py_impl);
		}

		return -1;
	}

	int ret = PyObject_IsTrue(result);

	Py_DecRef(result);

	return ret;
}

int py_loader_impl_check_class(struct loader_impl_py_type *py_impl, PyObject *obj)
{
	PyObject *is_class = PyObject_CallFunction(py_impl->inspect_isclass, "O", obj);

	if (is_class == NULL)
	{
		PyErr_Clear();
		return -1;
	}

	int result = !(PyObject_IsTrue(is_class) == 1);

	Py_DecRef(is_class);

	return result;
}

type_id py_loader_impl_capi_to_value_type(struct loader_impl_type *impl, PyObject *obj)
{
	struct loader_impl_py_type *py_impl = loader_impl_get(impl);

	if (PyBool_Check(obj))
	{
		return TYPE_BOOL;
	}
#if PY_MAJOR_VERSION == 2
	else if (PyInt_Check(obj))
	{
		return TYPE_INT;
	}
#elif PY_MAJOR_VERSION == 3
	else if (PyLong_Check(obj))
	{
		return TYPE_LONG;
	}
#endif
	else if (PyFloat_Check(obj))
	{
		return TYPE_DOUBLE;
	}
#if PY_MAJOR_VERSION == 2
	else if (PyString_Check(obj))
	{
		return TYPE_STRING;
	}
#elif PY_MAJOR_VERSION == 3
	else if (PyUnicode_Check(obj))
	{
		return TYPE_STRING;
	}
#endif
	else if (PyBytes_Check(obj))
	{
		return TYPE_BUFFER;
	}
	else if (PyList_Check(obj) || PyTuple_Check(obj))
	{
		return TYPE_ARRAY;
	}
	else if (PyDict_Check(obj))
	{
		return TYPE_MAP;
	}
	else if (PyCapsule_CheckExact(obj))
	{
		return TYPE_PTR;
	}
	else if (PyFunction_Check(obj) || PyCFunction_Check(obj) || py_loader_impl_func_check(obj))
	{
		return TYPE_FUNCTION;
	}
	else if (py_loader_impl_class_check(obj))
	{
		/* It must be checked before inspect.isclass, wrapped classes are handled by their own path */
		return TYPE_CLASS;
	}
	else if (py_loader_impl_object_check(obj))
	{
		/* It must be checked before the future check, which calls into Python */
		return TYPE_OBJECT;
	}
	else if (obj == Py_NonePtr())
	{
		return TYPE_NULL;
	}
	else if (PyExceptionInstance_Check(obj))
	{
		return TYPE_EXCEPTION;
	}
	else if (py_loader_impl_check_future(py_impl, obj) == 1)
	{
		return TYPE_FUTURE;
	}

	int result = py_loader_impl_check_class(py_impl, obj);

	if (result == 0)
	{
		return TYPE_CLASS;
	}
	else if (result == 1)
	{
		return TYPE_OBJECT;
	}
	else
	{
		return TYPE_INVALID;
	}
}

struct value_type *py_loader_impl_capi_to_value(struct loader_impl_type *impl, PyObject *obj, type_id id)
{
	struct value_type *v = NULL;

	if (id == TYPE_BOOL)
	{
		boolean b = (PyObject_IsTrue(obj) == 1) ? 1 : 0;

		v = value_create_bool(b);
	}
	else if (id == TYPE_INT)
	{
#if PY_MAJOR_VERSION == 2
		long l = PyInt_AsLong(obj);
#elif PY_MAJOR_VERSION == 3
		long l = PyLong_AsLong(obj);
#endif

		/* TODO: Review overflow */
		int i = (int)l;

		v = value_create_int(i);
	}
	else if (id == TYPE_LONG)
	{
		long l = PyLong_AsLong(obj);

		v = value_create_long(l);
	}
	else if (id == TYPE_FLOAT)
	{
		double d = PyFloat_AsDouble(obj);

		v = value_create_float((float)d);
	}
	else if (id == TYPE_DOUBLE)
	{
		double d = PyFloat_AsDouble(obj);

		v = value_create_double(d);
	}
	else if (id == TYPE_STRING)
	{
		const char *str = NULL;

		Py_ssize_t length = 0;

#if PY_MAJOR_VERSION == 2
		if (PyString_AsStringAndSize(obj, &str, &length) == -1)
		{
			if (PyErr_Occurred() != NULL)
			{
				struct loader_impl_py_type *py_impl = loader_impl_get(impl);

				py_loader_impl_error_print(py_impl);
			}
		}
#elif PY_MAJOR_VERSION == 3
		str = PyUnicode_AsUTF8AndSize(obj, &length);
#endif

		v = value_create_string(str, (size_t)length);
	}
	else if (id == TYPE_BUFFER)
	{
		char *str = NULL;

		Py_ssize_t length = 0;

#if PY_MAJOR_VERSION == 2

		/* TODO */

#elif PY_MAJOR_VERSION == 3
		if (PyBytes_AsStringAndSize(obj, &str, &length) != -1)
		{
			v = value_create_buffer((const void *)str, (size_t)length);
		}
#endif
	}
	else if (id == TYPE_ARRAY)
	{
		Py_ssize_t iterator, length = 0;
		struct value_type **array_value;
		Py_ssize_t (*get_size)(PyObject *);
		PyObject *(*get_item)(PyObject *, Py_ssize_t);

		/* Array can be either a tuple or a list, select between them */
		if (PyList_Check(obj))
		{
			get_size = &PyList_Size;
			get_item = &PyList_GetItem;
		}
		else
		{
			get_size = &PyTuple_Size;
			get_item = &PyTuple_GetItem;
		}

		length = get_size(obj);

		v = value_create_array(NULL, (size_t)length);

		array_value = value_to_array(v);

		for (iterator = 0; iterator < length; ++iterator)
		{
			PyObject *element = get_item(obj, iterator);

			/* TODO: Review recursion overflow */
			array_value[iterator] = py_loader_impl_capi_to_value(impl, element, py_loader_impl_capi_to_value_type(impl, element));
		}
	}
	else if (id == TYPE_MAP)
	{
		Py_ssize_t key_iterator, iterator, keys_size, length = 0;
		struct value_type **map_value;
		PyObject *keys;

		keys = PyDict_Keys(obj);
		keys_size = PyList_Size(keys);

		/* TODO: Allow different key types in the future */
		for (iterator = 0; iterator < keys_size; ++iterator)
		{
			PyObject *key = PyList_GetItem(keys, iterator);

#if PY_MAJOR_VERSION == 2
			if (PyString_Check(key))
			{
				++length;
			}
#elif PY_MAJOR_VERSION == 3
			if (PyUnicode_Check(key))
			{
				++length;
			}
#endif
		}

		v = value_create_map(NULL, (size_t)length);

		map_value = value_to_map(v);

		for (iterator = 0, key_iterator = 0; iterator < keys_size; ++iterator)
		{
			const char *key_str = NULL;

			Py_ssize_t key_length = 0;

			PyObject *element, *key;

			struct value_type **array_value;

			key = PyList_GetItem(keys, iterator);

#if PY_MAJOR_VERSION == 2
			if (PyString_Check(key))
			{
				if (PyString_AsStringAndSize(key, &key_str, &key_length) == -1)
				{
					if (PyErr_Occurred() != NULL)
					{
						struct loader_impl_py_type *py_impl = loader_impl_get(impl);

						py_loader_impl_error_print(py_impl);
					}
				}
			}
#elif PY_MAJOR_VERSION == 3
			if (PyUnicode_Check(key))
			{
				key_str = PyUnicode_AsUTF8AndSize(key, &key_length);
			}
#endif

			/* Allow only string keys by the moment */
			if (key_str != NULL)
			{
				element = PyDict_GetItem(obj, key);

				map_value[key_iterator] = value_create_array(NULL, 2);

				array_value = value_to_array(map_value[key_iterator]);

				array_value[0] = value_create_string(key_str, (size_t)key_length);

				/* TODO: Review recursion overflow */
				array_value[1] = py_loader_impl_capi_to_value(impl, element, py_loader_impl_capi_to_value_type(impl, element));

				++key_iterator;
			}
		}
	}
	else if (id == TYPE_PTR)
	{
		const char *name = PyCapsule_GetName(obj);
		void *ptr = PyCapsule_GetPointer(obj, name);

		if (ptr == Py_NonePtr() && name == py_loader_capsule_null_id)
		{
			v = value_create_ptr(NULL);
		}
		else
		{
			v = value_create_ptr(ptr);
		}
	}
	else if (id == TYPE_FUNCTION)
	{
		/* Check if we are passing our own hook to the callback */
		if (py_loader_impl_func_check(obj))
		{
			return py_loader_impl_func_copy(obj);
		}
		else
		{
			struct loader_impl_py_type *py_impl = loader_impl_get(impl);
			size_t args_count = py_loader_impl_discover_callable_args_count(py_impl, obj);
			struct loader_impl_py_function_type *py_func = malloc(sizeof(struct loader_impl_py_function_type));
			struct function_type *f = NULL;

			if (py_func == NULL)
			{
				return NULL;
			}

			Py_IncRef(obj);
			py_func->func = obj;
			py_func->impl = impl;

			f = function_create(NULL, args_count, py_func, &function_py_singleton);

			if (py_loader_impl_discover_func(impl, obj, f) != 0)
			{
				function_destroy(f);

				return NULL;
			}

			return value_create_function(f);
		}
	}
	else if (id == TYPE_NULL)
	{
		v = value_create_null();
	}
	else if (id == TYPE_FUTURE)
	{
		struct loader_impl_py_future_type *py_future = malloc(sizeof(struct loader_impl_py_future_type));

		struct future_type *f;

		if (py_future == NULL)
		{
			return NULL;
		}

		f = future_create(py_future, &future_py_singleton);

		if (f == NULL)
		{
			free(py_future);

			return NULL;
		}

		struct loader_impl_py_type *py_impl = loader_impl_get(impl);

		py_future->impl = impl;
		py_future->py_impl = py_impl;
		py_future->future = obj;

		Py_IncRef(obj);

		v = value_create_future(f);
	}
	else if (id == TYPE_CLASS)
	{
		/* Check if we are passing our own wrapped class */
		if (py_loader_impl_class_check(obj))
		{
			return py_loader_impl_class_copy(obj);
		}

		v = py_loader_impl_class_value(impl, loader_impl_get(impl), obj);
	}
	else if (id == TYPE_OBJECT)
	{
		/* Check if we are passing our own wrapped object */
		if (py_loader_impl_object_check(obj))
		{
			return py_loader_impl_object_copy(obj);
		}

		struct value_type *obj_cls = py_loader_impl_class_value(impl, loader_impl_get(impl), (PyObject *)Py_TYPE(obj));

		if (obj_cls == NULL)
		{
			return NULL;
		}

		struct loader_impl_py_object_type *py_obj = malloc(sizeof(struct loader_impl_py_object_type));

		if (py_obj == NULL)
		{
			value_type_destroy(obj_cls);
			return NULL;
		}

		/* Not using class_new() here because the object is already instantiated in the runtime */
		/* So we must avoid calling it's constructor again */
		struct class_type *c = value_to_class(obj_cls);
		struct object_type *o = object_create(class_name(c), ACCESSOR_TYPE_STATIC, py_obj, &py_object_interface_singleton, c);

		/* The object holds its own reference to the class */
		value_type_destroy(obj_cls);

		if (o == NULL)
		{
			free(py_obj);
			return NULL;
		}

		Py_IncRef(obj);

		py_obj->impl = impl;
		py_obj->obj = obj;

		v = value_create_object(o);
	}
	else if (id == TYPE_EXCEPTION)
	{
		PyObject *tb = PyException_GetTraceback(obj);

		v = py_loader_impl_exception_value(loader_impl_get(impl), (PyObject *)Py_TYPE(obj), obj, tb ? tb : Py_NonePtr());

		Py_DecRef(tb);
	}
	else
	{
		/* Return the value as opaque pointer */
		v = value_create_ptr(obj);

		/* Create reference to the value so it does not get garbage collected */
		Py_IncRef(obj);

		/* Set up finalizer in order to free the value */
		value_finalizer(v, &py_loader_impl_value_ptr_finalize, impl);

		log_write("metacall", LOG_LEVEL_WARNING, "Unrecognized Python Type: %s", Py_TYPE(obj)->tp_name);
	}

	return v;
}

static PyObject *py_loader_impl_make_exception(PyObject *exc_type, const char *message)
{
	PyObject *args = PyTuple_New(1);

	if (args == NULL)
	{
		return NULL;
	}

#if PY_MAJOR_VERSION == 2
	PyObject *msg = PyString_FromString(message != NULL ? message : "");
#elif PY_MAJOR_VERSION == 3
	PyObject *msg = PyUnicode_FromString(message != NULL ? message : "");
#endif

	if (msg == NULL)
	{
		Py_DecRef(args);
		return NULL;
	}

	PyTuple_SET_ITEM(args, 0, msg);

	PyObject *exc_instance = PyObject_CallObject(exc_type, args);
	Py_DecRef(args);

	return exc_instance;
}

static PyObject *py_loader_impl_fetch_exception(void)
{
	if (PyErr_Occurred() != NULL)
	{
		PyObject *err_type = NULL, *err_value = NULL, *err_tb = NULL;

		PyErr_Fetch(&err_type, &err_value, &err_tb);
		PyErr_NormalizeException(&err_type, &err_value, &err_tb);

		Py_DecRef(err_type);
		Py_DecRef(err_tb);

		return err_value;
	}

	PyObject *exc = py_loader_impl_make_exception(PyExc_ExceptionPtr(), "Failed to convert MetaCall value to Python object");

	if (exc == NULL && PyErr_Occurred() != NULL)
	{
		PyErr_Clear();
	}

	return exc;
}

void py_loader_impl_exception_raise(PyObject *exc)
{
	if (exc == NULL)
	{
		PyErr_SetString(PyExc_ExceptionPtr(), "Failed to convert MetaCall value to Python object");
		return;
	}

	if (PyExceptionInstance_Check(exc))
	{
		PyErr_SetObject((PyObject *)Py_TYPE(exc), exc);
	}
	else
	{
		PyErr_SetObject(PyExc_ExceptionPtr(), exc);
	}

	Py_DecRef(exc);
}

void py_loader_impl_exception_log(PyObject *exc)
{
	if (exc == NULL)
	{
		log_write("metacall", LOG_LEVEL_ERROR, "Python conversion error: Failed to convert MetaCall value to Python object");
		return;
	}

	const char *type_str = Py_TYPE(exc)->tp_name;
	PyObject *value_str_obj = PyObject_Str(exc);
	const char *value_str = NULL;

	if (value_str_obj != NULL)
	{
#if PY_MAJOR_VERSION == 2
		value_str = PyString_AsString(value_str_obj);
#elif PY_MAJOR_VERSION == 3
		value_str = PyUnicode_AsUTF8(value_str_obj);
#endif
	}

	log_write("metacall", LOG_LEVEL_ERROR, "Python %s: %s",
		type_str ? type_str : "Exception",
		value_str ? value_str : "");

	if (PyErr_Occurred() != NULL)
	{
		PyErr_Clear();
	}

	Py_DecRef(value_str_obj);
	Py_DecRef(exc);
}

static struct value_type *py_loader_impl_throwable_from_exception(struct loader_impl_py_type *py_impl, PyObject *exc)
{
	struct value_type *v = NULL;

	if (exc != NULL && PyExceptionInstance_Check(exc))
	{
		v = py_loader_impl_exception_value(py_impl, (PyObject *)Py_TYPE(exc), exc, Py_NonePtr());
	}
	else
	{
		struct exception_type *ex = exception_create_const("Failed to convert MetaCall value to Python object", "Exception", 0, "Traceback not available");
		v = value_create_exception(ex);
	}

	Py_DecRef(exc);

	if (PyErr_Occurred() != NULL)
	{
		PyErr_Clear();
	}

	if (v == NULL)
	{
		return NULL;
	}

	struct throwable_type *th = throwable_create(v);

	return value_create_throwable(th);
}

int py_loader_impl_value_to_capi(struct loader_impl_type *impl, type_id id, struct value_type *v, PyObject **out)
{
	PyObject *result = NULL;

	*out = NULL;

	if (id == TYPE_BOOL)
	{
		boolean b = value_to_bool(v);

		long l = (b == 0) ? 0L : 1L;

		result = PyBool_FromLong(l);
	}
	else if (id == TYPE_CHAR)
	{
		char s = value_to_char(v);
		long l = (long)s;

		result = PyLong_FromLong(l);
	}
	else if (id == TYPE_SHORT)
	{
		short s = value_to_short(v);
		long l = (long)s;

		result = PyLong_FromLong(l);
	}
	else if (id == TYPE_INT)
	{
		int i = value_to_int(v);

#if PY_MAJOR_VERSION == 2
		result = PyInt_FromLong(i);
#elif PY_MAJOR_VERSION == 3
		long l = (long)i;

		result = PyLong_FromLong(l);
#endif
	}
	else if (id == TYPE_LONG)
	{
		long l = value_to_long(v);

		result = PyLong_FromLong(l);
	}
	else if (id == TYPE_FLOAT)
	{
		float f = value_to_float(v);

		result = PyFloat_FromDouble((double)f);
	}
	else if (id == TYPE_DOUBLE)
	{
		double d = value_to_double(v);

		result = PyFloat_FromDouble(d);
	}
	else if (id == TYPE_STRING)
	{
		const char *str = value_to_string(v);

		if (str != NULL)
		{
#if PY_MAJOR_VERSION == 2
			result = PyString_FromString(str);
#elif PY_MAJOR_VERSION == 3
			result = PyUnicode_FromString(str);
#endif
		}
	}
	else if (id == TYPE_BUFFER)
	{
		/* This forces that you wont never be able to pass a buffer as a pointer to metacall without be wrapped into a value type */
		/* If a pointer is passed this will produce a garbage read from outside of the memory range of the parameter */
		size_t size = value_type_size(v);

		const char *buffer = value_to_buffer(v);

#if PY_MAJOR_VERSION == 2
		/* TODO */
#elif PY_MAJOR_VERSION == 3
		result = PyBytes_FromStringAndSize(buffer, (Py_ssize_t)size);
#endif
	}
	else if (id == TYPE_ARRAY)
	{
		struct value_type **array_value = value_to_array(v);

		Py_ssize_t iterator, array_size = (Py_ssize_t)value_type_count(v);

		PyObject *list = PyList_New(array_size);

		if (list != NULL)
		{
			for (iterator = 0; iterator < array_size; ++iterator)
			{
				PyObject *item = NULL;
				struct value_type *elem = (struct value_type *)array_value[iterator];

				if (py_loader_impl_value_to_capi(impl, value_type_id(elem), elem, &item) != 0)
				{
					Py_DecRef(list);
					*out = item;
					return 1;
				}

				if (PyList_SetItem(list, iterator, item) != 0)
				{
					/* PyList_SetItem steals item even on error; fetch PyErr before Py_DecRef */
					*out = py_loader_impl_fetch_exception();
					Py_DecRef(list);
					return 1;
				}
			}
		}

		result = list;
	}
	else if (id == TYPE_MAP)
	{
		struct value_type **map_value = value_to_map(v);

		Py_ssize_t iterator, map_size = (Py_ssize_t)value_type_count(v);

		PyObject *dict = PyDict_New();

		if (dict != NULL)
		{
			for (iterator = 0; iterator < map_size; ++iterator)
			{
				struct value_type **pair_value = value_to_array(map_value[iterator]);
				struct value_type *k_val = (struct value_type *)pair_value[0];
				struct value_type *v_val = (struct value_type *)pair_value[1];
				PyObject *key = NULL;
				PyObject *item = NULL;

				if (py_loader_impl_value_to_capi(impl, value_type_id(k_val), k_val, &key) != 0)
				{
					Py_DecRef(dict);
					*out = key;
					return 1;
				}

				if (py_loader_impl_value_to_capi(impl, value_type_id(v_val), v_val, &item) != 0)
				{
					Py_DecRef(key);
					Py_DecRef(dict);
					*out = item;
					return 1;
				}

				int set_res = PyDict_SetItem(dict, key, item);

				if (set_res != 0)
				{
					/* Fetch PyErr before decrefing key/item/dict */
					*out = py_loader_impl_fetch_exception();
					Py_DecRef(key);
					Py_DecRef(item);
					Py_DecRef(dict);
					return 1;
				}

				/* PyDict_SetItem does not steal the references */
				Py_DecRef(key);
				Py_DecRef(item);
			}
		}

		result = dict;
	}
	else if (id == TYPE_PTR)
	{
		void *ptr = value_to_ptr(v);

		if (ptr == NULL)
		{
			result = py_loader_impl_capsule_new_null();
		}
		else
		{
			result = PyCapsule_New(ptr, NULL, NULL);
		}
	}
	else if (id == TYPE_FUTURE)
	{
		/* TODO */
		log_write("metacall", LOG_LEVEL_ERROR, "TODO: Python future not implemented yet for arguments");
		result = Py_ReturnNone();
	}
	else if (id == TYPE_FUNCTION)
	{
		result = py_loader_impl_func_new(impl, loader_impl_get(impl), v);
	}
	else if (id == TYPE_NULL)
	{
		result = Py_ReturnNone();
	}
	else if (id == TYPE_CLASS)
	{
		struct class_type *cls = value_to_class(v);

		/* If the class comes from this loader, unwrap it and return the original Python class */
		if (class_interface_get(cls) == py_class_interface_singleton())
		{
			struct loader_impl_py_class_type *py_cls = (struct loader_impl_py_class_type *)class_impl_get(cls);

			if (py_cls != NULL && py_cls->cls != NULL)
			{
				Py_IncRef(py_cls->cls);
				result = py_cls->cls;
			}
		}

		if (result == NULL)
		{
			result = py_loader_impl_class_new(impl, v);
		}
	}
	else if (id == TYPE_OBJECT)
	{
		struct object_type *obj = value_to_object(v);

		/* If the object comes from this loader, unwrap it and return the original Python object */
		if (object_interface_get(obj) == py_object_interface_singleton())
		{
			struct loader_impl_py_object_type *py_obj = (struct loader_impl_py_object_type *)object_impl_get(obj);

			if (py_obj != NULL && py_obj->obj != NULL)
			{
				Py_IncRef(py_obj->obj);
				result = py_obj->obj;
			}
		}

		if (result == NULL)
		{
			result = py_loader_impl_object_new(impl, v);
		}
	}
	else if (id == TYPE_EXCEPTION)
	{
		/* Build a Python Exception instance from the metacall exception, so
		 * the caller receives a usable Python object instead of NULL.
		 * Mirrors node_loader_impl.cpp */
		struct exception_type *ex = value_to_exception(v);
		const char *message = exception_message(ex);

		result = py_loader_impl_make_exception(PyExc_ExceptionPtr(), message);
	}
	else if (id == TYPE_THROWABLE)
	{
		/* Unwrap the throwable and convert the inner value, mirroring the
		 * node_loader behaviour at node_loader_impl.cpp */
		struct throwable_type *th = value_to_throwable(v);
		struct value_type *inner = throwable_value(th);

		if (inner == NULL)
		{
			*out = py_loader_impl_make_exception(PyExc_TypeErrorPtr(), "Invalid null inner value in throwable");

			if (*out == NULL && PyErr_Occurred() != NULL)
			{
				PyErr_Clear();
			}

			return 1;
		}

		return py_loader_impl_value_to_capi(impl, value_type_id(inner), inner, out);
	}
	else if (id == TYPE_TYPE)
	{
		/* TODO: Implement types in Python, meanwhile return an exception instance with error status */
		*out = py_loader_impl_make_exception(PyExc_TypeErrorPtr(), "Python Loader type is not implemented");

		if (*out == NULL && PyErr_Occurred() != NULL)
		{
			PyErr_Clear();
		}

		return 1;
	}
	else if (id == TYPE_TEMPLATE)
	{
		/* TODO: Implement templates in Python, meanwhile return an exception instance with error status */
		*out = py_loader_impl_make_exception(PyExc_TypeErrorPtr(), "Python Loader template is not implemented");

		if (*out == NULL && PyErr_Occurred() != NULL)
		{
			PyErr_Clear();
		}

		return 1;
	}
	else
	{
		char error_msg[64];

		snprintf(error_msg, sizeof(error_msg), "Unrecognized value type: %d", (int)id);
		log_write("metacall", LOG_LEVEL_ERROR, "%s", error_msg);

		*out = py_loader_impl_make_exception(PyExc_TypeErrorPtr(), error_msg);

		if (*out == NULL && PyErr_Occurred() != NULL)
		{
			PyErr_Clear();
		}

		return 1;
	}

	if (result != NULL)
	{
		if (PyErr_Occurred() != NULL)
		{
			*out = py_loader_impl_fetch_exception();
			Py_DecRef(result);
			return 1;
		}

		*out = result;
		return 0;
	}

	*out = py_loader_impl_fetch_exception();

	return 1;
}

PyObject *py_task_callback_handler_impl(PyObject *self, PyObject *py_future)
{
	py_loader_thread_acquire();

	/* self will always be NULL */
	(void)self;

	PyObject *capsule = PyObject_GetAttrString(py_future, "__metacall_capsule");

	if (capsule == NULL)
	{
		py_loader_thread_release();
		log_write("metacall", LOG_LEVEL_ERROR, "Invalid python capsule in task_callback_handler");
		return Py_ReturnNone();
	}

	struct loader_impl_py_await_invoke_callback_state_type *callback_state = PyCapsule_GetPointer(capsule, NULL);
	Py_DecRef(capsule);

	/* py_future should never raise InvalidStateError exception here */
	/* because this is a callback set in Future.add_done_callback */

	PyObject *result_str = PyUnicode_FromString("result");
	PyObject *result = PyObject_CallMethodObjArgs(py_future, result_str, NULL);
	Py_DecRef(result_str);

	struct value_type *v = NULL, *ret = NULL;

	if (result != NULL)
	{
		type_id id = py_loader_impl_capi_to_value_type(callback_state->impl, result);
		v = py_loader_impl_capi_to_value(callback_state->impl, result, id);

		Py_DecRef(result);

		py_loader_thread_release();
		ret = callback_state->resolve_callback(v, callback_state->context);
		py_loader_thread_acquire();
	}
	else
	{
		if (PyErr_Occurred() != NULL)
		{
			PyObject *error_type, *error_value, *error_traceback;

			PyErr_Fetch(&error_type, &error_value, &error_traceback);

			PyObject *args = PyObject_GetAttrString(error_value, "args");

			/* Retrieve the contents of the exception (TODO: Pass the exception directly as value when we support the exception type?) */
			if (args != NULL && PyTuple_Check(args) && PyTuple_Size(args) > 0)
			{
				PyObject *val = PyTuple_GetItem(args, 0);
				type_id id = py_loader_impl_capi_to_value_type(callback_state->impl, val);
				v = py_loader_impl_capi_to_value(callback_state->impl, val, id);
			}

			Py_DecRef(args);

			PyErr_Clear();
		}

		if (v == NULL)
		{
			v = value_create_null();
		}

		py_loader_thread_release();
		ret = callback_state->reject_callback(v, callback_state->context);
		py_loader_thread_acquire();
	}

	struct loader_impl_type *impl = callback_state->impl;

	Py_DecRef(callback_state->coroutine);

	py_loader_thread_release();

	value_type_destroy(v);
	value_type_destroy(callback_state->func_val);
	free(callback_state);

	if (ret == NULL)
	{
		return Py_ReturnNone();
	}
	else
	{
		PyObject *py_result = NULL;

		py_loader_thread_acquire();

		int status = py_loader_impl_value_to_capi(impl, value_type_id(ret), ret, &py_result);

		py_loader_thread_release();

		/* The value returned by the callback is owned by the loader, it has been copied into py_result */
		value_type_destroy(ret);

		if (status != 0)
		{
			py_loader_thread_acquire();
			py_loader_impl_exception_raise(py_result);
			py_loader_thread_release();
			return NULL;
		}

		return py_result;
	}
}

struct value_type *function_py_interface_invoke(struct function_type *func, function_impl impl, struct value_type *args[], size_t args_size)
{
	struct loader_impl_py_function_type *py_func = (struct loader_impl_py_function_type *)impl;
	struct signature_type *s = function_signature(func);
	const size_t signature_args_size = signature_count(s);
	struct type_type *ret_type = signature_get_return(s);
	struct loader_impl_py_type *py_impl = loader_impl_get(py_func->impl);
	struct value_type *v = NULL;

	py_loader_thread_acquire();

	/* Possibly a recursive call */
	if (Py_EnterRecursiveCall(" while executing a function in Python Loader") != 0)
	{
		goto finalize;
	}

	PyObject *tuple_args = PyTuple_New(args_size);

	if (tuple_args == NULL)
	{
		Py_LeaveRecursiveCall();

		if (PyErr_Occurred() != NULL)
		{
			v = py_loader_impl_throwable_value(py_impl);
		}

		goto finalize;
	}

	/* Allocate dynamically more space for values in case of variable arguments */
	bool is_var_args = args_size > signature_args_size || py_func->values == NULL;
	PyObject **values = is_var_args ? malloc(sizeof(PyObject *) * args_size) : py_func->values;

	if (is_var_args && values == NULL && args_size > 0)
	{
		Py_LeaveRecursiveCall();
		Py_DecRef(tuple_args);
		goto finalize;
	}

	for (size_t args_count = 0; args_count < args_size; ++args_count)
	{
		struct type_type *t = args_count < signature_args_size ? signature_get_type(s, args_count) : NULL;
		type_id id = t == NULL ? value_type_id((struct value_type *)args[args_count]) : type_index(t);
		PyObject *arg = NULL;

		if (py_loader_impl_value_to_capi(py_func->impl, id, args[args_count], &arg) != 0)
		{
			Py_LeaveRecursiveCall();
			v = py_loader_impl_throwable_from_exception(py_impl, arg);
			Py_DecRef(tuple_args);

			if (is_var_args)
			{
				free(values);
			}

			goto finalize;
		}

		values[args_count] = arg;
		PyTuple_SET_ITEM(tuple_args, args_count, arg);
	}

	PyObject *result = PyObject_CallObject(py_func->func, tuple_args);

	/* End of recursive call */
	Py_LeaveRecursiveCall();

	if (PyErr_Occurred() != NULL)
	{
		v = py_loader_impl_throwable_value(py_impl);

		if (v == NULL)
		{
			log_write("metacall", LOG_LEVEL_ERROR, "Fatal error when trying to fetch an exeption");
		}
	}

	Py_DecRef(tuple_args);

	if (is_var_args)
	{
		free(values);
	}

	if (result == NULL || v != NULL)
	{
		goto finalize;
	}

	type_id id = ret_type == NULL ? py_loader_impl_capi_to_value_type(py_func->impl, result) : type_index(ret_type);
	v = py_loader_impl_capi_to_value(py_func->impl, result, id);

	Py_DecRef(result);
finalize:
	py_loader_thread_release();
	return v;
}

struct value_type *function_py_interface_await(struct function_type *func, function_impl impl, struct value_type *args[], size_t size, function_resolve_callback resolve_callback, function_reject_callback reject_callback, void *context)
{
	struct loader_impl_py_function_type *py_func = (struct loader_impl_py_function_type *)impl;
	struct signature_type *s = function_signature(func);
	const size_t args_size = size;
	const size_t signature_args_size = signature_count(s);
	struct type_type *ret_type = signature_get_return(s);
	PyObject *pyfuture = NULL;
	size_t args_count;
	struct loader_impl_py_type *py_impl = loader_impl_get(py_func->impl);
	PyObject *tuple_args = NULL;

	py_loader_thread_acquire();

	/* Allocate dynamically more space for values in case of variable arguments */
	PyObject **values = args_size > signature_args_size ? malloc(sizeof(PyObject *) * args_size) : py_func->values;

	if (args_size > signature_args_size && values == NULL)
	{
		goto error;
	}

	tuple_args = PyTuple_New(args_size);

	if (tuple_args == NULL)
	{
		goto error;
	}

	for (args_count = 0; args_count < args_size; ++args_count)
	{
		struct type_type *t = args_count < signature_args_size ? signature_get_type(s, args_count) : NULL;

		type_id id = TYPE_INVALID;

		if (t == NULL)
		{
			id = value_type_id((struct value_type *)args[args_count]);
		}
		else
		{
			id = type_index(t);
		}

		PyObject *arg = NULL;

		if (py_loader_impl_value_to_capi(py_func->impl, id, args[args_count], &arg) != 0)
		{
			py_loader_impl_exception_log(arg);
			goto error;
		}

		values[args_count] = arg;
		PyTuple_SetItem(tuple_args, args_count, arg);
	}

	PyObject *coroutine = PyObject_CallObject(py_func->func, tuple_args);

	if (coroutine == NULL || PyErr_Occurred() != NULL)
	{
		Py_DecRef(coroutine);
		goto error;
	}

	/* Send coroutine to the asyncio thread */
	PyObject *args_tuple = PyTuple_New(4); /* loop, coro, callback, capsule */

	if (args_tuple == NULL)
	{
		Py_DecRef(coroutine);
		goto error;
	}

	/* Use this capsule to handle the callback pointers to the python task callback */
	struct loader_impl_py_await_invoke_callback_state_type *callback_state = malloc(sizeof(struct loader_impl_py_await_invoke_callback_state_type));

	if (callback_state == NULL)
	{
		Py_DecRef(coroutine);
		Py_DecRef(args_tuple);
		goto error;
	}

	callback_state->resolve_callback = resolve_callback;
	callback_state->reject_callback = reject_callback;
	callback_state->impl = py_func->impl;
	callback_state->context = context;
	callback_state->coroutine = coroutine;

	PyObject *callback_status = PyCapsule_New(callback_state, NULL, NULL);

	if (callback_status == NULL)
	{
		Py_DecRef(coroutine);
		Py_DecRef(args_tuple);
		free(callback_state);
		goto error;
	}

	/* Create a reference to the function so we avoid to delete it when destroying the event loop */
	callback_state->func_val = value_create_function(func);

	Py_IncRef(py_impl->asyncio_loop);
	Py_IncRef(coroutine);
	Py_IncRef(py_impl->py_task_callback_handler);

	/* The tuple steals the only reference of callback_status, then the task keeps it alive */
	PyTuple_SetItem(args_tuple, 0, py_impl->asyncio_loop);
	PyTuple_SetItem(args_tuple, 1, coroutine);
	PyTuple_SetItem(args_tuple, 2, py_impl->py_task_callback_handler);
	PyTuple_SetItem(args_tuple, 3, callback_status);

	pyfuture = PyObject_Call(py_impl->thread_background_send, args_tuple, NULL);
	Py_DecRef(args_tuple);

	/* Variable arguments */
	if (args_size > signature_args_size)
	{
		free(values);
		values = NULL;
	}

	if (pyfuture != NULL)
	{
		struct value_type *v = NULL;

		type_id id = TYPE_INVALID;

		if (ret_type == NULL)
		{
			id = py_loader_impl_capi_to_value_type(py_func->impl, pyfuture);
		}
		else
		{
			id = type_index(ret_type);
		}

		v = py_loader_impl_capi_to_value(py_func->impl, pyfuture, id);

		Py_DecRef(pyfuture);
		Py_DecRef(tuple_args);

		py_loader_thread_release();

		return v;
	}

error:
	if (PyErr_Occurred() != NULL)
	{
		py_loader_impl_error_print(py_impl);
	}

	if (args_size > signature_args_size && values != NULL)
	{
		free(values);
	}

	Py_DecRef(pyfuture);
	Py_DecRef(tuple_args);

	py_loader_thread_release();

	return NULL;
}

void function_py_interface_destroy(struct function_type *func, function_impl impl)
{
	struct loader_impl_py_function_type *py_func = (struct loader_impl_py_function_type *)impl;

	if (py_func != NULL)
	{
		if (py_func->values != NULL)
		{
			(void)func;
			free(py_func->values);
		}

		if (loader_is_destroyed(py_func->impl) != 0)
		{
			py_loader_thread_delayed_destroy(py_func->func);
		}

		free(py_func);
	}
}

struct function_interface_type *function_py_singleton(void)
{
	static struct function_interface_type py_function_interface = {
		&function_py_interface_create,
		&function_py_interface_invoke,
		&function_py_interface_await,
		&function_py_interface_destroy
	};

	return &py_function_interface;
}

int py_loader_impl_get_builtin_type(struct loader_impl_type *impl, struct loader_impl_py_type *py_impl, type_id id, const char *name)
{
	PyObject *builtin = PyObject_GetAttrString(py_impl->builtins_module, name);

	if (builtin == NULL)
	{
		goto error_get_builtin;
	}

	struct type_type *builtin_type = type_create(id, name, builtin, &type_py_singleton);

	if (builtin_type == NULL)
	{
		goto error_create_type;
	}

	if (loader_impl_type_define(impl, type_name(builtin_type), builtin_type) != 0)
	{
		type_destroy(builtin_type);
		return 1;
	}

	return 0;

error_create_type:
	Py_DecRef(builtin);
error_get_builtin:
	return 1;
}

int py_loader_impl_import_module(struct loader_impl_py_type *py_impl, PyObject **module, const char *name)
{
	*module = PyImport_ImportModule(name);

	if (*module == NULL)
	{
		py_loader_impl_error_print(py_impl);
		return 1;
	}

	return 0;
}

int py_loader_impl_initialize_inspect_types(struct loader_impl_type *impl, struct loader_impl_py_type *py_impl)
{
	if (py_loader_impl_import_module(py_impl, &py_impl->builtins_module, "builtins") != 0)
	{
		goto error_import_module;
	}

	/* TODO: move this to loader_impl */

	static struct
	{
		type_id id;
		const char *name;
	} type_id_name_pair[] = {
		{ TYPE_BOOL, "bool" },
		{ TYPE_LONG, "int" },

#if PY_MAJOR_VERSION == 2
		{ TYPE_LONG, "long" },
#endif

		{ TYPE_DOUBLE, "float" },

		{ TYPE_STRING, "str" },
		{ TYPE_BUFFER, "bytes" },
		{ TYPE_ARRAY, "list" },
		{ TYPE_ARRAY, "tuple" },
		{ TYPE_MAP, "dict" }
	};

	size_t size = sizeof(type_id_name_pair) / sizeof(type_id_name_pair[0]);

	for (size_t index = 0; index < size; ++index)
	{
		if (py_loader_impl_get_builtin_type(impl, py_impl,
				type_id_name_pair[index].id,
				type_id_name_pair[index].name) != 0)
		{
			if (PyErr_Occurred() != NULL)
			{
				py_loader_impl_error_print(py_impl);
			}

			goto error_get_builtin_type;
		}
	}

	return 0;

error_get_builtin_type:
	Py_DecRef(py_impl->builtins_module);
error_import_module:
	return 1;
}

int py_loader_impl_initialize_inspect(struct loader_impl_type *impl, struct loader_impl_py_type *py_impl)
{
	if (py_loader_impl_import_module(py_impl, &py_impl->inspect_module, "inspect") != 0)
	{
		goto error_import_module;
	}

	py_impl->inspect_signature = PyObject_GetAttrString(py_impl->inspect_module, "signature");

	if (py_impl->inspect_signature == NULL)
	{
		goto error_inspect_signature;
	}

	py_impl->inspect_getattr_static = PyObject_GetAttrString(py_impl->inspect_module, "getattr_static");

	if (py_impl->inspect_getattr_static == NULL)
	{
		goto error_inspect_getattr_static;
	}

	py_impl->inspect_getfullargspec = PyObject_GetAttrString(py_impl->inspect_module, "getfullargspec");

	if (py_impl->inspect_getfullargspec == NULL)
	{
		goto error_inspect_getfullargspec;
	}

	py_impl->inspect_ismethod = PyObject_GetAttrString(py_impl->inspect_module, "ismethod");

	if (py_impl->inspect_ismethod == NULL)
	{
		goto error_inspect_ismethod;
	}

	py_impl->inspect_isclass = PyObject_GetAttrString(py_impl->inspect_module, "isclass");

	if (py_impl->inspect_isclass == NULL)
	{
		goto error_inspect_isclass;
	}

	if (PyCallable_Check(py_impl->inspect_signature) && py_loader_impl_initialize_inspect_types(impl, py_impl) == 0)
	{
		return 0;
	}

	Py_DecRef(py_impl->inspect_isclass);
error_inspect_isclass:
	Py_DecRef(py_impl->inspect_ismethod);
error_inspect_ismethod:
	Py_DecRef(py_impl->inspect_getfullargspec);
error_inspect_getfullargspec:
	Py_DecRef(py_impl->inspect_getattr_static);
error_inspect_getattr_static:
	Py_DecRef(py_impl->inspect_signature);
error_inspect_signature:
	Py_DecRef(py_impl->inspect_module);
error_import_module:
	return 1;
}

static void *py_loader_impl_asyncio_thread_worker(void *data)
{
	struct loader_impl_py_type *py_impl = (struct loader_impl_py_type *)data;

	py_loader_thread_acquire();

	PyObject *args_tuple = PyTuple_New(1);
	Py_IncRef(py_impl->asyncio_loop);
	PyTuple_SetItem(args_tuple, 0, py_impl->asyncio_loop);

	PyObject *result = PyObject_Call(py_impl->thread_background_run, args_tuple, NULL);

	Py_DecRef(args_tuple);

	if (result == NULL)
	{
		log_write("metacall", LOG_LEVEL_ERROR, "Error produced while running the asyncio thread");
		py_loader_impl_error_print(py_impl);
	}
	else
	{
		Py_DecRef(result);
	}

	py_loader_thread_release();

	return NULL;
}

int py_loader_impl_initialize_asyncio_module(struct loader_impl_py_type *py_impl, const int host)
{
	PyObject *module_name = PyUnicode_DecodeFSDefault("asyncio");
	py_impl->asyncio_module = PyImport_Import(module_name);

	Py_DecRef(module_name);

	if (PyErr_Occurred() != NULL)
	{
		py_loader_impl_error_print(py_impl);
		return 1;
	}

	if (py_impl->asyncio_module == NULL)
	{
		log_write("metacall", LOG_LEVEL_ERROR, "Error getting asyncio module or threading module not loaded");
		return 2;
	}

	py_impl->asyncio_iscoroutinefunction = PyObject_GetAttrString(py_impl->asyncio_module, "iscoroutinefunction");

	if (py_impl->asyncio_iscoroutinefunction == NULL || !PyCallable_Check(py_impl->asyncio_iscoroutinefunction))
	{
		log_write("metacall", LOG_LEVEL_ERROR, "Error getting asyncio.iscoroutinefunction(func)");
		goto error_after_asyncio_module;
	}

	py_impl->asyncio_get_running_loop = PyObject_GetAttrString(py_impl->asyncio_module, "get_running_loop");

	if (py_impl->asyncio_get_running_loop == NULL || !PyCallable_Check(py_impl->asyncio_get_running_loop))
	{
		log_write("metacall", LOG_LEVEL_ERROR, "Error getting asyncio.get_running_loop()");
		goto error_after_asyncio_iscoroutinefunction;
	}

	/* Wrap the C callback around a PyObject so that the interpreter knows how to call back as if it was python code */
	static PyMethodDef py_task_callback_handler_def = {
		"metacall_task_callback_handler",
		py_task_callback_handler_impl,
		METH_O,
		"MetaCall async invoke callback"
	};

	py_impl->py_task_callback_handler = PyCFunction_NewEx(&py_task_callback_handler_def, NULL, NULL);

	if (py_impl->py_task_callback_handler == NULL)
	{
		log_write("metacall", LOG_LEVEL_ERROR, "Error produced while creating the task callback handler for asyncio");
		goto error_after_asyncio_get_running_loop;
	}

	/* Start the asyncio thread */
	{
		PyObject *args_tuple = PyTuple_New(0);
		py_impl->asyncio_loop = PyObject_Call(py_impl->thread_background_start, args_tuple, NULL);
		Py_DecRef(args_tuple);
	}

	if (py_impl->asyncio_loop == NULL)
	{
		log_write("metacall", LOG_LEVEL_ERROR, "Error produced while starting the asyncio thread");
		goto error_after_py_task_callback_handler;
	}

	if (threading_thread_create(&py_impl->asyncio_thread, &py_loader_impl_asyncio_thread_worker, (void *)py_impl) != 0)
	{
		log_write("metacall", LOG_LEVEL_ERROR, "Error produced while creating the native asyncio thread");
		goto error_after_asyncio_loop;
	}

	/* When running in host, we must register a thread atexit for finalizing the background threads
	before Python_AtExit, just before when all threads are join (except by daemon threads) */
	if (host == 1)
	{
		PyObject *args_tuple = PyTuple_New(1);
		Py_IncRef(py_impl->asyncio_loop);
		PyTuple_SetItem(args_tuple, 0, py_impl->asyncio_loop);
		PyObject_Call(py_impl->thread_background_register_atexit, args_tuple, NULL);
		Py_DecRef(args_tuple);
	}

	return 0;

error_after_asyncio_loop:
	Py_DecRef(py_impl->asyncio_loop);
error_after_py_task_callback_handler:
	Py_DecRef(py_impl->py_task_callback_handler);
error_after_asyncio_get_running_loop:
	Py_DecRef(py_impl->asyncio_get_running_loop);
error_after_asyncio_iscoroutinefunction:
	Py_DecRef(py_impl->asyncio_iscoroutinefunction);
error_after_asyncio_module:
	Py_DecRef(py_impl->asyncio_module);

	return 1;
}

int py_loader_impl_initialize_traceback(struct loader_impl_type *impl, struct loader_impl_py_type *py_impl)
{
	(void)impl;

	if (py_loader_impl_import_module(py_impl, &py_impl->traceback_module, "traceback") != 0)
	{
		goto error_import_module;
	}

	py_impl->traceback_format_exception = PyObject_GetAttrString(py_impl->traceback_module, "format_exception");

	if (py_impl->traceback_format_exception == NULL)
	{
		goto error_format_exception;
	}

	if (PyCallable_Check(py_impl->traceback_format_exception))
	{
		return 0;
	}

	Py_DecRef(py_impl->traceback_format_exception);
error_format_exception:
	Py_DecRef(py_impl->traceback_module);
error_import_module:
	return 1;
}

#if DEBUG_ENABLED && DEBUG_PRINT_ENABLED
int py_loader_impl_initialize_gc(struct loader_impl_py_type *py_impl)
{
	PyObject *flags;

	if (py_loader_impl_import_module(py_impl, &py_impl->gc_module, "gc") != 0)
	{
		goto error_import_module;
	}

	py_impl->gc_set_debug = PyObject_GetAttrString(py_impl->gc_module, "set_debug");

	if (py_impl->gc_set_debug == NULL)
	{
		goto error_set_debug;
	}

	if (!PyCallable_Check(py_impl->gc_set_debug))
	{
		goto error_callable_check;
	}

	py_impl->gc_debug_leak = PyDict_GetItemString(PyModule_GetDict(py_impl->gc_module), "DEBUG_LEAK");

	if (py_impl->gc_debug_leak == NULL)
	{
		goto error_callable_check;
	}

	Py_IncRef(py_impl->gc_debug_leak);

	py_impl->gc_debug_stats = PyDict_GetItemString(PyModule_GetDict(py_impl->gc_module), "DEBUG_STATS");

	if (py_impl->gc_debug_stats == NULL)
	{
		goto error_debug_leak;
	}

	Py_IncRef(py_impl->gc_debug_stats);

	flags = PyNumber_Or(py_impl->gc_debug_leak, py_impl->gc_debug_stats);

	if (flags == NULL)
	{
		goto error_debug_stats;
	}

	PyObject_CallFunctionObjArgs(py_impl->gc_set_debug, flags, NULL);

	Py_DecRef(flags);

	if (PyErr_Occurred() != NULL)
	{
		goto error_call_set_debug;
	}

	return 0;

error_call_set_debug:
	py_loader_impl_error_print(py_impl);
error_debug_stats:
	Py_DecRef(py_impl->gc_debug_stats);
error_debug_leak:
	Py_DecRef(py_impl->gc_debug_leak);
error_callable_check:
	Py_DecRef(py_impl->gc_set_debug);
error_set_debug:
	Py_DecRef(py_impl->gc_module);
error_import_module:
	return 1;
}
#endif

int py_loader_impl_initialize_import(struct loader_impl_py_type *py_impl)
{
	static const char import_module_str[] =
#if PY_MAJOR_VERSION == 3 && PY_MINOR_VERSION >= 5
		"import sys\n"
		"import importlib.util\n"
		"import importlib\n"
		"from pathlib import Path\n"
		"\n"
		"def load_from_spec(module_name, spec):\n"
		"	m = importlib.util.module_from_spec(spec)\n"
		"	spec.loader.exec_module(m)\n"
		"	sys.modules[module_name] = m\n"
		"	return m\n"
		"\n"
		"def load_from_path(module_name, path = None):\n"
		"	search_location = None\n"
		"	try:\n"
		"		if path == None:\n"
		"			if module_name in sys.modules:\n"
		"				return sys.modules[module_name]\n"
		"			else:\n"
		"				spec = importlib.util.find_spec(module_name)\n"
		"				if spec is None:\n"
		"					return FileNotFoundError('Module ' + module_name + ' could not be found')\n"
		"				return load_from_spec(module_name, spec)\n"
		"		else:\n"
		"			current_search_location = str(Path(path).parent.absolute())\n"
		"			if not current_search_location in sys.path:\n"
		"				search_location = current_search_location\n"
		"				sys.path.insert(0, current_search_location)\n"
		"			spec = importlib.util.spec_from_file_location(module_name, path, submodule_search_locations=[current_search_location])\n"
		"			if spec is None:\n"
		"				if search_location is not None:\n"
		"					sys.path.pop(0)\n"
		"				return FileNotFoundError('File ' + path + ' could not be found')\n"
		"			module = load_from_spec(module_name, spec)\n"
		"			if search_location is not None:\n"
		"				sys.path.pop(0)\n"
		"			return module\n"
		"	except FileNotFoundError as e:\n"
		"		if search_location is not None:\n"
		"			sys.path.pop(0)\n"
		"		return e\n"
		"	except Exception as e:\n"
		"		import traceback\n"
		"		print(traceback.format_exc())\n"
		"		if search_location is not None:\n"
		"			sys.path.pop(0)\n"
		"		return e\n"
#elif PY_MAJOR_VERSION == 3 && PY_MINOR_VERSION >= 3
		// TODO: Not tested
		// TODO: Implement load from module (optional path)
		// TODO: Catch exceptions and implement better error handling
		"from importlib.machinery import SourceFileLoader\n"
		"def load_from_path(module_name, path):\n"
		"	return SourceFileLoader(module_name, path).load_module()\n"
#elif PY_MAJOR_VERSION == 2
		// TODO: Not tested
		// TODO: Implement load from module (optional path)
		// TODO: Catch exceptions and implement better error handling
		"import imp\n"
		"def load_from_path(module_name, path):\n"
		"	return imp.load_source(module_name, path)\n"
#else
	#error "Import module not supported in this Python version"
#endif
		;

	static const loader_name name = "py_loader_impl_load_from_file_path";

	py_impl->import_module = py_loader_impl_load_from_memory_compile(py_impl, name, import_module_str);

	if (py_impl->import_module == NULL)
	{
		goto error_import_compile;
	}

	py_impl->import_function = PyObject_GetAttrString(py_impl->import_module, "load_from_path");

	if (py_impl->import_function == NULL || !PyCallable_Check(py_impl->import_function))
	{
		if (PyErr_Occurred() != NULL)
		{
			goto error_import_function;
		}
	}

	return 0;
error_import_function:
	Py_DecRef(py_impl->import_module);
error_import_compile:
	py_loader_impl_error_print(py_impl);
	return 1;
}

int py_loader_impl_initialize_thread_background_module(struct loader_impl_py_type *py_impl)
{
	static const char thread_background_module_str[] =
		"import asyncio\n"
		"import threading\n"
		"import sys\n"
#if DEBUG_ENABLED && DEBUG_PRINT_ENABLED
		"def trace_calls(frame, event, arg):\n"
		"	t = threading.current_thread()\n"
		"	print(f\"[{t.native_id}] {t.name}: {event} {frame.f_code.co_name}\", flush=True)\n"
		"threading.settrace(trace_calls)\n"
		"sys.settrace(trace_calls)\n"
#endif
		"def future_check(f):\n"
		"	return asyncio.isfuture(f)\n"
		"def future_create(loop):\n"
		"	return loop.create_future()\n"
		"def future_resolve(loop, f, value):\n"
		"	loop.call_soon_threadsafe(f.set_result, value)\n"
		"def future_reject(loop, f, exception):\n"
		"	loop.call_soon_threadsafe(f.set_exception, exception)\n"
		"def background_loop(loop):\n"
		"	asyncio.set_event_loop(loop)\n"
		"	try:\n"
		"		loop.run_forever()\n"
		"	finally:\n"
#if DEBUG_ENABLED
		"		print('Loop stopping, cleaning up...', flush=True)\n"
#endif
		"		try:\n"
		"			pending = asyncio.all_tasks(loop)\n"
		"			while pending:\n"
		"				loop.run_until_complete(asyncio.gather(*pending, return_exceptions=True))\n"
		"				pending = asyncio.all_tasks(loop)\n"
		"		except Exception as e:\n"
		"			print(f\"Error waiting for pending tasks: {e}\", flush=True)\n"
		"		try:\n"
		"			if not loop.is_closed():\n"
		"				loop.run_until_complete(loop.shutdown_asyncgens())\n"
		"		except Exception as e:\n"
		"			print(f\"Error during shutdown_asyncgens: {e}\", flush=True)\n"
		"		try:\n"
		"			if not loop.is_closed() and hasattr(loop, 'shutdown_default_executor'):\n"
		"				loop.run_until_complete(loop.shutdown_default_executor())\n"
		"		except Exception as e:\n"
		"			print(f\"Error during shutdown_default_executor: {e}\", flush=True)\n"
		"		try:\n"
		"			if not loop.is_closed():\n"
		"				loop.close()\n"
		"		except Exception as e:\n"
		"			print(f\"Error closing loop: {e}\", flush=True)\n"
#if DEBUG_ENABLED
		"		print('Event loop closed', flush=True)\n"
#endif
		"def start_background_loop():\n"
		"	loop = asyncio.new_event_loop()\n"
#if DEBUG_ENABLED
		"	loop.set_debug(True)\n"
#endif
		/* The loop is only created here, it is run exclusively by the native thread
		(see py_loader_impl_asyncio_thread_worker). A Python threading.Thread must never
		be started for it: two threads running the same loop corrupt it on Windows */
		"	return loop\n"
		"def send_background_loop(loop, coro, callback, capsule):\n"
		"	task = asyncio.run_coroutine_threadsafe(coro, loop)\n"
		"	task.__metacall_capsule = capsule\n"
		"	task.add_done_callback(callback)\n"
		"	return asyncio.wrap_future(task, loop=loop)\n"
		/* Stop background loop only enqueues the stop request into the event loop and returns
		immediately, it does not wait for anything. Once processed, run_forever returns and
		background_loop waits for all pending tasks to finish, so the caller must join the
		native thread (see py_loader_impl_asyncio_thread_worker) in order to wait for the loop to finish */
		"def stop_background_loop(loop):\n"
#if DEBUG_ENABLED
		"	print('Requesting loop to stop', flush=True)\n"
#endif
		"	loop.call_soon_threadsafe(loop.stop)\n"
		"def atexit_background_loop(loop):\n"
		/* Checks if py_port_impl_module contains py_loader_port_atexit and executes it */
		"	getattr(sys.modules.get('py_port_impl_module'), 'py_loader_port_atexit', lambda: None)()\n"
		"def register_atexit_background_loop(loop):\n"
		"	threading._register_atexit(atexit_background_loop, loop)\n";

	/* How to use the module: */
	/*
	import threading
	import time

	async def async_func(n):
		print('inside async_func', threading.current_thread().ident, ':', n)
		return 54

	def loop_handler(task):
		print('inside handler', threading.current_thread().ident)
		print('task capsule', task.__metacall_capsule)
		print(task.result())

	def main():
		print('main thread', threading.current_thread().ident)
		loop = start_background_loop()
		f = send_background_loop(loop, async_func(6), loop_handler, 12)
		print('future:', f)
		time.sleep(5)
		stop_background_loop(loop)

	if __name__ == "__main__":
		main()
	*/

	static const loader_name name = "py_loader_impl_thread_background";

	/* Skip OBJ_txt2obj use-of-uninitialized-value from heap allocation of CRYPTO_malloc in uninstrumented libcrypto */
	memory_sanitizer_uninstrumented({
		py_impl->thread_background_module = py_loader_impl_load_from_memory_compile(py_impl, name, thread_background_module_str);
	});

	if (py_impl->thread_background_module == NULL)
	{
		goto error_thread_background_compile;
	}

	py_impl->thread_background_future_check = PyObject_GetAttrString(py_impl->thread_background_module, "future_check");

	if (py_impl->thread_background_future_check == NULL || !PyCallable_Check(py_impl->thread_background_future_check))
	{
		log_write("metacall", LOG_LEVEL_ERROR, "Error getting future_check function");
		goto error_thread_background_future_check;
	}

	py_impl->thread_background_future_create = PyObject_GetAttrString(py_impl->thread_background_module, "future_create");

	if (py_impl->thread_background_future_create == NULL || !PyCallable_Check(py_impl->thread_background_future_create))
	{
		log_write("metacall", LOG_LEVEL_ERROR, "Error getting future_create function");
		goto error_thread_background_future_create;
	}

	py_impl->thread_background_future_resolve = PyObject_GetAttrString(py_impl->thread_background_module, "future_resolve");

	if (py_impl->thread_background_future_resolve == NULL || !PyCallable_Check(py_impl->thread_background_future_resolve))
	{
		log_write("metacall", LOG_LEVEL_ERROR, "Error getting future_resolve function");
		goto error_thread_background_future_resolve;
	}

	py_impl->thread_background_future_reject = PyObject_GetAttrString(py_impl->thread_background_module, "future_reject");

	if (py_impl->thread_background_future_reject == NULL || !PyCallable_Check(py_impl->thread_background_future_reject))
	{
		log_write("metacall", LOG_LEVEL_ERROR, "Error getting future_reject function");
		goto error_thread_background_future_reject;
	}

	py_impl->thread_background_start = PyObject_GetAttrString(py_impl->thread_background_module, "start_background_loop");

	if (py_impl->thread_background_start == NULL || !PyCallable_Check(py_impl->thread_background_start))
	{
		log_write("metacall", LOG_LEVEL_ERROR, "Error getting start_background_loop function");
		goto error_thread_background_start;
	}

	py_impl->thread_background_run = PyObject_GetAttrString(py_impl->thread_background_module, "background_loop");

	if (py_impl->thread_background_run == NULL || !PyCallable_Check(py_impl->thread_background_run))
	{
		log_write("metacall", LOG_LEVEL_ERROR, "Error getting background_loop function");
		goto error_thread_background_run;
	}

	py_impl->thread_background_send = PyObject_GetAttrString(py_impl->thread_background_module, "send_background_loop");

	if (py_impl->thread_background_send == NULL || !PyCallable_Check(py_impl->thread_background_send))
	{
		log_write("metacall", LOG_LEVEL_ERROR, "Error getting send_background_loop function");
		goto error_thread_background_send;
	}

	py_impl->thread_background_stop = PyObject_GetAttrString(py_impl->thread_background_module, "stop_background_loop");

	if (py_impl->thread_background_stop == NULL || !PyCallable_Check(py_impl->thread_background_stop))
	{
		log_write("metacall", LOG_LEVEL_ERROR, "Error getting stop_background_loop function");
		goto error_thread_background_stop;
	}

	py_impl->thread_background_register_atexit = PyObject_GetAttrString(py_impl->thread_background_module, "register_atexit_background_loop");

	if (py_impl->thread_background_register_atexit == NULL || !PyCallable_Check(py_impl->thread_background_register_atexit))
	{
		log_write("metacall", LOG_LEVEL_ERROR, "Error getting register_atexit_background_loop function");
		goto error_thread_background_register_atexit;
	}

	return 0;

error_thread_background_register_atexit:
	Py_DecRef(py_impl->thread_background_register_atexit);
error_thread_background_stop:
	Py_DecRef(py_impl->thread_background_stop);
error_thread_background_send:
	Py_DecRef(py_impl->thread_background_send);
error_thread_background_run:
	Py_DecRef(py_impl->thread_background_run);
error_thread_background_start:
	Py_DecRef(py_impl->thread_background_start);
error_thread_background_future_reject:
	Py_DecRef(py_impl->thread_background_future_reject);
error_thread_background_future_resolve:
	Py_DecRef(py_impl->thread_background_future_resolve);
error_thread_background_future_create:
	Py_DecRef(py_impl->thread_background_future_create);
error_thread_background_future_check:
	Py_DecRef(py_impl->thread_background_future_check);
error_thread_background_compile:
	Py_DecRef(py_impl->thread_background_module);

	if (PyErr_Occurred() != NULL)
	{
		py_loader_impl_error_print(py_impl);
	}

	return 1;
}

int py_loader_impl_initialize_sys_executable(struct loader_impl_py_type *py_impl)
{
	portability_executable_path_str exe_path_str = { 0 };
	portability_executable_path_length length = 0;

	if (portability_executable_path(exe_path_str, &length) != 0)
	{
		log_write("metacall", LOG_LEVEL_ERROR, "Python loader failed to retrieve the executable path");
		return 1;
	}

	PyObject *exe_path_obj = PyUnicode_DecodeFSDefaultAndSize(exe_path_str, (Py_ssize_t)length);

	if (exe_path_obj == NULL)
	{
		return 1;
	}

	int result = PySys_SetObject("executable", exe_path_obj);

	Py_DecRef(exe_path_obj);

	if (result == -1)
	{
		if (PyErr_Occurred() != NULL)
		{
			py_loader_impl_error_print(py_impl);
			PyErr_Clear();
		}

		return 1;
	}

	return 0;
}

int py_loader_impl_initialize_argv(struct loader_impl_py_type *py_impl, int argc, char **argv)
{
	Py_ssize_t iterator, array_size = (Py_ssize_t)(argc - 1);
	PyObject *list = PyList_New(array_size);

	for (iterator = 0; iterator < array_size; ++iterator)
	{
		const char *arg = argv[iterator + 1];
		PyObject *item = PyUnicode_DecodeFSDefaultAndSize(arg, (Py_ssize_t)strlen(arg));

		if (!(item != NULL && PyList_SetItem(list, iterator, item) == 0))
		{
			goto error_set_item;
		}
	}

	int result = PySys_SetObject("argv", list);

	Py_DecRef(list);

	if (result == -1)
	{
		if (PyErr_Occurred() != NULL)
		{
			py_loader_impl_error_print(py_impl);
			PyErr_Clear();
		}

		return 1;
	}

	return 0;

error_set_item:
	Py_DecRef(list);
	return 1;
}

loader_impl_data py_loader_impl_initialize(struct loader_impl_type *impl, struct configuration_type *config)
{
	const int host = loader_impl_get_option_host(impl);
	struct loader_impl_py_type *py_impl = malloc(sizeof(struct loader_impl_py_type));
	int traceback_initialized = 1;
#if DEBUG_ENABLED && DEBUG_PRINT_ENABLED
	int gc_initialized = 1;
#endif
	int gil_release;

	(void)impl;
	(void)config;

	if (py_impl == NULL)
	{
		goto error_alloc_py_impl;
	}

	if (host == 0)
	{
		Py_InitializeEx(0);

		if (Py_IsInitialized() == 0)
		{
			goto error_init_py;
		}

#if PY_MAJOR_VERSION == 3 && PY_MINOR_VERSION <= 6
		if (PyEval_ThreadsInitialized() == 0)
		{
			PyEval_InitThreads();
		}
#endif
	}

	/* Initialize symbol fallback */
	if (py_loader_symbol_fallback_initialize(loader_impl_dependency(impl, "python")) != 0)
	{
		log_write("metacall", LOG_LEVEL_ERROR, "Failed to initialize the Python Loader Symbol Fallback mechanism");
		goto error_init_py;
	}

	/* Initialize threading */
	gil_release = py_loader_thread_initialize(host);

	/* Initialize executable */
	if (py_loader_impl_initialize_sys_executable(py_impl) != 0)
	{
		goto error_after_sys_executable;
	}

	/* Initialize main arguments */
	char **argv = metacall_argv();
	int argc = metacall_argc();

	if (argv != NULL && argc > 1)
	{
		if (py_loader_impl_initialize_argv(py_impl, argc, argv) != 0)
		{
			goto error_after_argv;
		}

		py_loader_impl_main_module = argv[1];

		/* If we are running on host, this means the main is already executed by the host, so we can skip it,
		* otherwise if we are not in host and we run it for the first time, we can prepare the loader
		* for running the main the first time
		*/
		if (host == 0)
		{
			py_loader_impl_run_main = 0;
		}
	}

	/* Initialize stack trace module */
	if (py_loader_impl_initialize_traceback(impl, py_impl) != 0)
	{
		log_write("metacall", LOG_LEVEL_ERROR, "Invalid traceback module creation");
	}
	else
	{
		traceback_initialized = 0;
	}

#if DEBUG_ENABLED && DEBUG_PRINT_ENABLED
	/* Initialize GC module */
	{
		gc_initialized = py_loader_impl_initialize_gc(py_impl);

		if (gc_initialized != 0)
		{
			log_write("metacall", LOG_LEVEL_WARNING, "Invalid garbage collector module creation");
		}
	}
#endif

	/* Initialize inspect module */
	if (py_loader_impl_initialize_inspect(impl, py_impl) != 0)
	{
		goto error_after_traceback_and_gc;
	}

	/* Initialize import module */
	if (py_loader_impl_initialize_import(py_impl) != 0)
	{
		goto error_after_inspect;
	}

	/* Initialize port module */
	if (py_port_initialize() != 0)
	{
		goto error_after_import;
	}

	/* Initialize custom dict type */
	if (py_loader_impl_dict_type_init() < 0)
	{
		goto error_after_import;
	}

	/* Initialize custom function type */
	if (py_loader_impl_func_type_init() < 0)
	{
		goto error_after_import;
	}

	/* Initialize custom object type (it must be initialized before the class type, it is the base of the generated classes) */
	if (py_loader_impl_object_type_init() < 0)
	{
		goto error_after_import;
	}

	/* Initialize custom class type */
	if (py_loader_impl_class_type_init() < 0)
	{
		goto error_after_import;
	}

	/* Initialize the cache of classes indexed by Python type */
	py_impl->class_cache = set_create(&hash_callback_ptr, &comparable_callback_ptr);

	if (py_impl->class_cache == NULL)
	{
		goto error_after_import;
	}

	/* Initialize thread module for supporting threaded async */
	if (py_loader_impl_initialize_thread_background_module(py_impl) != 0)
	{
		goto error_after_import;
	}

#if defined(WIN32) || defined(_WIN32)
	/* On Windows, the initialization of this module deadlocks, we delay it to the port on this case */
	if (host == 0)
#endif
	{
		/* Initialize asyncio module for supporting async */
		if (py_loader_impl_initialize_asyncio_module(py_impl, host) != 0)
		{
			goto error_after_thread_background_module;
		}
	}

	if (gil_release)
	{
		py_loader_thread_release();
	}

	/* Register initialization */
	loader_initialization_register(impl);

	log_write("metacall", LOG_LEVEL_DEBUG, "Python loader initialized correctly");

	return py_impl;

error_after_thread_background_module:
	Py_DecRef(py_impl->thread_background_module);
	Py_DecRef(py_impl->thread_background_start);
	Py_DecRef(py_impl->thread_background_run);
	Py_DecRef(py_impl->thread_background_send);
	Py_DecRef(py_impl->thread_background_stop);
	Py_DecRef(py_impl->thread_background_register_atexit);
	Py_DecRef(py_impl->thread_background_future_check);
	Py_DecRef(py_impl->thread_background_future_create);
	Py_DecRef(py_impl->thread_background_future_resolve);
	Py_DecRef(py_impl->thread_background_future_reject);
error_after_import:
	Py_DecRef(py_impl->import_module);
	Py_DecRef(py_impl->import_function);
error_after_inspect:
	Py_DecRef(py_impl->inspect_signature);
	Py_DecRef(py_impl->inspect_module);
	Py_DecRef(py_impl->builtins_module);
error_after_traceback_and_gc:
	if (traceback_initialized == 0)
	{
		Py_DecRef(py_impl->traceback_format_exception);
		Py_DecRef(py_impl->traceback_module);
	}
#if DEBUG_ENABLED && DEBUG_PRINT_ENABLED
	if (gc_initialized == 0)
	{
		Py_DecRef(py_impl->gc_set_debug);
		Py_DecRef(py_impl->gc_debug_leak);
		Py_DecRef(py_impl->gc_debug_stats);
		Py_DecRef(py_impl->gc_module);
	}
#endif
error_after_argv:
error_after_sys_executable:
	if (gil_release)
	{
		py_loader_thread_release();
	}
	(void)py_loader_impl_finalize(py_impl, host);
error_init_py:
	free(py_impl);
error_alloc_py_impl:
	return NULL;
}

int py_loader_impl_execution_path(struct loader_impl_type *impl, const loader_path path)
{
	struct loader_impl_py_type *py_impl = loader_impl_get(impl);

	if (py_impl == NULL)
	{
		return 1;
	}

	int result = 0;

	py_loader_thread_acquire();
	PyObject *system_paths = PySys_GetObject("path");
	PyObject *current_path = PyUnicode_DecodeFSDefault(path);

	for (Py_ssize_t index = 0; index < PyList_Size(system_paths); ++index)
	{
		PyObject *elem = PyList_GetItem(system_paths, index);

		if (PyObject_RichCompareBool(elem, current_path, Py_EQ) == 1)
		{
			goto clear_current_path;
		}
	}

	/* Put the local paths in front of global paths */
	if (PyList_Insert(system_paths, 0, current_path) != 0)
	{
		result = 1;
		py_loader_impl_error_print(py_impl);
		goto clear_current_path;
	}

#if DEBUG_ENABLED && DEBUG_PRINT_ENABLED
	py_loader_impl_sys_path_print(system_paths);
#endif

clear_current_path:
	Py_DecRef(current_path);
	py_loader_thread_release();
	return result;
}

struct loader_impl_py_handle_type *py_loader_impl_handle_create(size_t size)
{
	struct loader_impl_py_handle_type *py_handle = malloc(sizeof(struct loader_impl_py_handle_type));

	if (py_handle == NULL)
	{
		goto error_alloc_handle;
	}

	py_handle->size = size;
	py_handle->modules = malloc(sizeof(struct loader_impl_py_handle_module_type) * size);

	if (py_handle->modules == NULL)
	{
		goto error_alloc_modules;
	}

	for (size_t iterator = 0; iterator < size; ++iterator)
	{
		py_handle->modules[iterator].instance = NULL;
		py_handle->modules[iterator].name = NULL;
	}

	return py_handle;

error_alloc_modules:
	free(py_handle);
error_alloc_handle:
	return NULL;
}

void py_loader_impl_module_destroy(struct loader_impl_py_handle_module_type *module)
{
	if (module->name != NULL)
	{
		PyObject *system_modules = PyImport_GetModuleDict();

		/* The sys.modules is a dict, so the module must be looked up by key (not by attribute) */
		if (PyDict_Contains(system_modules, module->name) == 1)
		{
			if (PyDict_DelItem(system_modules, module->name) != 0)
			{
				PyErr_Clear();
			}
		}

		Py_DecRef(module->name);
		module->name = NULL;
	}

	if (module->instance != NULL)
	{
		Py_DecRef(module->instance);
		module->instance = NULL;
	}
}

void py_loader_impl_handle_destroy(struct loader_impl_py_handle_type *py_handle)
{
	py_loader_thread_acquire();

	for (size_t iterator = 0; iterator < py_handle->size; ++iterator)
	{
		py_loader_impl_module_destroy(&py_handle->modules[iterator]);
	}

	py_loader_thread_release();

	free(py_handle->modules);
	free(py_handle);
}

int py_loader_impl_load_from_file_path(struct loader_impl_py_type *py_impl, struct loader_impl_py_handle_module_type *module, const loader_path path, PyObject **exception, int run_main)
{
	if (run_main == 0)
	{
		static const char name[] = "__main__";
		module->name = PyUnicode_DecodeFSDefaultAndSize(name, (Py_ssize_t)(sizeof(name) - 1));
	}
	else
	{
		loader_name name = { 0 };
		size_t size = portability_path_get_fullname(path, strnlen(path, LOADER_PATH_SIZE) + 1, name, LOADER_NAME_SIZE);

		*exception = NULL;

		if (size <= 1)
		{
			goto error_name_create;
		}

		module->name = PyUnicode_DecodeFSDefaultAndSize(name, (Py_ssize_t)size - 1);
	}

	if (module->name == NULL)
	{
		goto error_name_create;
	}

	PyObject *py_path = PyUnicode_DecodeFSDefault(path);

	if (py_path == NULL)
	{
		goto error_path_create;
	}

	PyObject *args_tuple = PyTuple_New(2);

	if (args_tuple == NULL)
	{
		goto error_tuple_create;
	}

	PyTuple_SetItem(args_tuple, 0, module->name);
	PyTuple_SetItem(args_tuple, 1, py_path);
	Py_IncRef(module->name);
	Py_IncRef(py_path);

	module->instance = PyObject_Call(py_impl->import_function, args_tuple, NULL);

	if (!(module->instance != NULL && PyModule_Check(module->instance)))
	{
		if (module->instance != NULL && PyExceptionInstance_Check(module->instance))
		{
			*exception = module->instance;
			module->instance = NULL;
		}

		goto error_module_instance;
	}

	Py_DecRef(args_tuple);
	Py_DecRef(py_path);

	return 0;

error_module_instance:
	Py_DecRef(args_tuple);
error_tuple_create:
	Py_DecRef(py_path);
error_path_create:
	Py_DecRef(module->name);
	module->name = NULL;
error_name_create:
	return 1;
}

int py_loader_impl_load_from_module(struct loader_impl_py_type *py_impl, struct loader_impl_py_handle_module_type *module, const loader_path path, PyObject **exception)
{
	size_t length = strlen(path);

	*exception = NULL;

	if (length == 0)
	{
		goto error_name_create;
	}

	module->name = PyUnicode_DecodeFSDefaultAndSize(path, (Py_ssize_t)length);

	if (module->name == NULL)
	{
		goto error_name_create;
	}

	PyObject *args_tuple = PyTuple_New(1);

	if (args_tuple == NULL)
	{
		goto error_tuple_create;
	}

	PyTuple_SetItem(args_tuple, 0, module->name);
	Py_IncRef(module->name);

	module->instance = PyObject_Call(py_impl->import_function, args_tuple, NULL);

	if (!(module->instance != NULL && PyModule_Check(module->instance)))
	{
		if (module->instance != NULL && PyExceptionInstance_Check(module->instance))
		{
			*exception = module->instance;
			module->instance = NULL;
		}

		goto error_module_instance;
	}

	Py_IncRef(module->instance);
	Py_DecRef(args_tuple);

	return 0;

error_module_instance:
	Py_DecRef(args_tuple);
error_tuple_create:
	Py_DecRef(module->name);
	module->name = NULL;
error_name_create:
	return 1;
}

int py_loader_impl_import_exception(PyObject *exception)
{
	return /*PyErr_GivenExceptionMatches(exception, PyExc_ImportErrorPtr()) ||*/ PyErr_GivenExceptionMatches(exception, PyExc_FileNotFoundErrorPtr());
}

int py_loader_impl_load_from_file_relative(struct loader_impl_py_type *py_impl, struct loader_impl_py_handle_module_type *module, const loader_path path, PyObject **exception, int run_main)
{
	PyObject *system_paths = PySys_GetObject("path");

	for (Py_ssize_t index = 0; index < PyList_Size(system_paths); ++index)
	{
		PyObject *elem = PyList_GetItem(system_paths, index);
		Py_ssize_t length = 0;
		const char *system_path_str = PyUnicode_AsUTF8AndSize(elem, &length);
		loader_path join_path = { 0 }, canonical_path = { 0 };
		size_t join_path_size = portability_path_join(system_path_str, length + 1, path, strnlen(path, LOADER_PATH_SIZE) + 1, join_path, LOADER_PATH_SIZE);
		portability_path_canonical(join_path, join_path_size, canonical_path, LOADER_PATH_SIZE);

		if (py_loader_impl_load_from_file_path(py_impl, module, canonical_path, exception, run_main) == 0)
		{
			log_write("metacall", LOG_LEVEL_DEBUG, "Python Loader relative module loaded at %s", canonical_path);

			return 0;
		}
		else
		{
			/* Stop loading if we found an exception like SyntaxError, continue if the file is not found */
			if (*exception != NULL && !py_loader_impl_import_exception(*exception))
			{
				return 1;
			}
		}

		if (PyErr_Occurred() != NULL)
		{
			PyErr_Clear();
		}
	}

	return 1;
}

static void py_loader_impl_load_from_file_exception(struct loader_impl_py_type *py_impl, const loader_path path, PyObject *exception)
{
	log_write("metacall", LOG_LEVEL_ERROR, "Python Error: Exception raised while loading the module '%s'", path);

	if (PyErr_Occurred() != NULL)
	{
		PyErr_Clear();
	}

	PyObject *exception_type = PyObject_Type(exception);

	PyErr_SetObject(exception_type, exception);

	Py_DecRef(exception_type);

	py_loader_impl_error_print(py_impl);

	if (PyErr_Occurred() != NULL)
	{
		PyErr_Clear();
	}
}

loader_handle py_loader_impl_load_from_file(struct loader_impl_type *impl, const loader_path paths[], size_t size, struct value_type *data)
{
	struct loader_impl_py_type *py_impl = loader_impl_get(impl);
	struct loader_impl_py_handle_type *py_handle = py_loader_impl_handle_create(size);
	int run_main = 1;
	size_t iterator;
	PyObject *exception = NULL;

	(void)data;

	if (py_handle == NULL)
	{
		goto error_create_handle;
	}

	py_loader_thread_acquire();

	/* Possibly a recursive call */
	if (Py_EnterRecursiveCall(" while loading a module from file in Python Loader") != 0)
	{
		goto error_recursive_call;
	}

	/* If we loaded one script and this script is the same as the one we passed to argv,
	then we should set up this as a main script, only if only we set up the argv in MetaCall.
	This should run only once, the first time after the initialization */
	if (py_loader_impl_run_main == 0 && size == 1 && strcmp(paths[0], py_loader_impl_main_module) == 0)
	{
		run_main = 0;
		py_loader_impl_run_main = 1;
	}

	for (iterator = 0; iterator < size; ++iterator)
	{
		int result = 1;

		/* We assume it is a path so we load from path */
		if (portability_path_is_absolute(paths[iterator], strnlen(paths[iterator], LOADER_PATH_SIZE) + 1) == 0)
		{
			/* Load as absolute path */
			result = py_loader_impl_load_from_file_path(py_impl, &py_handle->modules[iterator], paths[iterator], &exception, run_main);
		}
		else
		{
			/* Try to load it as a path relative to all execution paths */
			result = py_loader_impl_load_from_file_relative(py_impl, &py_handle->modules[iterator], paths[iterator], &exception, run_main);
		}

		/* Stop loading if we found an exception like SyntaxError, continue if the file is not found */
		if (result == 1)
		{
			if (exception != NULL && !py_loader_impl_import_exception(exception))
			{
				py_loader_impl_load_from_file_exception(py_impl, paths[iterator], exception);

				goto error_import_module;
			}
		}

		if (PyErr_Occurred() != NULL)
		{
			PyErr_Clear();
		}

		/* Try to load the module as it is */
		if (result != 0 && py_loader_impl_load_from_module(py_impl, &py_handle->modules[iterator], paths[iterator], &exception) != 0)
		{
			/* Show error message if the module was not found */
			if (exception != NULL)
			{
				if (py_loader_impl_import_exception(exception))
				{
					log_write("metacall", LOG_LEVEL_ERROR, "Python Error: Module '%s' not found", paths[iterator]);
				}
				else
				{
					py_loader_impl_load_from_file_exception(py_impl, paths[iterator], exception);
				}
			}
			else
			{
				log_write("metacall", LOG_LEVEL_ERROR, "Python Error: Module '%s' failed to load without any exception thrown", paths[iterator]);
			}

			goto error_import_module;
		}
	}

	if (PyErr_Occurred() != NULL)
	{
		PyErr_Clear();
	}

	/* End of recursive call */
	Py_LeaveRecursiveCall();

	py_loader_thread_release();

	return (loader_handle)py_handle;

error_import_module:
	if (PyErr_Occurred() != NULL)
	{
		py_loader_impl_error_print(py_impl);
		PyErr_Clear();
	}
	Py_DecRef(exception);
error_recursive_call:
	py_loader_thread_release();
	py_loader_impl_handle_destroy(py_handle);
error_create_handle:
	return NULL;
}

PyObject *py_loader_impl_load_from_memory_compile(struct loader_impl_py_type *py_impl, const loader_name name, const char *buffer)
{
	PyObject *compiled = Py_CompileString(buffer, name, Py_file_input);

	if (compiled == NULL)
	{
		py_loader_impl_error_print(py_impl);
		return NULL;
	}

	PyObject *instance = PyImport_ExecCodeModule(name, compiled);

	Py_DecRef(compiled);

	return instance;
}

loader_handle py_loader_impl_load_from_memory(struct loader_impl_type *impl, const loader_name name, const char *buffer, size_t size, struct value_type *data)
{
	struct loader_impl_py_handle_type *py_handle = py_loader_impl_handle_create(1);

	(void)size;
	(void)data;

	if (py_handle == NULL)
	{
		goto error_create_handle;
	}

	py_loader_thread_acquire();

	/* Possibly a recursive call */
	if (Py_EnterRecursiveCall(" while loading a module from memory in Python Loader") != 0)
	{
		goto error_import_module;
	}

	struct loader_impl_py_type *py_impl = loader_impl_get(impl);

	py_handle->modules[0].instance = py_loader_impl_load_from_memory_compile(py_impl, name, buffer);

	if (py_handle->modules[0].instance == NULL)
	{
		py_loader_impl_error_print(py_impl);
		goto error_import_module;
	}

	py_handle->modules[0].name = PyUnicode_DecodeFSDefault(name);

	/* End of recursive call */
	Py_LeaveRecursiveCall();

	py_loader_thread_release();

	log_write("metacall", LOG_LEVEL_DEBUG, "Python loader (%p) importing %s from memory module at (%p)", (void *)impl, name, (void *)py_handle->modules[0].instance);

	return (loader_handle)py_handle;

error_import_module:
	if (PyErr_Occurred() != NULL)
	{
		PyErr_Clear();
	}
	py_loader_thread_release();
	py_loader_impl_handle_destroy(py_handle);
error_create_handle:
	return NULL;
}

loader_handle py_loader_impl_load_from_package(struct loader_impl_type *impl, const loader_path path, struct value_type *data)
{
	/* TODO */

	(void)impl;
	(void)path;
	(void)data;

	return NULL;
}

int py_loader_impl_clear(struct loader_impl_type *impl, loader_handle handle)
{
	(void)impl;

	if (handle != NULL)
	{
		struct loader_impl_py_handle_type *py_handle = (struct loader_impl_py_handle_type *)handle;

		py_loader_impl_handle_destroy(py_handle);

		return 0;
	}

	return 1;
}

struct type_type *py_loader_impl_discover_type(struct loader_impl_type *impl, PyObject *annotation, const char *func_name, const char *parameter_name)
{
	struct type_type *t = NULL;

	if (annotation == NULL)
	{
		return NULL;
	}

	static const char qualname[] = "__qualname__";

	if (PyObject_HasAttrString(annotation, qualname) == 0)
	{
		if (parameter_name != NULL)
		{
			log_write("metacall", LOG_LEVEL_WARNING, "Invalid annotation type in the parameter '%s' of the function %s", parameter_name, func_name);
		}
		else
		{
			log_write("metacall", LOG_LEVEL_WARNING, "Invalid annotation type in the return type of the function %s", func_name);
		}

		return NULL;
	}

	PyObject *annotation_qualname = PyObject_GetAttrString(annotation, qualname);
	const char *annotation_name = PyUnicode_AsUTF8(annotation_qualname);

	if (annotation_qualname != NULL)
	{
		if (strcmp(annotation_name, "_empty") != 0)
		{
			t = loader_impl_type(impl, annotation_name);

			log_write("metacall", LOG_LEVEL_DEBUG, "Discover type (%p) (%p): %s", (void *)annotation, (void *)type_derived(t), annotation_name);
		}

		Py_DecRef(annotation_qualname);
	}

	return t;
}

size_t py_loader_impl_discover_callable_args_count(struct loader_impl_py_type *py_impl, PyObject *callable)
{
	/* TODO: Improve this in the future, adding positional arguments, variable arguments and others */
	size_t args_count = 0;
	PyObject *spec = PyObject_CallFunction(py_impl->inspect_getfullargspec, "O", callable);

	if (spec == NULL)
	{
		/* This means we have a PyCFunction which cannot be introspected, we let varargs to do the calls */
		/* TODO: In the future we should check if this is a callback from metacall because then we can obtain the function signature */
		PyErr_Clear();
		goto unsupported_callable;
	}

	PyObject *args = PyTuple_GetItem(spec, 0);

	if (args == NULL)
	{
		/* If there's no arguments, let's Python deal with this as variable arguments */
		goto clear_spec;
	}

	/* Get the number of arguments */
	args_count = (size_t)PyObject_Size(args);

	PyObject *is_method = PyObject_CallFunction(py_impl->inspect_ismethod, "O", callable);

	if (is_method == NULL)
	{
		goto clear_spec;
	}

	/* Do not count self parameter */
	if (PyObject_IsTrue(is_method) == 1)
	{
		args_count--;
	}

	Py_DecRef(is_method);
clear_spec:
	Py_DecRef(spec); /* The elements from the tuple (args) are cleaned here */
unsupported_callable:
	return args_count;
}

int py_loader_impl_discover_func(struct loader_impl_type *impl, PyObject *func, struct function_type *f)
{
	struct loader_impl_py_type *py_impl = loader_impl_get(impl);
	PyObject *args = PyTuple_New(1);

	if (args == NULL)
	{
		py_loader_impl_error_print(py_impl);
		return 1;
	}

	PyTuple_SetItem(args, 0, func);
	Py_IncRef(func);
	PyObject *result = PyObject_CallObject(py_impl->inspect_signature, args);
	Py_DecRef(args);

	if (result != NULL)
	{
		struct signature_type *s = function_signature(f);
		const char *func_name = function_name(f);
		PyObject *parameters = PyObject_GetAttrString(result, "parameters");
		PyObject *return_annotation = PyObject_GetAttrString(result, "return_annotation");

		if (parameters != NULL && PyMapping_Check(parameters))
		{
			PyObject *parameter_list = PyMapping_Values(parameters);

			if (parameter_list != NULL && PyList_Check(parameter_list))
			{
				Py_ssize_t parameter_list_size = PyMapping_Size(parameters);
				size_t args_count = signature_count(s);

				if ((size_t)parameter_list_size != args_count)
				{
					/* TODO: Implement properly variable arguments with inspection of the names */
					/* co_argcount in py_loader_impl_discover_callable_args_count returns the number */
					/* of arguments (not including keyword only arguments, * or ** args), so they */
					/* won't be inspected but the variable call can be done with metacall*_s API */
					parameter_list_size = (Py_ssize_t)args_count;
				}

				for (Py_ssize_t iterator = 0; iterator < parameter_list_size; ++iterator)
				{
					PyObject *parameter = PyList_GetItem(parameter_list, iterator);

					if (parameter == NULL)
					{
						continue;
					}

					PyObject *name = PyObject_GetAttrString(parameter, "name");
					const char *parameter_name = PyUnicode_AsUTF8(name);
					PyObject *annotation = PyObject_GetAttrString(parameter, "annotation");
					struct type_type *t = py_loader_impl_discover_type(impl, annotation, func_name, parameter_name);
					signature_set(s, iterator, parameter_name, t);
					Py_DecRef(name);
					Py_DecRef(annotation);
				}
			}

			Py_DecRef(parameter_list);
		}

		Py_DecRef(parameters);

		function_async(f, py_loader_impl_check_async(py_impl, func) == 1 ? ASYNCHRONOUS : SYNCHRONOUS);

		signature_set_return(s, py_loader_impl_discover_type(impl, return_annotation, func_name, NULL));

		Py_DecRef(return_annotation);

		return 0;
	}
	else
	{
		/* We are trying to inspect a non callable object or inspect.signature does not support the type */
		PyErr_Clear();

		if (PyCFunction_Check(func))
		{
			struct signature_type *s = function_signature(f);

			signature_set_return(s, NULL);

			return 0;
		}
	}

	return 1;
}

int py_loader_impl_discover_method(struct loader_impl_type *impl, PyObject *callable, struct method_type *m, bool is_static)
{
	struct loader_impl_py_type *py_impl = loader_impl_get(impl);
	PyObject *args = PyTuple_New(1);

	if (args == NULL)
	{
		py_loader_impl_error_print(py_impl);
		return 1;
	}

	if (is_static)
	{
		PyObject *func = PyObject_GetAttrString(callable, "__func__");
		PyTuple_SetItem(args, 0, func);
	}
	else
	{
		PyTuple_SetItem(args, 0, callable);
		Py_IncRef(callable);
	}
	PyObject *result = PyObject_CallObject(py_impl->inspect_signature, args);
	Py_DecRef(args);

	if (result != NULL)
	{
		struct signature_type *s = method_signature(m);
		const char *m_name = method_name(m);
		PyObject *parameters = PyObject_GetAttrString(result, "parameters");
		PyObject *return_annotation = PyObject_GetAttrString(result, "return_annotation");

		if (parameters != NULL && PyMapping_Check(parameters))
		{
			PyObject *parameter_list = PyMapping_Values(parameters);

			if (parameter_list != NULL && PyList_Check(parameter_list))
			{
				Py_ssize_t parameter_list_size = PyMapping_Size(parameters);
				size_t args_count = signature_count(s);

				if ((size_t)parameter_list_size != args_count)
				{
					/* TODO: Implement properly variable arguments with inspection of the names */
					/* co_argcount in py_loader_impl_discover_callable_args_count returns the number */
					/* of arguments (not including keyword only arguments, * or ** args), so they */
					/* won't be inspected but the variable call can be done with metacall*_s API */
					parameter_list_size = (Py_ssize_t)args_count;
				}

				for (Py_ssize_t iterator = 0; iterator < parameter_list_size; ++iterator)
				{
					PyObject *parameter = PyList_GetItem(parameter_list, iterator);

					if (parameter == NULL)
					{
						continue;
					}

					PyObject *name = PyObject_GetAttrString(parameter, "name");
					const char *parameter_name = PyUnicode_AsUTF8(name);
					PyObject *annotation = PyObject_GetAttrString(parameter, "annotation");
					struct type_type *t = py_loader_impl_discover_type(impl, annotation, m_name, parameter_name);
					signature_set(s, iterator, parameter_name, t);
					Py_DecRef(name);
					Py_DecRef(annotation);
				}
			}

			Py_DecRef(parameter_list);
		}

		Py_DecRef(parameters);

		signature_set_return(s, py_loader_impl_discover_type(impl, return_annotation, m_name, NULL));

		Py_DecRef(return_annotation);

		return 0;
	}
	else
	{
		/* We are trying to inspect a non callable object or inspect.signature does not support the type */
		PyErr_Clear();

		if (PyCFunction_Check(callable))
		{
			struct signature_type *s = method_signature(m);

			signature_set_return(s, NULL);

			return 0;
		}
	}

	return 1;
}

struct type_type *py_loader_impl_get_type(struct loader_impl_type *impl, PyObject *obj)
{
	struct type_type *t = NULL;
	PyObject *builtin = PyObject_Type(obj); /* Increments reference count of the type */

	if (!(builtin != NULL && PyType_Check(builtin)))
	{
		goto builtin_error;
	}

	PyObject *t_name = PyObject_GetAttrString(builtin, "__name__");

	if (!(t_name != NULL && PyUnicode_Check(t_name)))
	{
		goto type_name_error;
	}

	const char *name = PyUnicode_AsUTF8(t_name);
	t = loader_impl_type(impl, name);

	if (t == NULL)
	{
		t = type_create(py_loader_impl_capi_to_value_type(impl, obj), name, builtin, &type_py_singleton);

		if (t == NULL)
		{
			goto type_name_error;
		}

		if (loader_impl_type_define(impl, type_name(t), t) != 0)
		{
			type_destroy(t); // This already clears the builtin reference in the destroy of the signleton
			t = NULL;
		}

		Py_DecRef(t_name);
		return t;
	}

type_name_error:
	Py_DecRef(t_name);
builtin_error:
	Py_DecRef(builtin);
	return t;
}

int py_loader_impl_discover_constructor(struct loader_impl_type *impl, PyObject *py_class, struct class_type *c)
{
	int ret = 0;

	/* Inspect the constructor */
	if (!PyObject_HasAttrString(py_class, "__init__"))
	{
		return 1;
	}

	struct loader_impl_py_type *py_impl = loader_impl_get(impl);
	PyObject *args = PyTuple_New(1);

	if (args == NULL)
	{
		py_loader_impl_error_print(py_impl);
		return 1;
	}

	PyObject *name_init = PyUnicode_FromString("__init__");
	PyObject *init_method = PyObject_GenericGetAttr(py_class, name_init);
	Py_DecRef(name_init);

	PyTuple_SetItem(args, 0, init_method);

	PyObject *result = PyObject_CallObject(py_impl->inspect_signature, args);
	Py_DecRef(args); /* Clears init_method reference */

	if (result == NULL)
	{
		py_loader_impl_error_print(py_impl);
		return 1;
	}

	PyObject *parameters = PyObject_GetAttrString(result, "parameters");

	if (parameters != NULL)
	{
		PyObject *parameter_list = PyMapping_Values(parameters);

		if (parameter_list != NULL && PyList_Check(parameter_list))
		{
			Py_ssize_t parameter_list_size = PyMapping_Size(parameters);
			struct constructor_type *ctor = constructor_create(parameter_list_size > 0 ? (size_t)parameter_list_size - 1 : 0, VISIBILITY_PUBLIC);
			size_t parameter_count = 0;

			/* Start at 1 because we do not count the 'self' parameter */
			for (Py_ssize_t iterator = 1; iterator < parameter_list_size; ++iterator)
			{
				PyObject *parameter = PyList_GetItem(parameter_list, iterator);

				if (parameter == NULL)
				{
					continue;
				}

				PyObject *name = PyObject_GetAttrString(parameter, "name");
				const char *parameter_name = PyUnicode_AsUTF8(name);
				PyObject *annotation = PyObject_GetAttrString(parameter, "annotation");
				struct type_type *t = py_loader_impl_discover_type(impl, annotation, "__init__", parameter_name);
				constructor_set(ctor, parameter_count++, parameter_name, t);
				Py_DecRef(name);
				Py_DecRef(annotation);
			}

			ret = class_register_constructor(c, ctor);

			if (ret != 0)
			{
				log_write("metacall", LOG_LEVEL_ERROR, "Failed to register constructor in class %s", class_name(c));
			}
		}

		Py_DecRef(parameter_list);
	}

	Py_DecRef(parameters);

	return ret;
}

int py_loader_impl_discover_class(struct loader_impl_type *impl, PyObject *py_class, struct class_type *c)
{
	struct loader_impl_py_type *py_impl = loader_impl_get(impl);

	/* Inspect the constructor */
	if (py_loader_impl_discover_constructor(impl, py_class, c) != 0)
	{
		struct constructor_type *ctor = constructor_create(0, VISIBILITY_PUBLIC);

		if (class_register_constructor(c, ctor) != 0)
		{
			log_write("metacall", LOG_LEVEL_ERROR, "Failed to register default constructor in class %s", class_name(c));
		}
	}

	if (PyObject_HasAttrString(py_class, "__dict__"))
	{
		PyObject *nameobj = PyUnicode_FromString("__dict__");
		PyObject *read_only_dict = PyObject_GenericGetAttr((PyObject *)py_class, nameobj);
		Py_DecRef(nameobj);

		/* Turns out __dict__ is not a PyDict but PyMapping */
		if (!PyObject_TypeCheck(read_only_dict, PyDictProxyTypePtr()))
		{
			Py_DecRef(read_only_dict);
			return 1;
		}

		PyObject *dict_items = PyMapping_Items(read_only_dict);

		Py_ssize_t dict_items_size = PyList_Size(dict_items);

		for (Py_ssize_t iterator = 0; iterator < dict_items_size; ++iterator)
		{
			PyObject *tuple = PyList_GetItem(dict_items, iterator);
			PyObject *tuple_key = PyTuple_GetItem(tuple, 0);
			PyObject *tuple_val = PyTuple_GetItem(tuple, 1);

			/* Skip weak references and dict, perhaps we shouldn't in the future? */
			if (!PyUnicode_CompareWithASCIIString(tuple_key, "__dict__") || !PyUnicode_CompareWithASCIIString(tuple_key, "__weakref__"))
				continue;

			type_id member_type = py_loader_impl_capi_to_value_type(impl, tuple_val);

			// Skip None types
			if (member_type == TYPE_NULL)
			{
				continue;
			}

			PyObject *args = PyTuple_New(2);

			if (args == NULL)
			{
				py_loader_impl_error_print(py_impl);
				continue;
			}

			PyTuple_SetItem(args, 0, py_class); // class
			Py_IncRef(py_class);
			PyTuple_SetItem(args, 1, tuple_key); // method
			Py_IncRef(tuple_key);
			PyObject *method_static = PyObject_CallObject(py_impl->inspect_getattr_static, args);
			Py_DecRef(args);
			bool is_static_method = PyObject_TypeCheck(method_static, PyStaticMethodTypePtr());
			Py_DecRef(method_static);

			log_write("metacall", LOG_LEVEL_DEBUG, "Introspection: class member %s, type %s, static method: %d",
				PyUnicode_AsUTF8(tuple_key),
				type_id_name(py_loader_impl_capi_to_value_type(impl, tuple_val)),
				is_static_method);

			if (member_type == TYPE_FUNCTION || is_static_method)
			{
				enum async_id func_synchronicity = SYNCHRONOUS;
				size_t args_count;

				if (is_static_method)
				{
					PyObject *func = PyObject_GetAttrString(tuple_val, "__func__");
					args_count = py_loader_impl_discover_callable_args_count(py_impl, func);
					Py_DecRef(func);
				}
				else
				{
					args_count = py_loader_impl_discover_callable_args_count(py_impl, tuple_val);
				}

				if (py_loader_impl_check_async(py_impl, tuple_val) == 1)
				{
					func_synchronicity = ASYNCHRONOUS;
				}

				struct method_type *m = method_create(c,
					PyUnicode_AsUTF8(tuple_key),
					args_count,
					NULL,			   /* There's no need to pass the method implementation (tuple_val) here,
					* it is used only for introspection, not for invoking it, that's done by name */
					VISIBILITY_PUBLIC, /* TODO: check @property decorator for protected access? */
					func_synchronicity,
					NULL);

				if (is_static_method)
				{
					class_register_static_method(c, m);
				}
				else
				{
					class_register_method(c, m);
				}

				if (py_loader_impl_discover_method(impl, tuple_val, m, is_static_method) != 0)
				{
					log_write("metacall", LOG_LEVEL_ERROR, "Failed to discover method %s from class %s",
						PyUnicode_AsUTF8(tuple_key),
						class_name(c));
				}
			}
			else
			{
				const char *name = PyUnicode_AsUTF8(tuple_key);
				struct type_type *t = py_loader_impl_get_type(impl, tuple_val);

				if (t == NULL)
				{
					log_write("metacall", LOG_LEVEL_ERROR, "Invalid type discovering in class method: %s", name);
					continue;
				}

				struct attribute_type *static_attr = attribute_create(c, name, t, NULL, VISIBILITY_PUBLIC, NULL);
				struct attribute_type *attr = attribute_create(c, name, t, NULL, VISIBILITY_PUBLIC, NULL);

				/* In Python all attributes can work as static or non-static, so we register both */
				class_register_static_attribute(c, static_attr);
				class_register_attribute(c, attr);
			}
		}

		Py_DecRef(dict_items);
		Py_DecRef(read_only_dict);
	}

	return 0;
}

/*
static int py_loader_impl_validate_object(struct loader_impl_type *impl, PyObject *obj, struct object_type *o)
{
	if (PyObject_HasAttrString(obj, "__dict__"))
	{
		PyObject *dict_key, *dict_val;
		Py_ssize_t pos = 0;

		while (PyDict_Next(PyObject_GetAttrString(obj, "__dict__"), &pos, &dict_key, &dict_val))
		{
			struct value_type *attribute_key = py_loader_impl_capi_to_value(impl, dict_key, py_loader_impl_capi_to_value_type(dict_key));
			struct value_type *attribute_val = py_loader_impl_capi_to_value(impl, dict_val, py_loader_impl_capi_to_value_type(dict_val));

			log_write("metacall", LOG_LEVEL_DEBUG, "Discover object member %s, type %s",
					  PyUnicode_AsUTF8(dict_key),
					  type_id_name(py_loader_impl_capi_to_value_type(dict_val)));
			
		}
	}

	return 0;
}
*/

struct value_type *py_loader_impl_class_value(struct loader_impl_type *impl, struct loader_impl_py_type *py_impl, PyObject *py_class)
{
	/* Reuse the class, so the introspection is done only once per Python type */
	struct value_type *v = (struct value_type *)set_get(py_impl->class_cache, (set_key)py_class);

	if (v != NULL)
	{
		return value_type_copy(v);
	}

	struct loader_impl_py_class_type *py_cls = malloc(sizeof(struct loader_impl_py_class_type));

	if (py_cls == NULL)
	{
		return NULL;
	}

	PyObject *qualname = PyObject_GetAttrString(py_class, "__qualname__");
	const char *name = qualname != NULL ? PyUnicode_AsUTF8(qualname) : NULL;

	if (name == NULL)
	{
		PyErr_Clear();
		name = ((PyTypeObject *)py_class)->tp_name;
	}

	struct class_type *c = class_create(name, ACCESSOR_TYPE_STATIC, py_cls, &py_class_interface_singleton);

	Py_DecRef(qualname);

	if (c == NULL)
	{
		free(py_cls);
		return NULL;
	}

	Py_IncRef(py_class);

	py_cls->impl = impl;
	py_cls->cls = py_class;

	if (py_loader_impl_discover_class(impl, py_class, c) != 0)
	{
		class_destroy(c);
		return NULL;
	}

	v = value_create_class(c);

	if (v == NULL)
	{
		class_destroy(c);
		return NULL;
	}

	/* The cache owns one reference to the value and one to the Python type */
	if (set_insert(py_impl->class_cache, (set_key)py_class, (set_value)v) != 0)
	{
		log_write("metacall", LOG_LEVEL_WARNING, "Failed to cache the MetaCall class %s", name);
		return v;
	}

	Py_IncRef(py_class);

	return value_type_copy(v);
}

void py_loader_impl_class_cache_destroy(struct loader_impl_py_type *py_impl)
{
	struct set_iterator_type it;

	if (py_impl->class_cache == NULL)
	{
		return;
	}

	for (set_iterator_begin(&it, py_impl->class_cache); set_iterator_end(&it) != 0; set_iterator_next(&it))
	{
		value_type_destroy(set_iterator_value(&it));
		Py_DecRef((PyObject *)set_iterator_key(&it));
	}

	set_destroy(py_impl->class_cache);
	py_impl->class_cache = NULL;
}

int py_loader_impl_discover_module(struct loader_impl_type *impl, PyObject *module, struct context_type *ctx)
{
	py_loader_thread_acquire();

	if (module == NULL || !PyModule_Check(module))
	{
		py_loader_thread_release();
		return 1;
	}

	// This should never fail since `module` is a valid module object
	PyObject *module_dict = PyModule_GetDict(module);
	Py_ssize_t position = 0;
	PyObject *module_dict_key = NULL, *module_dict_val = NULL;
	struct loader_impl_py_type *py_impl = loader_impl_get(impl);

	while (PyDict_Next(module_dict, &position, &module_dict_key, &module_dict_val))
	{
		// Wrapped classes are also types, so test for them first
		if (py_loader_impl_class_check(module_dict_val))
		{
			/* This special case for our own classes skips the introspection phase */
			const char *cls_name = PyUnicode_AsUTF8(module_dict_key);
			struct scope_type *sp = context_scope(ctx);
			struct value_type *v = py_loader_impl_class_copy(module_dict_val);

			if (scope_define(sp, cls_name, v) != 0)
			{
				py_loader_thread_release();
				value_type_destroy(v);
				return 1;
			}
		}
		// Class is also PyCallable, so test for class first
		else if (PyObject_TypeCheck(module_dict_val, PyTypeTypePtr()))
		// PyObject_IsSubclass(module_dict_val, (PyObject *)PyTypeTypePtr()) == 0
		{
			const char *cls_name = PyUnicode_AsUTF8(module_dict_key);

			log_write("metacall", LOG_LEVEL_DEBUG, "Introspection: class name %s", cls_name);

			struct value_type *v = py_loader_impl_class_value(impl, py_impl, module_dict_val);

			if (v == NULL)
			{
				py_loader_thread_release();
				return 1;
			}

			struct scope_type *sp = context_scope(ctx);

			if (scope_define(sp, cls_name, v) != 0)
			{
				py_loader_thread_release();
				value_type_destroy(v);
				return 1;
			}
		}
		else if (py_loader_impl_func_check(module_dict_val))
		{
			/* This special case for our own functions skips the introspection phase */
			const char *func_name = PyUnicode_AsUTF8(module_dict_key);
			struct scope_type *sp = context_scope(ctx);
			struct value_type *v = py_loader_impl_func_copy(module_dict_val);

			if (scope_define(sp, func_name, v) != 0)
			{
				py_loader_thread_release();
				value_type_destroy(v);
				return 1;
			}
		}
		else if (PyCallable_Check(module_dict_val))
		{
			const char *func_name = PyUnicode_AsUTF8(module_dict_key);
			size_t discover_args_count = py_loader_impl_discover_callable_args_count(py_impl, module_dict_val);
			struct loader_impl_py_function_type *py_func = malloc(sizeof(struct loader_impl_py_function_type));

			if (py_func == NULL)
			{
				py_loader_thread_release();
				return 1;
			}

			Py_IncRef(module_dict_val);
			py_func->func = module_dict_val;
			py_func->impl = impl;

			struct function_type *f = function_create(func_name, discover_args_count, py_func, &function_py_singleton);

			log_write("metacall", LOG_LEVEL_DEBUG, "Introspection: function %s, args count %" PRIuS, func_name, discover_args_count);

			if (py_loader_impl_discover_func(impl, module_dict_val, f) == 0)
			{
				struct scope_type *sp = context_scope(ctx);
				struct value_type *v = value_create_function(f);
				if (scope_define(sp, func_name, v) != 0)
				{
					py_loader_thread_release();
					value_type_destroy(v);
					return 1;
				}
			}
			else
			{
				py_loader_thread_release();
				function_destroy(f);
				return 1;
			}
		}
	}

	py_loader_thread_release();
	return 0;
}

int py_loader_impl_discover(struct loader_impl_type *impl, loader_handle handle, struct context_type *ctx)
{
	struct loader_impl_py_handle_type *py_handle = (struct loader_impl_py_handle_type *)handle;

	for (size_t iterator = 0; iterator < py_handle->size; ++iterator)
	{
		if (py_loader_impl_discover_module(impl, py_handle->modules[iterator].instance, ctx) != 0)
		{
			log_write("metacall", LOG_LEVEL_ERROR, "Introspection module discovering error #%" PRIuS " <%p>", iterator, (void *)py_handle->modules[iterator].instance);

			return 1;
		}
	}

	return 0;
}

void py_loader_impl_error_print(struct loader_impl_py_type *py_impl)
{
	static const char error_format_str[] = "Python %s: %s\n%s";
	static const char separator_str[] = "";
	static const char traceback_not_found[] = "Traceback not available";
	PyObject *type = NULL, *value = NULL, *traceback = NULL;
	PyObject *type_str_obj = NULL, *value_str_obj = NULL, *traceback_str_obj = NULL;
	PyObject *traceback_list = NULL, *separator = NULL;
	const char *type_str = NULL, *value_str = NULL, *traceback_str = NULL;

	PyErr_Fetch(&type, &value, &traceback);

	type_str_obj = PyObject_Str(type);
	value_str_obj = PyObject_Str(value);
	traceback_list = PyObject_CallFunctionObjArgs(py_impl->traceback_format_exception, type, value, traceback, NULL);

#if PY_MAJOR_VERSION == 2
	separator = PyString_FromString(separator_str);

	traceback_str_obj = PyString_Join(separator, traceback_list);

	type_str = PyString_AsString(type_str_obj);
	value_str = PyString_AsString(value_str_obj);
	traceback_str = traceback_str_obj ? PyString_AsString(traceback_str_obj) : NULL;
#elif PY_MAJOR_VERSION == 3
	separator = PyUnicode_FromString(separator_str);

	traceback_str_obj = PyUnicode_Join(separator, traceback_list);

	type_str = PyUnicode_AsUTF8(type_str_obj);
	value_str = PyUnicode_AsUTF8(value_str_obj);
	traceback_str = traceback_str_obj ? PyUnicode_AsUTF8(traceback_str_obj) : NULL;
#endif

	log_write("metacall", LOG_LEVEL_ERROR, error_format_str, type_str, value_str, traceback_str ? traceback_str : traceback_not_found);

	Py_DecRef(type_str_obj);
	Py_DecRef(value_str_obj);
	Py_DecRef(traceback_list);
	Py_DecRef(separator);
	Py_DecRef(traceback_str_obj);

	PyErr_Restore(type, value, traceback);
}

struct value_type *py_loader_impl_throwable_value(struct loader_impl_py_type *py_impl)
{
	PyObject *type_obj = NULL, *value_obj = NULL, *traceback_obj = NULL;

	PyErr_Fetch(&type_obj, &value_obj, &traceback_obj);

	struct value_type *v = py_loader_impl_exception_value(py_impl, type_obj, value_obj, traceback_obj);

	PyErr_Clear();

	/* The exception has been raised in Python, so it is returned as a throwable */
	struct throwable_type *th = throwable_create(v);

	return value_create_throwable(th);
}

struct value_type *py_loader_impl_exception_value(struct loader_impl_py_type *py_impl, PyObject *type_obj, PyObject *value_obj, PyObject *traceback_obj)
{
	static const char separator_str[] = "";
	static const char traceback_not_found[] = "Traceback not available";
	PyObject *value_str_obj, *traceback_str_obj;
	PyObject *traceback_list, *separator;
	const char *type_str, *value_str, *traceback_str;
	struct value_type *ret = NULL;

	value_str_obj = PyObject_Str(value_obj);

	traceback_list = PyObject_CallFunctionObjArgs(py_impl->traceback_format_exception, type_obj, value_obj, traceback_obj, NULL);

#if PY_MAJOR_VERSION == 2
	separator = PyString_FromString(separator_str);

	traceback_str_obj = PyString_Join(separator, traceback_list);

	value_str = PyString_AsString(value_str_obj);
	traceback_str = traceback_str_obj ? PyString_AsString(traceback_str_obj) : NULL;
#elif PY_MAJOR_VERSION == 3
	separator = PyUnicode_FromString(separator_str);

	traceback_str_obj = PyUnicode_Join(separator, traceback_list);

	type_str = PyExceptionClass_Name(type_obj);
	value_str = PyUnicode_AsUTF8(value_str_obj);
	traceback_str = traceback_str_obj ? PyUnicode_AsUTF8(traceback_str_obj) : NULL;
#endif

	struct exception_type *ex = exception_create_const(value_str, type_str, 0, traceback_str ? traceback_str : traceback_not_found);

	ret = value_create_exception(ex);

	Py_DecRef(value_str_obj);
	Py_DecRef(traceback_list);
	Py_DecRef(separator);
	Py_DecRef(traceback_str_obj);

	return ret;
}

#if DEBUG_ENABLED && DEBUG_PRINT_ENABLED
	#if (defined(__ADDRESS_SANITIZER__) || defined(__MEMORY_SANITIZER__))
void py_loader_impl_gc_print(struct loader_impl_py_type *py_impl)
{
	static const char garbage_format_str[] = "Python Garbage Collector:\n%s";
	PyObject *garbage_repr, *garbage_list = PyObject_GetAttrString(py_impl->gc_module, "garbage");
	const char *garbage_str;

	if (garbage_list == NULL)
	{
		goto error_garbage_list;
	}

	garbage_repr = PyObject_Repr(garbage_list);

	if (garbage_repr == NULL)
	{
		goto error_garbage_repr;
	}

	garbage_str = PyUnicode_AsUTF8(garbage_repr);

	if (garbage_str == NULL)
	{
		goto error_garbage_str;
	}

	log_write("metacall", LOG_LEVEL_DEBUG, garbage_format_str, garbage_str);

error_garbage_str:
	Py_DecRef(garbage_repr);
error_garbage_repr:
	Py_DecRef(garbage_list);
error_garbage_list:
	if (PyErr_Occurred() != NULL)
	{
		py_loader_impl_error_print(py_impl);
	}
}
	#endif

void py_loader_impl_sys_path_print(PyObject *sys_path_list)
{
	static const char sys_path_format_str[] = "Python System Paths:\n%s";
	static const char separator_str[] = "\n";

	PyObject *separator, *sys_path_str_obj;

	const char *sys_path_str = NULL;

	#if PY_MAJOR_VERSION == 2
	separator = PyString_FromString(separator_str);

	sys_path_str_obj = PyString_Join(separator, sys_path_list);

	sys_path_str = PyString_AsString(sys_path_str_obj);
	#elif PY_MAJOR_VERSION == 3
	separator = PyUnicode_FromString(separator_str);

	sys_path_str_obj = PyUnicode_Join(separator, sys_path_list);

	sys_path_str = PyUnicode_AsUTF8(sys_path_str_obj);
	#endif

	log_write("metacall", LOG_LEVEL_DEBUG, sys_path_format_str, sys_path_str);

	Py_DecRef(sys_path_str_obj);
	Py_DecRef(separator);
}
#endif

int py_loader_impl_finalize(struct loader_impl_py_type *py_impl, const int host)
{
	if (Py_IsInitialized() != 0)
	{
		if (PyErr_Occurred() != NULL)
		{
			py_loader_impl_error_print(py_impl);
		}

		if (host == 0)
		{
#if PY_MAJOR_VERSION == 3 && PY_MINOR_VERSION >= 6
			if (Py_FinalizeEx() != 0)
			{
				log_write("metacall", LOG_LEVEL_DEBUG, "Error when executing Py_FinalizeEx");
				return 1;
			}
#else
			Py_Finalize();
#endif
		}
	}

	return 0;
}

int py_loader_impl_destroy(struct loader_impl_type *impl)
{
	const int host = loader_impl_get_option_host(impl);
	struct loader_impl_py_type *py_impl = loader_impl_get(impl);
	int result = 0;

	if (py_impl == NULL)
	{
		return 1;
	}

	/* Destroy children loaders */
	loader_unload_children(impl);

	/* If we are on host, the GIL is already acquired, so we skip it */
	if (host == 0)
	{
		py_loader_thread_acquire();
	}

	/* Stop event loop for async calls */
	{
		PyObject *args_tuple = PyTuple_New(1);
		Py_IncRef(py_impl->asyncio_loop);
		PyTuple_SetItem(args_tuple, 0, py_impl->asyncio_loop);
		PyObject *stop_result = PyObject_Call(py_impl->thread_background_stop, args_tuple, NULL);
		Py_DecRef(args_tuple);

		if (stop_result == NULL)
		{
			py_loader_impl_error_print(py_impl);
		}
		else
		{
			Py_DecRef(stop_result);
		}

		py_loader_thread_release();

		threading_thread_join(&py_impl->asyncio_thread, NULL);

		threading_thread_destroy(&py_impl->asyncio_thread);

		py_loader_thread_acquire();
	}

	/* Delete all the objects from the destructors of the other threads */
	py_loader_thread_destroy();

	/* Release the classes indexed by Python type while the runtime is still alive */
	py_loader_impl_class_cache_destroy(py_impl);

	/* Destroy all Python loader objects */
	Py_DecRef(py_impl->inspect_signature);
	Py_DecRef(py_impl->inspect_getattr_static);
	Py_DecRef(py_impl->inspect_getfullargspec);
	Py_DecRef(py_impl->inspect_ismethod);
	Py_DecRef(py_impl->inspect_isclass);
	Py_DecRef(py_impl->inspect_module);
	Py_DecRef(py_impl->builtins_module);
	Py_DecRef(py_impl->traceback_format_exception);
	Py_DecRef(py_impl->traceback_module);
	Py_DecRef(py_impl->import_function);
	Py_DecRef(py_impl->import_module);

	Py_DecRef(py_impl->asyncio_iscoroutinefunction);
	Py_DecRef(py_impl->asyncio_get_running_loop);
	Py_DecRef(py_impl->asyncio_loop);
	Py_DecRef(py_impl->asyncio_module);
	Py_DecRef(py_impl->py_task_callback_handler);
	Py_DecRef(py_impl->thread_background_future_check);
	Py_DecRef(py_impl->thread_background_future_create);
	Py_DecRef(py_impl->thread_background_future_resolve);
	Py_DecRef(py_impl->thread_background_future_reject);
	Py_DecRef(py_impl->thread_background_module);
	Py_DecRef(py_impl->thread_background_start);
	Py_DecRef(py_impl->thread_background_run);
	Py_DecRef(py_impl->thread_background_send);
	Py_DecRef(py_impl->thread_background_stop);
	Py_DecRef(py_impl->thread_background_register_atexit);

#if DEBUG_ENABLED && DEBUG_PRINT_ENABLED
	{
	#if (defined(__ADDRESS_SANITIZER__) || defined(__MEMORY_SANITIZER__))
		py_loader_impl_gc_print(py_impl);
	#endif
		Py_DecRef(py_impl->gc_set_debug);
		Py_DecRef(py_impl->gc_debug_leak);
		Py_DecRef(py_impl->gc_debug_stats);
		Py_DecRef(py_impl->gc_module);
	}
#endif

	/* Destroy Python runtime itself (only when it is not the host) */
	result = py_loader_impl_finalize(py_impl, host);

	/* Destroy the class and object caches after finalizing, so the types and objects released during finalization can still remove their entries */
	py_loader_impl_class_type_destroy();
	py_loader_impl_object_type_destroy();

	free(py_impl);

	return result;
}
