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

#include <metacall/metacall.h>

#include <py_loader/py_loader_dict.h>
#include <py_loader/py_loader_impl.h>
#include <py_loader/py_loader_port.h>
#include <py_loader/py_loader_symbol_fallback.h>
#include <py_loader/py_loader_threading.h>

#include <loader/loader.h>

static const loader_tag py_loader_tag = "py";

static PyObject *py_loader_port_load_from_file_impl(PyObject *self, PyObject *args, struct loader_handle_impl_type **handle)
{
	static const char format[] = "OO:metacall_load_from_file";
	PyObject *tag, *paths, *result = NULL;
	char *tag_str, **paths_str;
	Py_ssize_t tag_length = 0;
	size_t paths_size, iterator, alloc_iterator;

	(void)self;

	/* Parse arguments */
	if (!PyArg_ParseTuple(args, (char *)format, &tag, &paths))
	{
		PyErr_SetString(PyExc_TypeErrorPtr(), "Invalid number of arguments, use it like: metacall_load_from_file('node', ['script.js']);");
		return Py_ReturnFalse();
	}

#if PY_MAJOR_VERSION == 2
	if (!PyString_Check(tag))
#elif PY_MAJOR_VERSION == 3
	if (!PyUnicode_Check(tag))
#endif
	{
		PyErr_SetString(PyExc_TypeErrorPtr(), "Invalid parameter type in first argument (a string indicating the tag of the loader must be used: 'node', 'rb', 'ts', 'cs', 'js', 'cob'...)");
		return Py_ReturnFalse();
	}

	if (!PyList_Check(paths))
	{
		PyErr_SetString(PyExc_TypeErrorPtr(), "Invalid parameter type in second argument (a list of strings indicating the paths must be used)");
		return Py_ReturnFalse();
	}

	paths_size = PyList_Size(paths);

	if (paths_size == 0)
	{
		PyErr_SetString(PyExc_TypeErrorPtr(), "At least one path must be included in the paths list");
		return Py_ReturnFalse();
	}

/* Convert tag from unicode into a string */
#if PY_MAJOR_VERSION == 2
	{
		if (PyString_AsStringAndSize(tag, &tag_str, &tag_length) == -1)
		{
			tag_str = NULL;
		}
	}
#elif PY_MAJOR_VERSION == 3
	{
		tag_str = (char *)PyUnicode_AsUTF8AndSize(tag, &tag_length);
	}
#endif

	if (tag_str == NULL)
	{
		PyErr_SetString(PyExc_TypeErrorPtr(), "Invalid tag string conversion");
		return Py_ReturnFalse();
	}

	/* Convert paths list into an array of strings */
	paths_str = (char **)malloc(sizeof(char *) * paths_size);

	if (paths_str == NULL)
	{
		PyErr_SetString(PyExc_ValueErrorPtr(), "Invalid argument allocation");
		return Py_ReturnFalse();
	}

	for (iterator = 0; iterator < paths_size; ++iterator)
	{
		PyObject *path = PyList_GetItem(paths, iterator);

		int check_path =
#if PY_MAJOR_VERSION == 2
			PyString_Check(path);
#elif PY_MAJOR_VERSION == 3
			PyUnicode_Check(path);
#endif

		if (check_path != 0)
		{
			char *str = NULL;
			Py_ssize_t length = 0;

#if PY_MAJOR_VERSION == 2
			{
				if (PyString_AsStringAndSize(path, &str, &length) == -1)
				{
					str = NULL;
				}
			}
#elif PY_MAJOR_VERSION == 3
			{
				str = (char *)PyUnicode_AsUTF8AndSize(path, &length);
			}
#endif

			if (str == NULL)
			{
				PyErr_SetString(PyExc_TypeErrorPtr(), "Invalid path string conversion");
				result = Py_ReturnFalse();
				goto clear;
			}

			paths_str[iterator] = (char *)malloc(sizeof(char) * (length + 1));

			if (paths_str[iterator] == NULL)
			{
				PyErr_SetString(PyExc_ValueErrorPtr(), "Invalid string path allocation");
				result = Py_ReturnFalse();
				goto clear;
			}

			memcpy(paths_str[iterator], str, length);

			paths_str[iterator][length] = '\0';
		}
	}

	py_loader_thread_release();

	/* Execute the load from file call */
	int ret = metacall_load_from_file(tag_str, (const char **)paths_str, paths_size, handle);

	py_loader_thread_acquire();

	if (ret != 0)
	{
		result = handle == NULL ? Py_ReturnFalse() : Py_ReturnNone();
		goto clear;
	}
	else
	{
		if (handle != NULL)
		{
			struct loader_impl_type *impl = loader_get_impl(py_loader_tag);

			struct value_type *exports = metacall_handle_export(*handle);

			if (py_loader_impl_value_to_capi(impl, value_type_id(exports), exports, &result) != 0)
			{
				py_loader_impl_exception_log(result);
				metacall_value_destroy(exports);
				result = Py_ReturnNone();
			}
			else
			{
				PyObject *wrapper = py_loader_impl_finalizer_wrap_dict(result, exports);

				if (wrapper == NULL)
				{
					Py_DecRef(result);
					result = Py_ReturnNone();
				}
				else
				{
					result = wrapper;
				}
			}
		}
		else
		{
			result = Py_ReturnTrue();
		}
	}

clear:
	for (alloc_iterator = 0; alloc_iterator < iterator; ++alloc_iterator)
	{
		free(paths_str[alloc_iterator]);
	}

	free(paths_str);

	return result;
}

