/*
 *	Loader Library by Parra Studios
 *	A plugin for loading TypeScript code at run-time into a process.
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

#include <node_loader/node_loader_bootstrap.h>
#include <ts_loader/ts_loader_impl.h>

#include <loader/loader.h>
#include <loader/loader_impl.h>

#include <portability/portability_path.h>

#include <reflect/reflect_context.h>
#include <reflect/reflect_function.h>
#include <reflect/reflect_scope.h>
#include <reflect/reflect_type.h>

#include <log/log.h>

#include <metacall/metacall.h>

#include <map>
#include <string>
#include <vector>

struct ts_loader_impl_function_type
{
	std::string name;
	std::map<std::string, struct value_type *> data;
};

int function_ts_interface_create(struct function_type *func, function_impl impl)
{
	(void)func;
	(void)impl;

	return 0;
}

struct value_type *function_ts_interface_invoke(struct function_type *func, function_impl impl, struct value_type *args[], size_t size)
{
	struct function_type *f = metacall_value_to_function(static_cast<struct value_type *>(impl));

	(void)func;

	return function_call(f, args, size);
}

struct value_type *function_ts_interface_await(struct function_type *func, function_impl impl, struct value_type *args[], size_t size, function_resolve_callback resolve_callback, function_reject_callback reject_callback, void *ctx)
{
	struct function_type *f = metacall_value_to_function(static_cast<struct value_type *>(impl));

	(void)func;

	return function_await(f, args, size, resolve_callback, reject_callback, ctx);
}

void function_ts_interface_destroy(struct function_type *func, function_impl impl)
{
	(void)func;

	metacall_value_destroy(static_cast<struct value_type *>(impl));
}

struct function_interface_type *function_ts_singleton(void)
{
	static struct function_interface_type ts_function_interface = {
		&function_ts_interface_create,
		&function_ts_interface_invoke,
		&function_ts_interface_await,
		&function_ts_interface_destroy
	};

	return &ts_function_interface;
}

int ts_loader_impl_initialize_types(struct loader_impl_type *impl)
{
	static struct
	{
		type_id id;
		const char *name;
	} type_id_name_pair[] = {
		// TODO: Add more types, what happens with templates?
		{ TYPE_BOOL, "boolean" },
		{ TYPE_DOUBLE, "number" },
		{ TYPE_STRING, "string" },
		{ TYPE_NULL, "null" },
		{ TYPE_MAP, "Record<any, any>" },
		{ TYPE_ARRAY, "any[]" },
		{ TYPE_FUNCTION, "(...args: any[]) => any" }
	};

	size_t index, size = sizeof(type_id_name_pair) / sizeof(type_id_name_pair[0]);

	for (index = 0; index < size; ++index)
	{
		struct type_type *t = type_create(type_id_name_pair[index].id, type_id_name_pair[index].name, NULL, NULL);

		if (t != NULL)
		{
			if (loader_impl_type_define(impl, type_name(t), t) != 0)
			{
				type_destroy(t);
				return 1;
			}
		}
	}

	return 0;
}

static struct value_type *ts_loader_impl_initialize_register_cb(size_t size, struct value_type *args[], void *data)
{
	(void)data;

	if (size != 1)
	{
		log_write("metacall", LOG_LEVEL_ERROR, "TypeScript Loader register callback invoked with wrong number of arguments");
		return metacall_value_create_bool(0L);
	}
	else
	{
		struct loader_impl_type *impl = static_cast<struct loader_impl_type *>(metacall_value_to_ptr(args[0]));
		loader_initialization_register(impl);
		return metacall_value_create_bool(1L);
	}
}

loader_impl_data ts_loader_impl_initialize(struct loader_impl_type *impl, struct configuration_type *config)
{
	static const char bootstrap_file_str[] = "bootstrap.ts";
	loader_path bootstrap_path_str = { 0 };
	size_t bootstrap_path_str_size = 0;
	const char *paths[1];
	struct loader_handle_impl_type *ts_impl = NULL;

	/* Get the boostrap path */
	if (node_loader_impl_bootstrap_path(bootstrap_file_str, sizeof(bootstrap_file_str) - 1, config, bootstrap_path_str, &bootstrap_path_str_size) != 0)
	{
		log_write("metacall", LOG_LEVEL_ERROR, "LOADER_LIBRARY_PATH environment variable or loader_library_path field in configuration is not defined, bootstrap.ts cannot be found");
		return NULL;
	}

	/* Initialize TypeScript types */
	if (ts_loader_impl_initialize_types(impl) != 0)
	{
		log_write("metacall", LOG_LEVEL_ERROR, "TypeScript Loader failed to initialize the types");
		return NULL;
	}

	/* Load TypeScript bootstrap */
	paths[0] = bootstrap_path_str;

	if (metacall_load_from_file("node", paths, 1, &ts_impl) != 0)
	{
		log_write("metacall", LOG_LEVEL_ERROR, "TypeScript bootstrap.ts cannot be loaded");
		return NULL;
	}

	/* Create an invokable function to initialization register */
	struct value_type *func_register_cb_value = NULL;
	enum metacall_value_id arg_types[] = { METACALL_PTR };

	if (metacall_registerv(NULL, &ts_loader_impl_initialize_register_cb, &func_register_cb_value, METACALL_BOOL, 1, arg_types) != 0 || func_register_cb_value == NULL)
	{
		log_write("metacall", LOG_LEVEL_ERROR, "TypeScript Loader failed to create the register function");
		return NULL;
	}

	/* Initialize bootstrap */
	struct value_type *args[2] = {
		func_register_cb_value,
		metacall_value_create_ptr(impl)
	};

	struct value_type *ret = metacallhv_s(ts_impl, "initialize", args, 2);

	metacall_value_destroy(args[0]);
	metacall_value_destroy(args[1]);

	// TODO: Do something with the value like error handling?

	metacall_value_destroy(ret);

	return (loader_impl_data)ts_impl;
}

