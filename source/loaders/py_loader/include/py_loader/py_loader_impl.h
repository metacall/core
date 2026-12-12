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

#ifndef PY_LOADER_IMPL_H
#define PY_LOADER_IMPL_H

#include <py_loader/py_loader_api.h>

#include <loader/loader_impl_interface.h>

#include <configuration/configuration.h>

#include <Python.h>

#ifdef __cplusplus
extern "C" {
#endif

struct loader_impl_py_type;
struct loader_impl_py_type;

PY_LOADER_API loader_impl_data py_loader_impl_initialize(struct loader_impl_type *impl, struct configuration_type *config);

PY_LOADER_API int py_loader_impl_execution_path(struct loader_impl_type *impl, const loader_path path);

PY_LOADER_API loader_handle py_loader_impl_load_from_file(struct loader_impl_type *impl, const loader_path paths[], size_t size, struct value_type *data);

PY_LOADER_API loader_handle py_loader_impl_load_from_memory(struct loader_impl_type *impl, const loader_name name, const char *buffer, size_t size, struct value_type *data);

PY_LOADER_API loader_handle py_loader_impl_load_from_package(struct loader_impl_type *impl, const loader_path path, struct value_type *data);

PY_LOADER_API int py_loader_impl_clear(struct loader_impl_type *impl, loader_handle handle);

PY_LOADER_API int py_loader_impl_discover(struct loader_impl_type *impl, loader_handle handle, struct context_type *ctx);

PY_LOADER_API int py_loader_impl_destroy(struct loader_impl_type *impl);

PY_LOADER_NO_EXPORT type_id py_loader_impl_capi_to_value_type(struct loader_impl_type *impl, PyObject *obj);

PY_LOADER_NO_EXPORT struct value_type *py_loader_impl_capi_to_value(struct loader_impl_type *impl, PyObject *obj, type_id id);

PY_LOADER_NO_EXPORT int py_loader_impl_value_to_capi(struct loader_impl_type *impl, type_id id, struct value_type *v, PyObject **out);

/* Consumes (Py_DecRef) the exception reference */
PY_LOADER_NO_EXPORT void py_loader_impl_exception_raise(PyObject *exc);

/* Consumes (Py_DecRef) the exception reference */
PY_LOADER_NO_EXPORT void py_loader_impl_exception_log(PyObject *exc);

PY_LOADER_NO_EXPORT PyObject *py_loader_impl_capsule_new_null(void);

PY_LOADER_NO_EXPORT int py_loader_impl_initialize_asyncio_module(struct loader_impl_py_type *py_impl, const int host);

PY_LOADER_NO_EXPORT PyObject *py_loader_impl_get_running_loop(struct loader_impl_py_type *py_impl);

PY_LOADER_NO_EXPORT PyObject *py_loader_impl_future_create(struct loader_impl_py_type *py_impl, PyObject *loop);

PY_LOADER_NO_EXPORT int py_loader_impl_future_resolve(struct loader_impl_py_type *py_impl, PyObject *loop, PyObject *f, PyObject *value);

PY_LOADER_NO_EXPORT int py_loader_impl_future_reject(struct loader_impl_py_type *py_impl, PyObject *loop, PyObject *f, PyObject *exception);

#ifdef __cplusplus
}
#endif

#endif /* PY_LOADER_IMPL_H */