static PyObject *py_loader_port_load_from_file(PyObject *self, PyObject *args)
{
	return py_loader_port_load_from_file_impl(self, args, NULL);
}

static PyObject *py_loader_port_load_from_file_export(PyObject *self, PyObject *args)
{
	struct loader_handle_impl_type *handle = NULL;
	return py_loader_port_load_from_file_impl(self, args, &handle);
}

static PyObject *py_loader_port_load_from_package_impl(PyObject *self, PyObject *args, struct loader_handle_impl_type **handle)
{
	static const char format[] = "OO:metacall_load_from_package";
	PyObject *tag, *path, *result = NULL;
	char *tag_str, *path_str;
	Py_ssize_t tag_length = 0;

	(void)self;

	/* Parse arguments */
	if (!PyArg_ParseTuple(args, (char *)format, &tag, &path))
	{
		PyErr_SetString(PyExc_TypeErrorPtr(), "Invalid number of arguments, use it like: metacall_load_from_package('cs', ['file.dll']);");
		return Py_ReturnFalse();
	}

#if PY_MAJOR_VERSION == 2
	if (!PyString_Check(tag))
#elif PY_MAJOR_VERSION == 3
	if (!PyUnicode_Check(tag))
#endif
	{
		PyErr_SetString(PyExc_TypeErrorPtr(), "Invalid parameter type in first argument (a string indicating the tag of the loader must be used: 'node', 'rb', 'ts', 'cs', 'js', 'cob'...)");
		return Py_ReturnFalse();
	}

#if PY_MAJOR_VERSION == 2
	if (!PyString_Check(path))
#elif PY_MAJOR_VERSION == 3
	if (!PyUnicode_Check(path))
#endif
	{
		PyErr_SetString(PyExc_TypeErrorPtr(), "Invalid parameter type in second argument (a string indicating the path must be used)");
		return Py_ReturnFalse();
	}

/* Convert tag from unicode into a string */
#if PY_MAJOR_VERSION == 2
	{
		if (PyString_AsStringAndSize(tag, &tag_str, &tag_length) == -1)
		{
			tag_str = NULL;
		}
	}
#elif PY_MAJOR_VERSION == 3
	{
		tag_str = (char *)PyUnicode_AsUTF8AndSize(tag, &tag_length);
	}
#endif

	if (tag_str == NULL)
	{
		PyErr_SetString(PyExc_TypeErrorPtr(), "Invalid tag string conversion");
		return Py_ReturnFalse();
	}

#if PY_MAJOR_VERSION == 2
	PyString_Check(path);
#elif PY_MAJOR_VERSION == 3
	PyUnicode_Check(path);
#endif

	Py_ssize_t length = 0;
#if PY_MAJOR_VERSION == 2
	{
		if (PyString_AsStringAndSize(path, &path_str, &length) == -1)
		{
			path_str = NULL;
		}
	}
#elif PY_MAJOR_VERSION == 3
	{
		path_str = (char *)PyUnicode_AsUTF8AndSize(path, &length);
	}
#endif

	if (path_str == NULL)
	{
		PyErr_SetString(PyExc_TypeErrorPtr(), "Invalid path string conversion");
		return Py_ReturnFalse();
	}

	py_loader_thread_release();

	/* Execute the load from package call */
	int ret = metacall_load_from_package(tag_str, path_str, handle);

	py_loader_thread_acquire();

	if (ret != 0)
	{
		result = handle == NULL ? Py_ReturnFalse() : Py_ReturnNone();
	}
	else
	{
		if (handle != NULL)
		{
			struct loader_impl_type *impl = loader_get_impl(py_loader_tag);

			struct value_type *exports = metacall_handle_export(*handle);

			if (py_loader_impl_value_to_capi(impl, value_type_id(exports), exports, &result) != 0)
			{
				py_loader_impl_exception_log(result);
				metacall_value_destroy(exports);
				result = Py_ReturnNone();
			}
			else
			{
				PyObject *wrapper = py_loader_impl_finalizer_wrap_dict(result, exports);

				if (wrapper == NULL)
				{
					Py_DecRef(result);
					result = Py_ReturnNone();
				}
				else
				{
					result = wrapper;
				}
			}
		}
		else
		{
			result = Py_ReturnTrue();
		}
	}

	return result;
}

