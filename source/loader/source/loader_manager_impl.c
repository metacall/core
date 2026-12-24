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

/* -- Headers -- */

#include <loader/loader_manager_impl.h>

#include <loader/loader_host.h>

#include <environment/environment_variable_path.h>

#include <portability/portability_path.h>
#include <portability/portability_working_path.h>

#include <log/log.h>

/* -- Definitions -- */

#define LOADER_SCRIPT_PATH		   "LOADER_SCRIPT_PATH"
#define LOADER_SCRIPT_DEFAULT_PATH "."

/* -- Private Methods -- */

static struct vector_type *loader_manager_impl_script_paths_initialize(void);

static void loader_manager_impl_iface_destroy(struct plugin_manager_type *manager, void *impl);

static void loader_manager_impl_script_paths_destroy(struct vector_type *script_paths);

/* -- Private Data -- */

static void *loader_manager_impl_is_destroyed_ptr = NULL;

/* -- Methods -- */

struct vector_type *loader_manager_impl_script_paths_initialize(void)
{
	portability_working_path_str cwd_path_str = { 0 };
	portability_working_path_length cwd_path_str_length = 0;
	char *script_path = NULL;
	size_t script_path_size = 0;
	struct vector_type *script_paths = vector_create_type(char *);
	size_t iterator, last = 0;

	if (script_paths == NULL)
	{
		return NULL;
	}

	if (portability_working_path(cwd_path_str, &cwd_path_str_length) == 0)
	{
		script_path = environment_variable_path_create(LOADER_SCRIPT_PATH, cwd_path_str, cwd_path_str_length + 1, &script_path_size);
	}
	else
	{
		script_path = environment_variable_path_create(LOADER_SCRIPT_PATH, LOADER_SCRIPT_DEFAULT_PATH, sizeof(LOADER_SCRIPT_DEFAULT_PATH), &script_path_size);
	}

#if defined(WIN32) || defined(_WIN32)
	/* Normalize the path in place */
	(void)portability_path_separator_normalize_inplace(script_path, script_path_size);
#endif

	log_write("metacall", LOG_LEVEL_DEBUG, "Loader script path: %s", script_path);

	/* Split multiple paths */
	for (iterator = 0; iterator < script_path_size; ++iterator)
	{
		if (script_path[iterator] == PORTABILITY_PATH_DELIMITER || script_path[iterator] == '\0')
		{
			char **script_path_ptr;
			size_t size;

			script_path[iterator] = '\0';
			vector_push_back_empty(script_paths);
			script_path_ptr = vector_back(script_paths);
			size = iterator - last + 1;

			*script_path_ptr = malloc(sizeof(char) * size);

			if (*script_path_ptr == NULL)
			{
				log_write("metacall", LOG_LEVEL_DEBUG, "Loader script path failed to allocate: %s", &script_path[last]);
			}
			else
			{
				portability_path_canonical(&script_path[last], size, *script_path_ptr, size);
			}

			last = iterator + 1;
		}
	}

	environment_variable_path_destroy(script_path);

	return script_paths;
}

void loader_manager_impl_script_paths_destroy(struct vector_type *script_paths)
{
	size_t iterator, size = vector_size(script_paths);

	for (iterator = 0; iterator < size; ++iterator)
	{
		char *path = vector_at_type(script_paths, iterator, char *);

		free(path);
	}

	vector_destroy(script_paths);
}

struct loader_manager_impl_type *loader_manager_impl_initialize(void)
{
	struct loader_manager_impl_type *manager_impl = malloc(sizeof(struct loader_manager_impl_type));

	if (manager_impl == NULL)
	{
		log_write("metacall", LOG_LEVEL_ERROR, "Loader failed to allocate its implementation");
		goto alloc_error;
	}

	manager_impl->initialization_order = vector_create(sizeof(struct loader_initialization_order_type));

	if (manager_impl->initialization_order == NULL)
	{
		log_write("metacall", LOG_LEVEL_ERROR, "Loader failed to allocate the initialization order vector");
		goto initialization_order_error;
	}

	manager_impl->destroy_map = set_create(&hash_callback_ptr, &comparable_callback_ptr);

	if (manager_impl->destroy_map == NULL)
	{
		log_write("metacall", LOG_LEVEL_ERROR, "Loader failed to allocate the destroy map");
		goto destroy_map_error;
	}

	manager_impl->script_paths = loader_manager_impl_script_paths_initialize();

	if (manager_impl->script_paths == NULL)
	{
		log_write("metacall", LOG_LEVEL_ERROR, "Loader failed to initialize the script paths");
		goto script_paths_error;
	}

	manager_impl->init_thread_id = thread_id_get_current();

	manager_impl->host = loader_host_initialize();

	if (manager_impl->host == NULL)
	{
		log_write("metacall", LOG_LEVEL_ERROR, "Loader failed to initialize the host loader");
		goto host_error;
	}

	return manager_impl;

host_error:
	loader_manager_impl_script_paths_destroy(manager_impl->script_paths);
script_paths_error:
	set_destroy(manager_impl->destroy_map);
destroy_map_error:
	vector_destroy(manager_impl->initialization_order);
initialization_order_error:
	free(manager_impl);
alloc_error:
	return NULL;
}

struct plugin_manager_interface_type *loader_manager_impl_iface(void)
{
	static struct plugin_manager_interface_type iface = {
		NULL,
		&loader_manager_impl_iface_destroy
	};

	return &iface;
}

void loader_manager_impl_iface_destroy(struct plugin_manager_type *manager, void *impl)
{
	struct loader_manager_impl_type *manager_impl = (struct loader_manager_impl_type *)impl;

	(void)manager;

	loader_manager_impl_destroy(manager_impl);
}

void loader_manager_impl_set_destroyed(struct loader_manager_impl_type *manager_impl, struct loader_impl_type *impl)
{
	/* The loader may be already marked as destroyed (i.e by the loader itself during its destroy) */
	if (manager_impl != NULL && loader_manager_impl_is_destroyed(manager_impl, impl) != 0)
	{
		if (set_insert(manager_impl->destroy_map, impl, &loader_manager_impl_is_destroyed_ptr) != 0)
		{
			log_write("metacall", LOG_LEVEL_ERROR, "Failed to insert loader %p into destroy map", (void *)impl);
		}
	}
}

int loader_manager_impl_is_destroyed(struct loader_manager_impl_type *manager_impl, struct loader_impl_type *impl)
{
	if (manager_impl == NULL)
	{
		return 1;
	}

	return set_get(manager_impl->destroy_map, impl) != &loader_manager_impl_is_destroyed_ptr;
}

void loader_manager_impl_destroy(struct loader_manager_impl_type *manager_impl)
{
	if (manager_impl != NULL)
	{
		if (manager_impl->initialization_order != NULL)
		{
			vector_destroy(manager_impl->initialization_order);
		}

		if (manager_impl->destroy_map != NULL)
		{
			set_destroy(manager_impl->destroy_map);
		}

		manager_impl->init_thread_id = THREAD_ID_INVALID;

		if (manager_impl->script_paths != NULL)
		{
			loader_manager_impl_script_paths_destroy(manager_impl->script_paths);
		}

		free(manager_impl);
	}
}
