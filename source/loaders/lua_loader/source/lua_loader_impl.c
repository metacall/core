/*
 *	Loader Library by Parra Studios
 *	A plugin for loading lua code at run-time into a process.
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

#include <lua_loader/lua_loader_convert.h>
#include <lua_loader/lua_loader_impl.h>

#include <loader/loader.h>
#include <loader/loader_impl.h>

#include <reflect/reflect_context.h>
#include <reflect/reflect_exception.h>
#include <reflect/reflect_function.h>
#include <reflect/reflect_scope.h>
#include <reflect/reflect_throwable.h>
#include <reflect/reflect_type.h>
#include <reflect/reflect_value.h>

#include <log/log.h>

#include <adt/adt_set.h>
#include <adt/adt_vector.h>

#include <portability/portability_path.h>

#include <stdlib.h>
#include <string.h>

#include <lauxlib.h>
#include <lua.h>
#include <lualib.h>

struct loader_impl_lua_type
{
	lua_State *vm;
	int error_handler_ref;
	struct vector_type *execution_paths;
};

struct loader_impl_lua_handle_type
{
	int env_ref;
};

struct loader_impl_lua_function_type
{
	int func_ref;
	struct loader_impl_type *impl;
};

static int lua_loader_error_handler(lua_State *L)
{
	lua_getglobal(L, "debug");
	if (!lua_istable(L, -1))
	{
		lua_pop(L, 1);
		return 1;
	}
	lua_getfield(L, -1, "traceback");
	lua_remove(L, -2);
	if (!lua_isfunction(L, -1))
	{
		lua_pop(L, 1);
		return 1;
	}
	lua_pushvalue(L, 1);
	lua_pushinteger(L, 2);
	lua_call(L, 2, 1);
	return 1;
}

static int lua_loader_impl_handle_env_create(lua_State *L, int *env_ref)
{
	if (env_ref == NULL)
	{
		return 1;
	}

	lua_newtable(L);
	lua_newtable(L);

	lua_pushvalue(L, LUA_GLOBALSINDEX);
	lua_setfield(L, -2, "__index");

	lua_setmetatable(L, -2);

	lua_pushvalue(L, -1);
	lua_setfield(L, -2, "_G");

	*env_ref = luaL_ref(L, LUA_REGISTRYINDEX);

	if (*env_ref == LUA_REFNIL)
	{
		return 1;
	}

	return 0;
}

static int lua_loader_impl_initialize_types(struct loader_impl_type *impl)
{
	static struct
	{
		type_id id;
		const char *name;
	} type_id_name_pair[] = {
		{ TYPE_BOOL, "boolean" },
		{ TYPE_DOUBLE, "number" },
#if LUA_VERSION_NUM >= 503
		{ TYPE_LONG, "integer" },
#endif
		{ TYPE_STRING, "string" },
		{ TYPE_PTR, "userdata" },
		{ TYPE_NULL, "nil" },
		{ TYPE_FUNCTION, "function" },
		{ TYPE_MAP, "table" },
	};

	size_t index, size = sizeof(type_id_name_pair) / sizeof(type_id_name_pair[0]);

	for (index = 0; index < size; ++index)
	{
		struct type_type *t = type_create(type_id_name_pair[index].id, type_id_name_pair[index].name, NULL, NULL);

		if (t == NULL)
		{
			return 1;
		}

		if (loader_impl_type_define(impl, type_name(t), t) != 0)
		{
			type_destroy(t);
			return 1;
		}
	}

	return 0;
}

loader_impl_data lua_loader_impl_initialize(struct loader_impl_type *impl, struct configuration_type *config)
{
	struct loader_impl_lua_type *lua_impl = (struct loader_impl_lua_type *)malloc(sizeof(struct loader_impl_lua_type));

	(void)config;

	if (lua_impl == NULL)
	{
		return NULL;
	}

	if (lua_loader_impl_initialize_types(impl) != 0)
	{
		free(lua_impl);
		return NULL;
	}

	lua_impl->vm = luaL_newstate();
	if (lua_impl->vm == NULL)
	{
		free(lua_impl);
		return NULL;
	}

	lua_impl->execution_paths = vector_create_type(char *);
	if (lua_impl->execution_paths == NULL)
	{
		lua_close(lua_impl->vm);
		free(lua_impl);
		return NULL;
	}

	luaL_openlibs(lua_impl->vm);

	lua_pushcfunction(lua_impl->vm, &lua_loader_error_handler);
	lua_impl->error_handler_ref = luaL_ref(lua_impl->vm, LUA_REGISTRYINDEX);

	loader_initialization_register(impl);

	return lua_impl;
}

int lua_loader_impl_execution_path(struct loader_impl_type *impl, const loader_path path)
{
	struct loader_impl_lua_type *lua_impl = (struct loader_impl_lua_type *)loader_impl_get(impl);
	lua_State *L = lua_impl->vm;
	size_t path_len = strlen(path);
	char *path_copy;

	lua_getglobal(L, "package");
	lua_getfield(L, -1, "path");

	const char *current_path = lua_tostring(L, -1);
	if (current_path == NULL)
	{
		lua_pop(L, 2);
		return 1;
	}

	size_t current_len = strlen(current_path);
	size_t new_len = current_len + 1 + path_len + 4;
	char *new_path = (char *)malloc(new_len);

	if (new_path == NULL)
	{
		lua_pop(L, 2);
		return 1;
	}

	snprintf(new_path, new_len, "%s;%s/?.lua", current_path, path);

	lua_pushstring(L, new_path);
	lua_setfield(L, -3, "path");
	lua_pop(L, 2);

	free(new_path);

	/* Store path in execution_paths vector for relative file lookups */
	path_copy = strdup(path);
	if (path_copy == NULL)
	{
		return 1;
	}

	vector_push_back(lua_impl->execution_paths, &path_copy);

	return 0;
}