static PyObject *py_loader_port_load_from_package(PyObject *self, PyObject *args)
{
	return py_loader_port_load_from_package_impl(self, args, NULL);
}

static PyObject *py_loader_port_load_from_package_export(PyObject *self, PyObject *args)
{
	struct loader_handle_impl_type *handle = NULL;
	return py_loader_port_load_from_package_impl(self, args, &handle);
}

static PyObject *py_loader_port_load_from_package_ex(PyObject *self, PyObject *args)
{
	static const char format[] = "OOO:metacall_load_from_package_ex";
	PyObject *tag, *path, *options, *result = NULL;
	char *tag_str, *path_str;
	Py_ssize_t tag_length = 0;
	Py_ssize_t path_length = 0;

	(void)self;

	/* Parse arguments */
	if (!PyArg_ParseTuple(args, (char *)format, &tag, &path, &options))
	{
		PyErr_SetString(PyExc_TypeErrorPtr(), "Invalid number of arguments, use it like: metacall_load_from_package_ex('c', 'lib', { ... });");
		return Py_ReturnNone();
	}

#if PY_MAJOR_VERSION == 2
	if (!PyString_Check(tag))
#elif PY_MAJOR_VERSION == 3
	if (!PyUnicode_Check(tag))
#endif
	{
		PyErr_SetString(PyExc_TypeErrorPtr(), "Invalid parameter type in first argument (a string indicating the tag of the loader must be used: 'node', 'rb', 'ts', 'cs', 'js', 'cob'...)");
		return Py_ReturnNone();
	}

#if PY_MAJOR_VERSION == 2
	if (!PyString_Check(path))
#elif PY_MAJOR_VERSION == 3
	if (!PyUnicode_Check(path))
#endif
	{
		PyErr_SetString(PyExc_TypeErrorPtr(), "Invalid parameter type in second argument (a string indicating the path must be used)");
		return Py_ReturnNone();
	}

	/* Convert tag from unicode into a string */
#if PY_MAJOR_VERSION == 2
	{
		if (PyString_AsStringAndSize(tag, &tag_str, &tag_length) == -1)
		{
			tag_str = NULL;
		}
	}
#elif PY_MAJOR_VERSION == 3
	{
		tag_str = (char *)PyUnicode_AsUTF8AndSize(tag, &tag_length);
	}
#endif

	if (tag_str == NULL)
	{
		PyErr_SetString(PyExc_TypeErrorPtr(), "Invalid tag string conversion");
		return Py_ReturnNone();
	}

#if PY_MAJOR_VERSION == 2
	{
		if (PyString_AsStringAndSize(path, &path_str, &path_length) == -1)
		{
			path_str = NULL;
		}
	}
#elif PY_MAJOR_VERSION == 3
	{
		path_str = (char *)PyUnicode_AsUTF8AndSize(path, &path_length);
	}
#endif

	if (path_str == NULL)
	{
		PyErr_SetString(PyExc_TypeErrorPtr(), "Invalid path string conversion");
		return Py_ReturnNone();
	}

	/* Convert the options PyObject (dict/map) into a metacall value */
	struct loader_impl_type *impl = loader_get_impl(py_loader_tag);
	struct value_type *data = py_loader_impl_capi_to_value(impl, options, py_loader_impl_capi_to_value_type(impl, options));

	struct loader_handle_impl_type *handle = NULL;

	py_loader_thread_release();

	/* Execute the extended load from package call */
	int ret = metacall_load_from_package_ex(tag_str, path_str, &handle, data);

	py_loader_thread_acquire();

	metacall_value_destroy(data);

	if (ret != 0)
	{
		return Py_ReturnNone();
	}

	struct value_type *exports = metacall_handle_export(handle);

	if (py_loader_impl_value_to_capi(impl, value_type_id(exports), exports, &result) != 0)
	{
		py_loader_impl_exception_log(result);
		metacall_value_destroy(exports);
		return Py_ReturnNone();
	}

	PyObject *wrapper = py_loader_impl_finalizer_wrap_dict(result, exports);

	if (wrapper == NULL)
	{
		Py_DecRef(result);
		return Py_ReturnNone();
	}

	return wrapper;
}