int ts_loader_impl_execution_path(struct loader_impl_type *impl, const loader_path path)
{
	(void)impl;

	return metacall_execution_path("node", path);
}

loader_handle ts_loader_impl_load_from_file(struct loader_impl_type *impl, const loader_path paths[], size_t size, struct value_type *data)
{
	struct loader_handle_impl_type *ts_impl = static_cast<struct loader_handle_impl_type *>(loader_impl_get(impl));
	struct value_type *args[1] = { metacall_value_create_array(NULL, size) };
	size_t iterator;

	(void)data;

	if (args[0] == NULL)
	{
		// TODO: Error handling
		return NULL;
	}

	struct value_type **args_array = metacall_value_to_array(args[0]);

	for (iterator = 0; iterator < size; ++iterator)
	{
		args_array[iterator] = metacall_value_create_string(paths[iterator], strlen(paths[iterator]));
	}

	struct value_type *ret = metacallhv_s(ts_impl, "load_from_file", args, 1);

	metacall_value_destroy(args[0]);

	if (metacall_value_id(ret) == METACALL_NULL)
	{
		// TODO: Error handling
		metacall_value_destroy(ret);
		return NULL;
	}

	return (loader_handle)ret;
}

loader_handle ts_loader_impl_load_from_memory(struct loader_impl_type *impl, const loader_name name, const char *buffer, size_t size, struct value_type *data)
{
	struct loader_handle_impl_type *ts_impl = static_cast<struct loader_handle_impl_type *>(loader_impl_get(impl));
	struct value_type *args[2] = {
		metacall_value_create_string(name, strlen(name)),
		metacall_value_create_string(buffer, size - 1)
	};

	(void)data;

	struct value_type *ret = metacallhv_s(ts_impl, "load_from_memory", args, 2);

	metacall_value_destroy(args[0]);

	if (metacall_value_id(ret) == METACALL_NULL)
	{
		// TODO: Error handling
		metacall_value_destroy(ret);
		return NULL;
	}

	return (loader_handle)ret;
}

loader_handle ts_loader_impl_load_from_package(struct loader_impl_type *impl, const loader_path path, struct value_type *data)
{
	struct loader_handle_impl_type *ts_impl = static_cast<struct loader_handle_impl_type *>(loader_impl_get(impl));
	struct value_type *args[1] = { metacall_value_create_string(path, strlen(path)) };

	(void)data;

	struct value_type *ret = metacallhv_s(ts_impl, "load_from_package", args, 1);

	metacall_value_destroy(args[0]);

	if (metacall_value_id(ret) == METACALL_NULL)
	{
		// TODO: Error handling
		metacall_value_destroy(ret);
		return NULL;
	}

	return (loader_handle)ret;
}

int ts_loader_impl_clear(struct loader_impl_type *impl, loader_handle handle)
{
	struct loader_handle_impl_type *ts_impl = static_cast<struct loader_handle_impl_type *>(loader_impl_get(impl));

	struct value_type *args[1] = { static_cast<struct value_type *>(handle) };

	struct value_type *ret = metacallhv_s(ts_impl, "clear", args, 1);

	// TODO: Do something with the value like error handling?

	metacall_value_destroy(ret);

	metacall_value_destroy(static_cast<struct value_type *>(handle));

	return 0;
}

void ts_loader_impl_discover_function(const char *func_name, struct value_type *discover_data, ts_loader_impl_function_type &ts_func)
{
	size_t size = metacall_value_count(discover_data);
	struct value_type **discover_data_map = metacall_value_to_map(discover_data);

	ts_func.name = func_name;

	// TODO: Move this to the C++ Port
	for (size_t iterator = 0; iterator < size; ++iterator)
	{
		struct value_type **map_pair = metacall_value_to_array(discover_data_map[iterator]);
		const char *key = metacall_value_to_string(map_pair[0]);

		ts_func.data[key] = map_pair[1];
	}
}