static int lua_loader_impl_try_load_file_handle(lua_State *L, const char *path, int env_ref)
{
	if (luaL_loadfile(L, path) != 0)
	{
		return 1;
	}

	lua_rawgeti(L, LUA_REGISTRYINDEX, env_ref);

	if (lua_setfenv(L, -2) == 0)
	{
		lua_pop(L, 1);
		lua_pushstring(L, "failed to set chunk environment");
		return 1;
	}

	if (lua_pcall(L, 0, 0, 0) != 0)
	{
		return 1;
	}

	return 0;
}

static int lua_loader_impl_error_capture(lua_State *L, char **error, size_t *size)
{
	size_t error_size = 0;
	const char *error_text = lua_tolstring(L, -1, &error_size);
	char *copy = NULL;
	int result = 1;

	if (error_text == NULL)
	{
		goto pop_error_message;
	}

	/* Copy the error before popping it from the Lua VM stack */
	++error_size;
	copy = (char *)malloc(error_size);

	if (copy == NULL)
	{
		goto pop_error_message;
	}

	strncpy(copy, error_text, error_size);
	result = 0;

pop_error_message:
	lua_pop(L, 1);
	*error = copy;
	*size = error_size;
	return result;
}

static int lua_loader_impl_load_from_file_handle(struct loader_impl_lua_type *lua_impl, const char *path, struct loader_impl_lua_handle_type *handle)
{
	char *error_message = NULL;
	size_t error_size = 0;

	if (lua_loader_impl_try_load_file_handle(lua_impl->vm, path, handle->env_ref) != 0)
	{
		if (lua_loader_impl_error_capture(lua_impl->vm, &error_message, &error_size) != 0)
		{
			log_write("metacall", LOG_LEVEL_ERROR, "Lua failed to load file %s: %s", path, error_message);
			return 1;
		}

		return 1;
	}

	return 0;
}

loader_handle lua_loader_impl_load_from_file(struct loader_impl_type *impl, const loader_path paths[], size_t size, struct value_type *data)
{
	struct loader_impl_lua_type *lua_impl = (struct loader_impl_lua_type *)loader_impl_get(impl);
	struct loader_impl_lua_handle_type *handle;
	size_t iterator;

	(void)data;

	if (size == 0)
	{
		return NULL;
	}

	handle = (struct loader_impl_lua_handle_type *)malloc(sizeof(struct loader_impl_lua_handle_type));

	if (handle == NULL)
	{
		return NULL;
	}

	handle->env_ref = LUA_REFNIL;

	if (lua_loader_impl_handle_env_create(lua_impl->vm, &handle->env_ref) != 0)
	{
		free(handle);
		return NULL;
	}

	for (iterator = 0; iterator < size; ++iterator)
	{
		const char *path = paths[iterator];
		int loaded = 0;

		/* Try to load directly first (absolute or relative to CWD) */
		if (lua_loader_impl_load_from_file_handle(lua_impl, path, handle) == 0)
		{
			continue;
		}

		if (portability_path_is_relative(path, strnlen(path, LOADER_PATH_SIZE) + 1) == 0)
		{
			/* Try execution paths for relative paths */
			size_t exec_path_count = vector_size(lua_impl->execution_paths);
			size_t exec_path_iterator;

			for (exec_path_iterator = 0; exec_path_iterator < exec_path_count; ++exec_path_iterator)
			{
				char *exec_path = vector_at_type(lua_impl->execution_paths, exec_path_iterator, char *);
				loader_path join_path;

				portability_path_join(exec_path, strnlen(exec_path, LOADER_PATH_SIZE) + 1,
					path, strnlen(path, LOADER_PATH_SIZE) + 1, join_path, LOADER_PATH_SIZE);

				if (lua_loader_impl_load_from_file_handle(lua_impl, join_path, handle) == 0)
				{
					loaded = 1;
					break;
				}
			}
		}

		if (!loaded)
		{
			log_write("metacall", LOG_LEVEL_ERROR, "Lua failed to load file %s: File not found", path);
			free(handle);
			return NULL;
		}
	}

	return (loader_handle)handle;
}