static PyObject *py_loader_port_load_from_memory(PyObject *self, PyObject *args)
{
	static const char format[] = "OO:metacall_load_from_memory";
	PyObject *tag, *buffer;
	char *tag_str, *buffer_str;
	Py_ssize_t buffer_length = 0, tag_length = 0;

	(void)self;

	/* Parse arguments */
	if (!PyArg_ParseTuple(args, (char *)format, &tag, &buffer))
	{
		PyErr_SetString(PyExc_TypeErrorPtr(), "Invalid number of arguments, use it like: metacall_load_from_memory('node', 'console.log(\"hello\")');");
		return Py_ReturnFalse();
	}

#if PY_MAJOR_VERSION == 2
	if (!PyString_Check(tag))
#elif PY_MAJOR_VERSION == 3
	if (!PyUnicode_Check(tag))
#endif
	{
		PyErr_SetString(PyExc_TypeErrorPtr(), "Invalid parameter type in first argument (a string indicating the tag of the loader must be used: 'node', 'rb', 'ts', 'cs', 'js', 'cob'...)");
		return Py_ReturnFalse();
	}

#if PY_MAJOR_VERSION == 2
	if (!PyString_Check(buffer))
#elif PY_MAJOR_VERSION == 3
	if (!PyUnicode_Check(buffer))
#endif
	{
		PyErr_SetString(PyExc_TypeErrorPtr(), "Invalid parameter type in second argument (a string indicating the tag of the loader must be used: 'console.log(\"hello\")')");
		return Py_ReturnFalse();
	}

/* Convert tag from unicode into a string */
#if PY_MAJOR_VERSION == 2
	{
		if (PyString_AsStringAndSize(tag, &tag_str, &tag_length) == -1)
		{
			tag_str = NULL;
		}
	}
#elif PY_MAJOR_VERSION == 3
	{
		tag_str = (char *)PyUnicode_AsUTF8AndSize(tag, &tag_length);
	}
#endif

	if (tag_str == NULL)
	{
		PyErr_SetString(PyExc_TypeErrorPtr(), "Invalid tag string conversion");
		return Py_ReturnFalse();
	}

/* Convert buffer from unicode into a string */
#if PY_MAJOR_VERSION == 2
	{
		if (PyString_AsStringAndSize(buffer, &buffer_str, &buffer_length) == -1)
		{
			buffer_str = NULL;
		}
	}
#elif PY_MAJOR_VERSION == 3
	{
		buffer_str = (char *)PyUnicode_AsUTF8AndSize(buffer, &buffer_length);
	}
#endif

	if (buffer_str == NULL)
	{
		PyErr_SetString(PyExc_TypeErrorPtr(), "Invalid buffer string conversion");
		return Py_ReturnFalse();
	}

	/* Execute the load from memory call */
	{
		py_loader_thread_release();

		int ret = metacall_load_from_memory(tag_str, (const char *)buffer_str, buffer_length + 1, NULL);

		py_loader_thread_acquire();

		if (ret != 0)
		{
			return Py_ReturnFalse();
		}
	}

	return Py_ReturnTrue();
}

