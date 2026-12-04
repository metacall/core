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

#ifndef LOADER_IMPL_H
#define LOADER_IMPL_H

#include <loader/loader_api.h>

#include <loader/loader_impl_interface.h>
#include <loader/loader_naming.h>

#include <plugin/plugin_impl.h>
#include <plugin/plugin_manager.h>

#include <detour/detour.h>

#include <adt/adt_set.h>

#ifdef __cplusplus
extern "C" {
#endif

/* -- Methods -- */

LOADER_NO_EXPORT int loader_impl_initialize(struct plugin_manager_type *manager, struct plugin_type *p, struct loader_impl_type *impl);

LOADER_API int loader_impl_is_initialized(struct loader_impl_type *impl);

LOADER_API struct loader_impl_type *loader_impl_create(const loader_tag tag);

LOADER_API struct loader_impl_type *loader_impl_create_host(const loader_tag tag);

LOADER_API int loader_impl_dependencies(struct loader_impl_type *impl, struct plugin_type *d, const loader_tag tag);

LOADER_API int loader_impl_link(struct plugin_type *p, struct loader_impl_type *impl);

LOADER_API struct dynlink_type *loader_impl_dependency(struct loader_impl_type *impl, const char *library);

LOADER_API struct detour_handle_type *loader_impl_detour(struct loader_impl_type *impl, const char *library, int (*load_cb)(struct plugin_type *, struct detour_handle_type *));

LOADER_API void loader_impl_attach(struct loader_impl_type *impl, struct plugin_type *p);

LOADER_API struct plugin_type *loader_impl_plugin(struct loader_impl_type *impl);

LOADER_API loader_impl_data loader_impl_get(struct loader_impl_type *impl);

LOADER_API struct value_type *loader_impl_get_value(struct loader_impl_type *impl, const char *name);

LOADER_API struct context_type *loader_impl_context(struct loader_impl_type *impl);

LOADER_API struct type_type *loader_impl_type(struct loader_impl_type *impl, const char *name);

LOADER_API int loader_impl_type_define(struct loader_impl_type *impl, const char *name, struct type_type *t);

/* Returns the set indexed by name of the values (TYPE_TYPE) of the types of the loader */
LOADER_API struct set_type *loader_impl_types(struct loader_impl_type *impl);

LOADER_API int loader_impl_execution_path(struct plugin_type *p, struct loader_impl_type *impl, const loader_path path);

LOADER_API int loader_impl_load_from_file(struct plugin_manager_type *manager, struct plugin_type *p, struct loader_impl_type *impl, const loader_path paths[], size_t size, struct loader_handle_impl_type **handle_ptr, struct value_type *data);

LOADER_API int loader_impl_load_from_memory(struct plugin_manager_type *manager, struct plugin_type *p, struct loader_impl_type *impl, const char *buffer, size_t size, struct loader_handle_impl_type **handle_ptr, struct value_type *data);

LOADER_API int loader_impl_load_from_package(struct plugin_manager_type *manager, struct plugin_type *p, struct loader_impl_type *impl, const loader_path path, struct loader_handle_impl_type **handle_ptr, struct value_type *data);

LOADER_API struct loader_handle_impl_type *loader_impl_get_handle(struct loader_impl_type *impl, const char *name);

LOADER_API void loader_impl_set_options(struct loader_impl_type *impl, struct value_type *options);

LOADER_API struct value_type *loader_impl_get_options(struct loader_impl_type *impl);

LOADER_API struct value_type *loader_impl_get_option(struct loader_impl_type *impl, const char *field);

LOADER_API int loader_impl_get_option_host(struct loader_impl_type *impl);

LOADER_API int loader_impl_handle_initialize(struct plugin_manager_type *manager, struct plugin_type *p, struct loader_impl_type *impl, const loader_path name, struct loader_handle_impl_type **handle_ptr);

LOADER_API struct vector_type *loader_impl_handle_populated(struct loader_handle_impl_type *handle);

LOADER_API const char *loader_impl_handle_id(struct loader_handle_impl_type *handle);

LOADER_API struct value_type *loader_impl_handle_export(struct loader_handle_impl_type *handle);

LOADER_API struct context_type *loader_impl_handle_context(struct loader_handle_impl_type *handle);

LOADER_API struct loader_handle_impl_type *loader_impl_handle_container_of(struct loader_impl_type *impl, loader_handle handle);

LOADER_API int loader_impl_handle_validate(struct loader_handle_impl_type *handle);

LOADER_API struct value_type *loader_impl_metadata(struct loader_impl_type *impl);

LOADER_API int loader_impl_clear(struct loader_handle_impl_type *handle);

LOADER_API int loader_impl_destroy_runtime(struct loader_impl_type *impl);

LOADER_API void loader_impl_destroy_objects(struct loader_impl_type *impl);

LOADER_API void loader_impl_destroy_deallocate(struct loader_impl_type *impl);

LOADER_API void loader_impl_destroy_dtor(struct plugin_type *p);

LOADER_API void loader_impl_destroy(struct plugin_type *p, struct loader_impl_type *impl);

#ifdef __cplusplus
}
#endif

#endif /* LOADER_IMPL_H */