loader_handle lua_loader_impl_load_from_memory(struct loader_impl_type *impl, const loader_name name, const char *buffer, size_t size, struct value_type *data)
{
	struct loader_impl_lua_type *lua_impl = (struct loader_impl_lua_type *)loader_impl_get(impl);
	struct loader_impl_lua_handle_type *handle;
	size_t buffer_size = size;

	(void)data;

	/* Exclude null terminator if present, luaL_loadbuffer expects source code only */
	if (buffer_size > 0 && buffer[buffer_size - 1] == '\0')
	{
		buffer_size--;
	}

	handle = (struct loader_impl_lua_handle_type *)malloc(sizeof(struct loader_impl_lua_handle_type));
	if (handle == NULL)
	{
		return NULL;
	}

	handle->env_ref = LUA_REFNIL;

	if (lua_loader_impl_handle_env_create(lua_impl->vm, &handle->env_ref) != 0)
	{
		free(handle);
		return NULL;
	}

	if (luaL_loadbuffer(lua_impl->vm, buffer, buffer_size, name) != 0)
	{
		log_write("metacall", LOG_LEVEL_ERROR, "Lua failed to load buffer %s: %s",
			name, lua_tostring(lua_impl->vm, -1));
		lua_pop(lua_impl->vm, 1);
		luaL_unref(lua_impl->vm, LUA_REGISTRYINDEX, handle->env_ref);
		free(handle);
		return NULL;
	}

	lua_rawgeti(lua_impl->vm, LUA_REGISTRYINDEX, handle->env_ref);

	if (lua_setfenv(lua_impl->vm, -2) == 0)
	{
		lua_pop(lua_impl->vm, 1);
		luaL_unref(lua_impl->vm, LUA_REGISTRYINDEX, handle->env_ref);
		free(handle);
		return NULL;
	}

	if (lua_pcall(lua_impl->vm, 0, 0, 0) != 0)
	{
		log_write("metacall", LOG_LEVEL_ERROR, "Lua failed to execute buffer %s: %s",
			name, lua_tostring(lua_impl->vm, -1));
		lua_pop(lua_impl->vm, 1);
		luaL_unref(lua_impl->vm, LUA_REGISTRYINDEX, handle->env_ref);
		free(handle);
		return NULL;
	}

	log_write("metacall", LOG_LEVEL_DEBUG, "Lua module %s loaded from memory", name);

	return (loader_handle)handle;
}

loader_handle lua_loader_impl_load_from_package(struct loader_impl_type *impl, const loader_path path, struct value_type *data)
{
	(void)impl;
	(void)path;
	(void)data;

	log_write("metacall", LOG_LEVEL_WARNING, "Lua load_from_package not implemented");

	return NULL;
}

int lua_loader_impl_clear(struct loader_impl_type *impl, loader_handle handle)
{
	struct loader_impl_lua_handle_type *lua_handle = (struct loader_impl_lua_handle_type *)handle;

	(void)impl;

	if (lua_handle != NULL)
	{
		struct loader_impl_lua_type *lua_impl = (struct loader_impl_lua_type *)loader_impl_get(impl);

		if (lua_handle->env_ref != LUA_REFNIL)
		{
			luaL_unref(lua_impl->vm, LUA_REGISTRYINDEX, lua_handle->env_ref);
		}

		free(lua_handle);

		return 0;
	}

	return 1;
}

static int function_lua_interface_create(struct function_type *func, function_impl impl)
{
	(void)func;
	(void)impl;
	return 0;
}

static struct value_type *lua_loader_impl_exception_value(lua_State *L, int status)
{
	const char *error_message = lua_tostring(L, -1);
	const char *message = error_message != NULL ? error_message : "";