static PyObject *py_loader_port_invoke(PyObject *self, PyObject *var_args)
{
	PyObject *name, *result = NULL;
	char *name_str;
	Py_ssize_t name_length = 0;
	struct value_type **value_args = NULL;
	size_t args_size = 0, args_count;
	Py_ssize_t var_args_size;
	struct loader_impl_type *impl;

	(void)self;

	/* Obtain Python loader implementation */
	impl = loader_get_impl(py_loader_tag);

	var_args_size = PyTuple_Size(var_args);

	if (var_args_size == 0)
	{
		PyErr_SetString(PyExc_TypeErrorPtr(), "Invalid number of arguments, use it like: metacall('function_name', 'asd', 123, [7, 4]);");
		return Py_ReturnNone();
	}

	name = PyTuple_GetItem(var_args, 0);

#if PY_MAJOR_VERSION == 2
	{
		if (!(PyString_Check(name) && PyString_AsStringAndSize(name, &name_str, &name_length) != -1))
		{
			name_str = NULL;
		}
	}
#elif PY_MAJOR_VERSION == 3
	{
		name_str = PyUnicode_Check(name) ? (char *)PyUnicode_AsUTF8AndSize(name, &name_length) : NULL;
	}
#endif

	if (name_str == NULL)
	{
		PyErr_SetString(PyExc_TypeErrorPtr(), "Invalid function name string conversion, first parameter must be a string");
		return Py_ReturnNone();
	}

	/* Get variable arguments length */
	args_size = var_args_size - 1;

	/* Allocate arguments */
	if (args_size != 0)
	{
		value_args = (struct value_type **)malloc(args_size * sizeof(struct value_type *));

		if (value_args == NULL)
		{
			PyErr_SetString(PyExc_ValueErrorPtr(), "Invalid argument allocation");
			return Py_ReturnNone();
		}

		/* Parse variable arguments */
		for (args_count = 0; args_count < args_size; ++args_count)
		{
			PyObject *element = PyTuple_GetItem(var_args, args_count + 1);

			value_args[args_count] = py_loader_impl_capi_to_value(impl, element, py_loader_impl_capi_to_value_type(impl, element));
		}
	}

	/* Execute the invocation */
	{
		struct value_type *ret;

		py_loader_thread_release();

		if (value_args != NULL)
		{
			ret = metacallv_s(name_str, value_args, args_size);
		}
		else
		{
			ret = metacallv_s(name_str, metacall_null_args, 0);
		}

		py_loader_thread_acquire();

		if (ret == NULL)
		{
			result = Py_ReturnNone();
			goto clear;
		}

		int status = py_loader_impl_value_to_capi(impl, value_type_id(ret), ret, &result);

		py_loader_thread_release();
		value_type_destroy(ret);
		py_loader_thread_acquire();

		if (status != 0)
		{
			py_loader_impl_exception_log(result);
			result = Py_ReturnNone();
			goto clear;
		}
	}

clear:
	if (value_args != NULL)
	{
		py_loader_thread_release();

		for (args_count = 0; args_count < args_size; ++args_count)
		{
			value_type_destroy(value_args[args_count]);
		}

		py_loader_thread_acquire();

		free(value_args);
	}

	return result;
}

static struct value_type *py_loader_port_await_settle(struct value_type *result, void *data, int rejected)
{
	struct loader_impl_type *impl = loader_get_impl(py_loader_tag);
	struct loader_impl_py_type *py_impl = loader_impl_get(impl);
	PyObject *loop_future = (PyObject *)data;
	PyObject *loop, *future, *py_result;

	py_loader_thread_acquire();

	loop = PyTuple_GetItem(loop_future, 0);
	future = PyTuple_GetItem(loop_future, 1);

	int status = py_loader_impl_value_to_capi(impl, value_type_id(result), result, &py_result);

	if (status != 0)
	{
		rejected = 1;

		if (py_result == NULL)
		{
			py_result = Py_ReturnNone();
		}
	}

	/* The future belongs to the caller loop, so it is settled with call_soon_threadsafe from any thread */
	if (rejected == 0)
	{
		py_loader_impl_future_resolve(py_impl, loop, future, py_result);
	}
	else
	{
		/* set_exception requires an exception instance, so wrap the rejected value */
		PyObject *exception = PyExceptionInstance_Check(py_result) ? py_result : PyObject_CallFunctionObjArgs(PyExc_RuntimeErrorPtr(), py_result, NULL);

		if (exception == NULL)
		{
			PyErr_Print();
		}
		else
		{
			py_loader_impl_future_reject(py_impl, loop, future, exception);

			if (exception != py_result)
			{
				Py_DecRef(exception);
			}
		}
	}

	Py_DecRef(py_result);
	Py_DecRef(loop_future);

	py_loader_thread_release();

	return NULL;
}

static struct value_type *py_loader_port_await_resolve(struct value_type *result, void *data)
{
	return py_loader_port_await_settle(result, data, 0);
}

static struct value_type *py_loader_port_await_reject(struct value_type *result, void *data)
{
	return py_loader_port_await_settle(result, data, 1);
}

