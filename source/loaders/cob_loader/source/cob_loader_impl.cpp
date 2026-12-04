/*
 *	Loader Library by Parra Studios
 *	A plugin for loading cobol code at run-time into a process.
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

#include <cob_loader/cob_loader_impl.h>

#include <loader/loader.h>
#include <loader/loader_impl.h>

#include <reflect/reflect_context.h>
#include <reflect/reflect_function.h>
#include <reflect/reflect_scope.h>
#include <reflect/reflect_type.h>

#include <log/log.h>

#include <cstring>

#include <libcob.h>

#include <map>
#include <string>

struct loader_impl_cob_handle_type
{
	std::map<std::string, void *> funcs;
};

static void *loader_impl_cob_ptr = NULL;

int function_cob_interface_create(struct function_type *func, function_impl impl)
{
	(void)func;
	(void)impl;

	return 0;
}

struct value_type *function_cob_interface_invoke(struct function_type *func, function_impl impl, struct value_type *args[], size_t size)
{
	const char *name = function_name(func);

	(void)impl;

	if (size == 0)
	{
		return value_create_int(cobcall(name, 0, NULL));
	}
	else
	{
		void **cob_args = new void *[size];

		if (cob_args == nullptr)
		{
			return NULL;
		}

		for (size_t arg_count = 0; arg_count < size; ++arg_count)
		{
			cob_args[arg_count] = value_data(args[arg_count]);
		}

		int result = cobcall(name, size, cob_args);

		delete[] cob_args;

		return value_create_int(result);
	}
}

struct value_type *function_cob_interface_await(struct function_type *func, function_impl impl, struct value_type *args[], size_t size, function_resolve_callback resolve_callback, function_reject_callback reject_callback, void *context)
{
	/* TODO */

	(void)func;
	(void)impl;
	(void)args;
	(void)size;
	(void)resolve_callback;
	(void)reject_callback;
	(void)context;

	return NULL;
}

void function_cob_interface_destroy(struct function_type *func, function_impl impl)
{
	(void)func;
	(void)impl;
}

struct function_interface_type *function_cob_singleton(void)
{
	static struct function_interface_type cob_interface = {
		&function_cob_interface_create,
		&function_cob_interface_invoke,
		&function_cob_interface_await,
		&function_cob_interface_destroy
	};

	return &cob_interface;
}

loader_impl_data cob_loader_impl_initialize(struct loader_impl_type *impl, struct configuration_type *config)
{
	(void)impl;
	(void)config;

	// TODO: The enviroment path trick wont be needed if
	// we implement cob_loader_impl_execution_path properly.
	// Remove this once we implement this properly (if needed)

	// Copy environment variables in order to resolve properly the scripts
	const char *scripts_path = getenv("LOADER_SCRIPT_PATH");

	if (scripts_path != NULL)
	{
		setenv("COB_LIBRARY_PATH", scripts_path, 1);
	}

	// Initialize cobol
	cobinit();

	// Register initialization
	loader_initialization_register(impl);

	return &loader_impl_cob_ptr;
}

int cob_loader_impl_execution_path(struct loader_impl_type *impl, const loader_path path)
{
	(void)impl;
	(void)path;

	// TODO: Store the current path and append the new one each time
	// cob_set_library_path removes the previous one
	// cob_set_library_path(path);

	return 0;
}

loader_handle cob_loader_impl_load_from_file(struct loader_impl_type *impl, const loader_path paths[], size_t size, struct value_type *data)
{
	struct loader_impl_cob_handle_type *cob_handle = new loader_impl_cob_handle_type();

	(void)impl;
	(void)data;

	if (cob_handle == nullptr)
	{
		return NULL;
	}

	for (size_t path_count = 0; path_count < size; ++path_count)
	{
		loader_name module_name;

		if (portability_path_get_name(paths[path_count], strnlen(paths[path_count], LOADER_PATH_SIZE) + 1, module_name, LOADER_NAME_SIZE) > 1)
		{
			void *func = cob_resolve(module_name);

			if (func == NULL)
			{
				const char *error = cob_resolve_error();

				if (error == NULL)
				{
					error = "Unknown error";
				}

				log_write("metacall", LOG_LEVEL_ERROR, error);
			}
			else
			{
				cob_handle->funcs.insert(std::pair<std::string, void *>(std::string(module_name), func));
			}
		}
	}

	if (cob_handle->funcs.size() == 0)
	{
		delete cob_handle;
		return NULL;
	}

	return cob_handle;
}

loader_handle cob_loader_impl_load_from_memory(struct loader_impl_type *impl, const loader_name name, const char *buffer, size_t size, struct value_type *data)
{
	(void)impl;
	(void)name;
	(void)buffer;
	(void)size;
	(void)data;

	/* TODO */

	return NULL;
}

loader_handle cob_loader_impl_load_from_package(struct loader_impl_type *impl, const loader_path path, struct value_type *data)
{
	(void)impl;
	(void)path;
	(void)data;

	/* TODO */

	return NULL;
}

int cob_loader_impl_clear(struct loader_impl_type *impl, loader_handle handle)
{
	struct loader_impl_cob_handle_type *cob_handle = static_cast<struct loader_impl_cob_handle_type *>(handle);

	(void)impl;

	if (cob_handle != nullptr)
	{
		// TODO: Is there any cob_resolve inverse function?

		delete cob_handle;
	}

	return 0;
}

int cob_loader_impl_discover(struct loader_impl_type *impl, loader_handle handle, struct context_type *ctx)
{
	struct loader_impl_cob_handle_type *cob_handle = static_cast<struct loader_impl_cob_handle_type *>(handle);

	struct scope_type *sp = context_scope(ctx);

	(void)impl;

	for (const auto &func : cob_handle->funcs)
	{
		struct function_type *f = function_create(func.first.c_str(), 0, func.second, &function_cob_singleton);

		struct value_type *v = value_create_function(f);

		if (scope_define(sp, function_name(f), v))
		{
			value_type_destroy(v);
			return 1;
		}
	}

	return 0;
}

int cob_loader_impl_destroy(struct loader_impl_type *impl)
{
	(void)impl;

	// Destroy children loaders
	loader_unload_children(impl);

	return cobtidy();
}
