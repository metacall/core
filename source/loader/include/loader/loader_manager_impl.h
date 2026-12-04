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

#ifndef LOADER_MANAGER_IMPL_H
#define LOADER_MANAGER_IMPL_H

/* -- Headers -- */

#include <loader/loader_api.h>

#include <loader/loader_impl.h>

#include <plugin/plugin_manager.h>

#ifdef __cplusplus
extern "C" {
#endif

/* -- Headers -- */

#include <stdint.h>

/* -- Member Data -- */

struct loader_initialization_order_type
{
	uint64_t id;
	struct plugin_type *p;
	int being_deleted;
};

struct loader_manager_impl_type
{
	struct plugin_type *host;				  /* Points to the internal host loader (it stores functions registered by the user) */
	struct vector_type *initialization_order; /* Stores the loader implementations by order of initialization (used for destruction) */
	uint64_t init_thread_id;				  /* Stores the thread id of the thread that initialized metacall */
	struct vector_type *script_paths;		  /* Vector of search path for the scripts */
	struct set_type *destroy_map;			  /* Tracks the list of destroyed runtimes during destruction of the manager (loader_impl -> NULL) */
	struct plugin_type *d;					  /* Stores the detour manager that is being used for hooking */
};

/* -- Methods  -- */

LOADER_API struct loader_manager_impl_type *loader_manager_impl_initialize(void);

LOADER_API struct plugin_manager_interface_type *loader_manager_impl_iface(void);

LOADER_API void loader_manager_impl_set_destroyed(struct loader_manager_impl_type *manager_impl, struct loader_impl_type *impl);

LOADER_API int loader_manager_impl_is_destroyed(struct loader_manager_impl_type *manager_impl, struct loader_impl_type *impl);

LOADER_API void loader_manager_impl_destroy(struct loader_manager_impl_type *manager_impl);

#ifdef __cplusplus
}
#endif

#endif /* LOADER_MANAGER_IMPL_H */