static PyObject *py_loader_port_await(PyObject *self, PyObject *var_args)
{
	PyObject *name, *result = NULL;
	char *name_str;
	Py_ssize_t name_length = 0;
	struct value_type **value_args = NULL;
	size_t args_size = 0, args_count;
	Py_ssize_t var_args_size;
	struct loader_impl_type *impl;

	(void)self;

	/* Obtain Python loader implementation */
	impl = loader_get_impl(py_loader_tag);

	var_args_size = PyTuple_Size(var_args);

	if (var_args_size == 0)
	{
		PyErr_SetString(PyExc_TypeErrorPtr(), "Invalid number of arguments, use it like: metacall_await('function_name', 'asd', 123, [7, 4]);");
		return Py_ReturnNone();
	}

	name = PyTuple_GetItem(var_args, 0);

#if PY_MAJOR_VERSION == 2
	{
		if (!(PyString_Check(name) && PyString_AsStringAndSize(name, &name_str, &name_length) != -1))
		{
			name_str = NULL;
		}
	}
#elif PY_MAJOR_VERSION == 3
	{
		name_str = PyUnicode_Check(name) ? (char *)PyUnicode_AsUTF8AndSize(name, &name_length) : NULL;
	}
#endif

	if (name_str == NULL)
	{
		PyErr_SetString(PyExc_TypeErrorPtr(), "Invalid function name string conversion, first parameter must be a string");
		return Py_ReturnNone();
	}

	/* Get variable arguments length */
	args_size = var_args_size - 1;

	/* Allocate arguments */
	if (args_size != 0)
	{
		value_args = (struct value_type **)malloc(args_size * sizeof(struct value_type *));

		if (value_args == NULL)
		{
			PyErr_SetString(PyExc_ValueErrorPtr(), "Invalid argument allocation");
			return Py_ReturnNone();
		}

		/* Parse variable arguments */
		for (args_count = 0; args_count < args_size; ++args_count)
		{
			PyObject *element = PyTuple_GetItem(var_args, args_count + 1);

			value_args[args_count] = py_loader_impl_capi_to_value(impl, element, py_loader_impl_capi_to_value_type(impl, element));
		}
	}

	/* Execute the await */
	{
		struct loader_impl_py_type *py_impl = loader_impl_get(impl);
		PyObject *loop, *loop_future;
		struct value_type *ret;

		/* The future is created in the caller loop so it can be awaited from there, it raises if there is no running loop */
		loop = py_loader_impl_get_running_loop(py_impl);

		if (loop == NULL)
		{
			goto clear;
		}

		result = py_loader_impl_future_create(py_impl, loop);

		if (result == NULL)
		{
			Py_DecRef(loop);
			goto clear;
		}

		/* This tuple is owned by the callbacks, they release it once the future is settled */
		loop_future = PyTuple_Pack(2, loop, result);
		Py_DecRef(loop);

		if (loop_future == NULL)
		{
			Py_DecRef(result);
			result = NULL;
			goto clear;
		}

		py_loader_thread_release();

		ret = metacall_await_s(name_str, value_args != NULL ? value_args : metacall_null_args, args_size, &py_loader_port_await_resolve, &py_loader_port_await_reject, loop_future);

		py_loader_thread_acquire();

		if (ret == NULL)
		{
			/* The callbacks will not be called, release the tuple and the future */
			Py_DecRef(loop_future);
			Py_DecRef(result);
			result = NULL;
			PyErr_Format(PyExc_RuntimeErrorPtr(), "Failed to await the function '%s'", name_str);
			goto clear;
		}

		/* The future is settled through the callbacks, so the returned value is not needed */
		py_loader_thread_release();
		value_type_destroy(ret);
		py_loader_thread_acquire();
	}

clear:
	if (value_args != NULL)
	{
		py_loader_thread_release();

		for (args_count = 0; args_count < args_size; ++args_count)
		{
			value_type_destroy(value_args[args_count]);
		}

		py_loader_thread_acquire();

		free(value_args);
	}

	return result;
}

static PyObject *py_loader_port_inspect(PyObject *self, PyObject *args)
{
	PyObject *result = NULL;
	size_t size = 0;
	char *result_str = NULL, *inspect_str = NULL;
	metacall_allocator_std_t std_ctx = { &malloc, &realloc, &free };

	/* Create the allocator */
	void *allocator = metacall_allocator_create(METACALL_ALLOCATOR_STD, (void *)&std_ctx);

	(void)self;
	(void)args;

	py_loader_thread_release();

	/* Retrieve inspect data */
	result_str = inspect_str = metacall_inspect(&size, allocator);

	py_loader_thread_acquire();

	if (inspect_str == NULL || size == 0)
	{
		static const char empty[] = "{}";

		result_str = (char *)empty;
		size = sizeof(empty);

		PyErr_SetString(PyExc_ValueErrorPtr(), "Inspect returned an invalid size or string");
	}

#if PY_MAJOR_VERSION == 2
	result = PyString_FromStringAndSize(result_str, (Py_ssize_t)(size - 1));
#elif PY_MAJOR_VERSION == 3
	result = PyUnicode_FromStringAndSize(result_str, (Py_ssize_t)(size - 1));
#endif

	if (inspect_str != NULL)
	{
		metacall_allocator_free(allocator, inspect_str);
	}

	metacall_allocator_destroy(allocator);

	return result;
}