	struct exception_type *ex = exception_create_const(message, "LuaError", (int64_t)status, "");

	if (ex == NULL)
	{
		return NULL;
	}

	return value_create_exception(ex);
}

static struct value_type *lua_loader_impl_throwable_value(lua_State *L, int status)
{
	struct value_type *v = lua_loader_impl_exception_value(L, status);

	if (v == NULL)
	{
		return NULL;
	}

	struct throwable_type *th = throwable_create(v);

	return value_create_throwable(th);
}

static struct value_type *function_lua_interface_invoke(struct function_type *func, function_impl impl, struct value_type *args[], size_t size)
{
	struct loader_impl_lua_function_type *lua_func = (struct loader_impl_lua_function_type *)impl;
	struct loader_impl_lua_type *lua_impl = (struct loader_impl_lua_type *)loader_impl_get(lua_func->impl);
	lua_State *L = lua_impl->vm;
	struct signature_type *s = function_signature(func);
	struct type_type *ret_type = signature_get_return(s);
	size_t args_count;
	struct value_type *ret = NULL;
	int top;
	int capture_results;

	lua_rawgeti(L, LUA_REGISTRYINDEX, lua_impl->error_handler_ref);
	int errfunc_idx = lua_gettop(L);
	top = errfunc_idx;
	capture_results = type_index(ret_type) != TYPE_NULL;

	lua_rawgeti(L, LUA_REGISTRYINDEX, lua_func->func_ref);

	for (args_count = 0; args_count < size; ++args_count)
	{
		struct value_type *arg_value = args[args_count];
		loader_impl_lua_value_to_lua(L, arg_value);
	}

	int nresults = capture_results ? LUA_MULTRET : 0;

	int status = lua_pcall(L, (int)size, nresults, errfunc_idx);

	if (status != 0)
	{
		ret = lua_loader_impl_throwable_value(L, status);
		lua_pop(L, 1);				/* Pop error message */
		lua_remove(L, errfunc_idx); /* Remove error handler */
		return ret;
	}

	if (capture_results && lua_gettop(L) > errfunc_idx)
	{
		int result_count = lua_gettop(L) - errfunc_idx;

		if (result_count == 1)
		{
			ret = loader_impl_lua_lua_to_value(L, -1);
			lua_pop(L, 1);
		}
		else if (result_count > 1)
		{
			ret = value_create_array(NULL, (size_t)result_count);

			if (ret != NULL)
			{
				struct value_type **ret_values = value_to_array(ret);
				int first_result_idx = top + 1;

				for (int i = 0; i < result_count; ++i)
				{
					ret_values[i] = loader_impl_lua_lua_to_value(L, first_result_idx + i);
					if (ret_values[i] == NULL)
					{
						value_type_destroy(ret);
						ret = NULL;
						break;
					}
				}
			}

			lua_pop(L, result_count);
		}
	}

	lua_remove(L, errfunc_idx);

	return ret;
}

static struct value_type *function_lua_interface_await(struct function_type *func, function_impl impl, struct value_type *args[], size_t size, function_resolve_callback resolve_callback, function_reject_callback reject_callback, void *context)
{
	(void)func;
	(void)impl;
	(void)args;
	(void)size;
	(void)resolve_callback;
	(void)reject_callback;
	(void)context;

	log_write("metacall", LOG_LEVEL_WARNING, "Lua async/await not implemented");

	return NULL;
}

static void function_lua_interface_destroy(struct function_type *func, function_impl impl)
{
	struct loader_impl_lua_function_type *lua_func = (struct loader_impl_lua_function_type *)impl;
	struct loader_impl_lua_type *lua_impl = (struct loader_impl_lua_type *)loader_impl_get(lua_func->impl);

	(void)func;

	if (lua_func != NULL)
	{
		if (lua_func->func_ref != LUA_REFNIL)
		{
			luaL_unref(lua_impl->vm, LUA_REGISTRYINDEX, lua_func->func_ref);
		}
		free(lua_func);
	}
}

static struct function_interface_type *function_lua_singleton(void)
{
	static struct function_interface_type lua_interface = {
		&function_lua_interface_create,
		&function_lua_interface_invoke,
		&function_lua_interface_await,
		&function_lua_interface_destroy
	};

	return &lua_interface;
}