int ts_loader_impl_discover_value(struct loader_impl_type *impl, struct context_type *ctx, struct value_type *discover)
{
	struct value_type **discover_map = metacall_value_to_map(discover);
	size_t size = metacall_value_count(discover);
	std::vector<ts_loader_impl_function_type> discover_vec;

	for (size_t iterator = 0; iterator < size; ++iterator)
	{
		struct value_type **map_pair = metacall_value_to_array(discover_map[iterator]);
		ts_loader_impl_function_type ts_func;

		ts_loader_impl_discover_function(metacall_value_to_string(map_pair[0]), map_pair[1], ts_func);

		discover_vec.push_back(ts_func);
	}

	for (auto &ts_func : discover_vec)
	{
		const char *func_name = ts_func.name.c_str();
		struct value_type *node_func = metacall_value_copy(ts_func.data["ptr"]);
		struct value_type *signature_data = ts_func.data["signature"];
		struct value_type **signature_array = metacall_value_to_array(signature_data);
		size_t args_count = metacall_value_count(signature_data);
		struct value_type *types_data = ts_func.data["types"];
		struct value_type **types_array = metacall_value_to_array(types_data);
		boolean is_async = metacall_value_to_bool(ts_func.data["async"]);

		struct function_type *f = function_create(func_name, args_count, node_func, &function_ts_singleton);
		struct signature_type *s = function_signature(f);

		for (size_t iterator = 0; iterator < args_count; ++iterator)
		{
			const char *type_name = metacall_value_to_string(types_array[iterator]);
			const char *parameter_name = metacall_value_to_string(signature_array[iterator]);
			struct type_type *t = loader_impl_type(impl, type_name);
			signature_set(s, iterator, parameter_name, t);
		}

		signature_set_return(s, loader_impl_type(impl, metacall_value_to_string(ts_func.data["ret"])));

		function_async(f, is_async == 1L ? ASYNCHRONOUS : SYNCHRONOUS);

		struct scope_type *sp = context_scope(ctx);

		struct value_type *v = value_create_function(f);

		if (scope_define(sp, function_name(f), v) != 0)
		{
			value_type_destroy(v);
			return 1;
		}
	}

	return 0;
}

int ts_loader_impl_discover(struct loader_impl_type *impl, loader_handle handle, struct context_type *ctx)
{
	struct loader_handle_impl_type *ts_impl = static_cast<struct loader_handle_impl_type *>(loader_impl_get(impl));

	struct value_type *args[1] = { static_cast<struct value_type *>(handle) };

	struct value_type *ret = metacallhv_s(ts_impl, "discover", args, 1);

	int result = ts_loader_impl_discover_value(impl, ctx, ret);

	metacall_value_destroy(ret);

	return result;
}

static struct value_type *ts_loader_impl_destroy_unload_children_cb(size_t size, struct value_type *args[], void *data)
{
	(void)data;

	if (size != 1)
	{
		log_write("metacall", LOG_LEVEL_ERROR, "TypeScript Loader unload children callback invoked with wrong number of arguments");
		return metacall_value_create_bool(0L);
	}
	else
	{
		struct loader_impl_type *impl = static_cast<struct loader_impl_type *>(metacall_value_to_ptr(args[0]));

		loader_unload_children(impl);

		return metacall_value_create_bool(1L);
	}
}

int ts_loader_impl_destroy(struct loader_impl_type *impl)
{
	struct loader_handle_impl_type *ts_impl = static_cast<struct loader_handle_impl_type *>(loader_impl_get(impl));

	if (ts_impl == NULL)
	{
		return 1;
	}

	/* Create an invokable function to destroy unload children */
	struct value_type *func_unload_children_cb_value = NULL;
	enum metacall_value_id arg_types[] = { METACALL_PTR };

	if (metacall_registerv(NULL, &ts_loader_impl_destroy_unload_children_cb, &func_unload_children_cb_value, METACALL_BOOL, 1, arg_types) != 0 || func_unload_children_cb_value == NULL)
	{
		log_write("metacall", LOG_LEVEL_ERROR, "TypeScript Loader failed to create the unload children function");
		return 1;
	}

	/* Destroy bootstrap */
	struct value_type *args[2] = {
		func_unload_children_cb_value,
		metacall_value_create_ptr(impl)
	};

	struct value_type *ret = metacallhv_s(ts_impl, "destroy", args, 2);

	metacall_value_destroy(args[0]);
	metacall_value_destroy(args[1]);

	// TODO: Do something with the value like error handling?

	metacall_value_destroy(ret);

	return 0;
}