static PyObject *py_loader_port_value_create_ptr(PyObject *self, PyObject *args)
{
	static const char format[] = "O:metacall_value_create_ptr";
	PyObject *pointer;

	(void)self;

	/* Parse arguments */
	if (!PyArg_ParseTuple(args, (char *)format, &pointer))
	{
		PyErr_SetString(PyExc_TypeErrorPtr(), "Invalid number of arguments, use it like: metacall_value_create_ptr(None); or metacall_value_create_ptr(previous_allocated_ptr);");
		return Py_ReturnNone();
	}

	if (!PyCapsule_CheckExact(pointer) && pointer != Py_NonePtr())
	{
		PyErr_SetString(PyExc_TypeErrorPtr(), "Invalid parameter type in first argument must be None or a PyCapsule (i.e a previously allocated pointer)");
		return Py_ReturnNone();
	}

	if (pointer == Py_NonePtr())
	{
		return py_loader_impl_capsule_new_null();
	}
	else
	{
		/* Get capsule pointer */
		const char *name = PyCapsule_GetName(pointer);
		void *pointer_addr = PyCapsule_GetPointer(pointer, name);

		/* Return a copy of the capsule */
		return PyCapsule_New(pointer_addr, name, NULL);
	}
}

static const char py_loader_capsule_reference_id[] = "__metacall_capsule_reference__";

static void py_loader_port_value_reference_destroy(PyObject *capsule)
{
	struct value_type *v = PyCapsule_GetPointer(capsule, py_loader_capsule_reference_id);

	metacall_value_destroy(v);
}

static PyObject *py_loader_port_value_reference(PyObject *self, PyObject *args)
{
	static const char format[] = "O:metacall_value_reference";
	PyObject *obj;
	struct loader_impl_type *impl;
	struct value_type *v;
	PyObject *capsule;

	(void)self;

	/* Parse arguments */
	if (!PyArg_ParseTuple(args, (char *)format, &obj))
	{
		PyErr_SetString(PyExc_TypeErrorPtr(), "Invalid number of arguments, use it like: metacall_value_reference(obj);");
		goto error_none;
	}

	/* Obtain Python loader implementation */
	impl = loader_get_impl(py_loader_tag);

	v = py_loader_impl_capi_to_value(impl, obj, py_loader_impl_capi_to_value_type(impl, obj));

	if (v == NULL)
	{
		PyErr_SetString(PyExc_ValueErrorPtr(), "Failed to convert the Python object to MetaCall value.");
		goto error_none;
	}

	capsule = PyCapsule_New(v, py_loader_capsule_reference_id, &py_loader_port_value_reference_destroy);

	if (capsule == NULL)
	{
		goto error_value;
	}

	return capsule;

error_value:
	metacall_value_destroy(v);
error_none:
	return Py_ReturnNone();
}

static PyObject *py_loader_port_value_dereference(PyObject *self, PyObject *args)
{
	static const char format[] = "O:metacall_value_dereference";
	PyObject *capsule;
	const char *name = NULL;
	struct value_type *v;
	struct loader_impl_type *impl;
	PyObject *result;

	(void)self;

	/* Parse arguments */
	if (!PyArg_ParseTuple(args, (char *)format, &capsule))
	{
		PyErr_SetString(PyExc_TypeErrorPtr(), "Invalid number of arguments, use it like: metacall_value_dereference(ptr);");
		return Py_ReturnNone();
	}

	/* Check if it is a valid reference */
	if (!PyCapsule_CheckExact(capsule))
	{
		PyErr_SetString(PyExc_TypeErrorPtr(), "Invalid parameter type in first argument must be a PyCapsule (i.e a previously allocated pointer)");
		return Py_ReturnNone();
	}

	/* Check if it is a valid MetaCall reference */
	name = PyCapsule_GetName(capsule);

	if (name != py_loader_capsule_reference_id)
	{
		PyErr_SetString(PyExc_TypeErrorPtr(), "Invalid reference, argument must be a PyCapsule from MetaCall");
		return Py_ReturnNone();
	}

	/* Get the value */
	v = PyCapsule_GetPointer(capsule, name);

	if (v == NULL)
	{
		return Py_ReturnNone();
	}

	/* Obtain Python loader implementation */
	impl = loader_get_impl(py_loader_tag);

	if (py_loader_impl_value_to_capi(impl, value_type_id(v), v, &result) != 0)
	{
		py_loader_impl_exception_raise(result);
		return NULL;
	}

	return result;
}

