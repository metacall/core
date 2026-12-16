/*
 *	Loader Library by Parra Studios
 *	A library for loading executable code at run-time into a process.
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

#ifndef LOADER_H
#define LOADER_H

/* -- Headers -- */

#include <loader/loader_api.h>

#include <loader/loader_impl.h>
#include <loader/loader_impl_interface.h>
#include <loader/loader_naming.h>

#ifdef __cplusplus
extern "C" {
#endif

/* -- Type Definitions -- */

typedef struct value_type *(*loader_register_invoke)(size_t, struct value_type *[], void *);

/* -- Methods  -- */

LOADER_API void loader_initialization_register(struct loader_impl_type *impl);

LOADER_API int loader_initialize(void);

LOADER_API int loader_is_initialized(const loader_tag tag);

LOADER_API int loader_register(const char *name, loader_register_invoke invoke, struct value_type **func, type_id return_type, size_t arg_size, type_id args_type_id[], void *data);

LOADER_API int loader_register_handle(struct loader_impl_type *impl, struct loader_handle_impl_type *handle, const char *name, loader_register_invoke invoke, type_id return_type, size_t arg_size, type_id args_type_id[], void *data);

LOADER_API void loader_detour(struct plugin_type *d);

LOADER_API struct detour_handle_type *loader_hook(const loader_tag tag, const char *library, int (*load_cb)(struct plugin_type *, struct detour_handle_type *));

LOADER_API struct detour_handle_type *loader_hook_impl(struct loader_impl_type *impl, const char *library, int (*load_cb)(struct plugin_type *, struct detour_handle_type *));

LOADER_API const char *loader_library_path(void);

LOADER_API int loader_execution_path(const loader_tag tag, const loader_path path);

LOADER_API int loader_load_from_file(const loader_tag tag, const loader_path paths[], size_t size, struct loader_handle_impl_type **handle, struct value_type *data);

LOADER_API int loader_load_from_memory(const loader_tag tag, const char *buffer, size_t size, struct loader_handle_impl_type **handle, struct value_type *data);

LOADER_API int loader_load_from_package(const loader_tag tag, const loader_path path, struct loader_handle_impl_type **handle, struct value_type *data);

LOADER_API int loader_load_from_configuration(const loader_path path, struct loader_handle_impl_type **handle, void *allocator);

LOADER_API struct loader_impl_type *loader_get_impl(const loader_tag tag);

LOADER_API struct value_type *loader_get(const char *name);

LOADER_API struct loader_handle_impl_type *loader_get_handle(const loader_tag tag, const char *name);

LOADER_API int loader_set_options(const loader_tag tag, struct value_type *options);

LOADER_API struct value_type *loader_get_options(const loader_tag tag);

LOADER_API struct value_type *loader_get_option(const loader_tag tag, const char *field);

LOADER_API struct set_type *loader_get_types(const loader_tag tag);

LOADER_API int loader_handle_initialize(struct loader_impl_type *impl, const loader_path name, struct loader_handle_impl_type **handle_ptr);

LOADER_API const char *loader_handle_id(struct loader_handle_impl_type *handle);

LOADER_API struct value_type *loader_handle_export(struct loader_handle_impl_type *handle);

LOADER_API struct value_type *loader_handle_get(struct loader_handle_impl_type *handle, const char *name);

LOADER_API int loader_handle_populate(struct loader_handle_impl_type *handle_dest, struct loader_handle_impl_type *handle_src);

LOADER_API struct value_type *loader_metadata(void);

LOADER_API int loader_clear(struct loader_handle_impl_type *handle);

LOADER_API int loader_is_destroyed(struct loader_impl_type *impl);

LOADER_API void loader_set_destroyed(struct loader_impl_type *impl);

LOADER_API int loader_destroy_runtime(struct loader_impl_type *impl);

LOADER_API void loader_unload_children(struct loader_impl_type *impl);

LOADER_API void loader_destroy(void);

LOADER_API const char *loader_print_info(void);

#ifdef __cplusplus
}
#endif

#endif /* LOADER_H */