int lua_loader_impl_discover(struct loader_impl_type *impl, loader_handle handle, struct context_type *ctx)
{
	struct loader_impl_lua_type *lua_impl = (struct loader_impl_lua_type *)loader_impl_get(impl);
	struct loader_impl_lua_handle_type *lua_handle = (struct loader_impl_lua_handle_type *)handle;
	lua_State *L = lua_impl->vm;
	struct scope_type *sp = context_scope(ctx);
	int top = lua_gettop(L);

	lua_rawgeti(L, LUA_REGISTRYINDEX, lua_handle->env_ref);
	int env_table_idx = lua_gettop(L);
	lua_pushnil(L);

	while (lua_next(L, env_table_idx) != 0)
	{
		if (lua_isfunction(L, -1) && lua_type(L, -2) == LUA_TSTRING)
		{
			const char *func_name = lua_tostring(L, -2);
			struct loader_impl_lua_function_type *lua_func;

			if (scope_get(sp, func_name) != NULL)
			{
				lua_pop(L, 1);
				continue;
			}

			lua_func = (struct loader_impl_lua_function_type *)malloc(sizeof(struct loader_impl_lua_function_type));
			if (lua_func == NULL)
			{
				lua_pop(L, 2);
				lua_settop(L, top);
				return 1;
			}

			lua_pushvalue(L, -1);
			lua_func->func_ref = luaL_ref(L, LUA_REGISTRYINDEX);
			lua_func->impl = impl;

			/* Get parameter count using debug.getinfo */
			int nparams = 0;
			int isvararg = 0;
			int getinfo_top = lua_gettop(L);
			lua_getglobal(L, "debug");
			if (lua_istable(L, -1))
			{
				lua_getfield(L, -1, "getinfo");
				if (lua_isfunction(L, -1))
				{
					lua_pushvalue(L, -3);	/* Push the function */
					lua_pushstring(L, "u"); /* 'u' for nups in Lua 5.1/LuaJIT */
					if (lua_pcall(L, 2, 1, 0) == 0 && lua_istable(L, -1))
					{
						lua_getfield(L, -1, "nparams");
						if (lua_isnumber(L, -1))
						{
							nparams = (int)lua_tointeger(L, -1);
						}
						lua_pop(L, 1);

						/* Check if function is variadic */
						lua_getfield(L, -1, "isvararg");
						if (lua_isboolean(L, -1))
						{
							isvararg = lua_toboolean(L, -1);
						}
						lua_pop(L, 1);
					}
					/* Pop result table or error */
					lua_pop(L, 1);
				}
				else
				{
					lua_pop(L, 1); /* Pop getinfo if not a function */
				}
			}
			lua_pop(L, 1);				/* Pop debug table */
			lua_settop(L, getinfo_top); /* Restore stack to known state */

			if (isvararg)
			{
				nparams = 64; /* Allow up to 64 arguments for variadic functions */
			}

			if (nparams < 0)
			{
				nparams = 0;
			}

			struct function_type *f = function_create(func_name, (size_t)nparams, lua_func, &function_lua_singleton);
			if (f == NULL)
			{
				luaL_unref(L, LUA_REGISTRYINDEX, lua_func->func_ref);
				free(lua_func);
				lua_pop(L, 2);
				lua_settop(L, top);
				return 1;
			}

			struct signature_type *s = function_signature(f);
			signature_set_return(s, NULL);

			/* Set signature parameters */
			for (size_t i = 0; i < (size_t)nparams; ++i)
			{
				// TODO: Implement getting the function names for at least LuaJIT 5.1
				signature_set(s, i, "", NULL);
			}

			struct value_type *v = value_create_function(f);
			if (scope_define(sp, function_name(f), v) != 0)
			{
				value_type_destroy(v);
				lua_pop(L, 2);
				lua_settop(L, top);
				return 1;
			}
		}
		lua_pop(L, 1);
	}

	lua_settop(L, top);

	return 0;
}

int lua_loader_impl_destroy(struct loader_impl_type *impl)
{
	struct loader_impl_lua_type *lua_impl = (struct loader_impl_lua_type *)loader_impl_get(impl);

	if (lua_impl != NULL)
	{
		loader_unload_children(impl);

		if (lua_impl->vm != NULL)
		{
			lua_close(lua_impl->vm);
		}

		/* Clean up execution_paths vector */
		if (lua_impl->execution_paths != NULL)
		{
			size_t path_count = vector_size(lua_impl->execution_paths);
			for (size_t i = 0; i < path_count; ++i)
			{
				char **path = vector_at(lua_impl->execution_paths, i);
				free(*path);
			}
			vector_destroy(lua_impl->execution_paths);
		}

		free(lua_impl);
		return 0;
	}

	return 1;
}