static PyObject *py_loader_port_atexit(PyObject *self, PyObject *args)
{
	struct loader_impl_type *impl = loader_get_impl(py_loader_tag);

	(void)self;
	(void)args;

	/* Destroy the loader while the runtime is still alive, so MetaCall can deallocate it later without destroying the runtime again */
	if (impl != NULL && loader_destroy_runtime(impl) != 0)
	{
		PyErr_SetString(PyExc_RuntimeErrorPtr(), "Failed to destroy Python Loader on MetaCall.");
	}

	return Py_ReturnNone();
}

static PyObject *py_loader_port_asyncio_initialize(PyObject *self, PyObject *args)
{
	struct loader_impl_type *impl = loader_get_impl(py_loader_tag);
	const int host = loader_impl_get_option_host(impl);
	struct loader_impl_py_type *py_impl = loader_impl_get(impl);

	(void)self;
	(void)args;

	if (impl != NULL)
	{
		if (py_loader_impl_initialize_asyncio_module(py_impl, host) != 0)
		{
			PyErr_SetString(PyExc_RuntimeErrorPtr(), "Failed to initialize asyncio module of Python Loader on MetaCall.");
		}
	}

	return Py_ReturnNone();
}

static PyMethodDef metacall_methods[] = {
	{ "metacall_load_from_file", py_loader_port_load_from_file, METH_VARARGS,
		"Loads a script from file." },
	{ "metacall_load_from_file_export", py_loader_port_load_from_file_export, METH_VARARGS,
		"Loads a script from file (returns a local handle instead of loading it in the global namespace)." },
	{ "metacall_load_from_package", py_loader_port_load_from_package, METH_VARARGS,
		"Loads a script from a package." },
	{ "metacall_load_from_package_export", py_loader_port_load_from_package_export, METH_VARARGS,
		"Loads a script from package (returns a local handle instead of loading it in the global namespace)." },
	{ "metacall_load_from_package_ex", py_loader_port_load_from_package_ex, METH_VARARGS,
		"Loads a package with extended options (include paths, headers, libs)." },
	{ "metacall_load_from_memory", py_loader_port_load_from_memory, METH_VARARGS,
		"Loads a script from a string." },
	{ "metacall_inspect", py_loader_port_inspect, METH_NOARGS,
		"Get information about all loaded objects." },
	{ "metacall", py_loader_port_invoke, METH_VARARGS,
		"Call a function anonymously." },
	{ "metacall_await", py_loader_port_await, METH_VARARGS,
		"Call an async function anonymously, returns an asyncio future." },
	{ "metacall_value_create_ptr", py_loader_port_value_create_ptr, METH_VARARGS,
		"Create a new value of type Pointer." },
	{ "metacall_value_reference", py_loader_port_value_reference, METH_VARARGS,
		"Create a new value of type Pointer." },
	{ "metacall_value_dereference", py_loader_port_value_dereference, METH_VARARGS,
		"Get the data which a value of type Pointer is pointing to." },
	{ "py_loader_port_atexit", py_loader_port_atexit, METH_NOARGS,
		"At exit function that will be executed when Python is host, for internal cleanup purposes." },
	{ "py_loader_port_asyncio_initialize", py_loader_port_asyncio_initialize, METH_NOARGS,
		"Initialization function that will be executed when Python is host, for internal initialization purposes." },
	{ NULL, NULL, 0, NULL }
};

int py_port_initialize(void)
{
	static struct PyModuleDef metacall_definition = {
		PyModuleDef_HEAD_INIT,
		"py_port_impl_module",
		"A library for providing inter-language foreign function interface calls.",
		-1,
		metacall_methods,
		NULL,
		NULL,
		NULL,
		NULL
	};

	PyObject *module = PyModule_Create(&metacall_definition);

	if (module == NULL)
	{
		return 1;
	}

	PyObject *sys_modules = PyImport_GetModuleDict();

	if (PyDict_SetItemString(sys_modules, metacall_definition.m_name, module) < 0)
	{
		Py_DecRef(module);
		return 1;
	}

	Py_DecRef(module);

	return 0;
}
