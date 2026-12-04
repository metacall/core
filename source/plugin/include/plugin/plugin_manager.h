/*
 *	Plugin Library by Parra Studios
 *	A library for plugins at run-time into a process.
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

#ifndef PLUGIN_MANAGER_H
#define PLUGIN_MANAGER_H

/* -- Headers -- */

#include <plugin/plugin_api.h>

#include <plugin/plugin_impl.h>
#include <plugin/plugin_loader.h>

#include <adt/adt_set_small.h>

#ifdef __cplusplus
extern "C" {
#endif

/* -- Macros -- */

#define plugin_manager_declare(name) \
	struct plugin_manager_type name = { 0 }

#define plugin_manager_impl_type(manager, type_name) \
	((type_name)plugin_manager_impl(manager))

/* -- Forward Declarations -- */

struct plugin_manager_interface_type;

/* -- Declarations -- */

struct plugin_manager_type
{
	char *name;									 /* Defines the plugin manager name (a pointer to a static string defining the manager type) */
	char *library_path;							 /* Defines current library path */
	struct set_small_type *plugins;				 /* Contains the plugins indexed by name */
	struct plugin_manager_interface_type *iface; /* Hooks into the plugin manager from the implementation */
	void *impl;									 /* User defined plugin manager data */
	struct plugin_loader_type *l;				 /* Pointer to the loader, it defines the low level details for loading and unloading libraries */
};

struct plugin_manager_interface_type
{
	void (*clear)(struct plugin_manager_type *, struct plugin_type *); /* Hook for clearing the plugin implementation */
	void (*destroy)(struct plugin_manager_type *, void *);			   /* Hook for destroying the plugin manager implementation */
};

/* -- Methods  -- */

PLUGIN_API int plugin_manager_initialize(struct plugin_manager_type *manager, const char *name, const char *environment_library_path, const char *default_library_path, struct plugin_manager_interface_type *iface, void *impl);

PLUGIN_API const char *plugin_manager_name(struct plugin_manager_type *manager);

PLUGIN_API char *plugin_manager_library_path(struct plugin_manager_type *manager);

PLUGIN_API void *plugin_manager_impl(struct plugin_manager_type *manager);

PLUGIN_API size_t plugin_manager_size(struct plugin_manager_type *manager);

PLUGIN_API int plugin_manager_register(struct plugin_manager_type *manager, struct plugin_type *p);

PLUGIN_API struct plugin_type *plugin_manager_create(struct plugin_manager_type *manager, const char *name, void *impl, void (*dtor)(struct plugin_type *));

PLUGIN_API struct plugin_type *plugin_manager_get(struct plugin_manager_type *manager, const char *name);

PLUGIN_API int plugin_manager_clear(struct plugin_manager_type *manager, struct plugin_type *p);

PLUGIN_API void plugin_manager_destroy(struct plugin_manager_type *manager);

#ifdef __cplusplus
}
#endif

#endif /* PLUGIN_MANAGER_H */
