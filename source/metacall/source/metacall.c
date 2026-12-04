/*
 *	MetaCall Library by Parra Studios
 *	A library for providing a foreign function interface calls.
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

#include <metacall/metacall.h>
#include <metacall/metacall_loaders.h>

#include <loader/loader.h>

#include <reflect/reflect.h>

#include <configuration/configuration.h>

#include <log/log.h>

#include <serial/serial.h>

#include <detour/detour.h>

#include <environment/environment_variable.h>

#include <portability/portability_assert.h>
#include <portability/portability_atexit.h>
#include <portability/portability_constructor.h>

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

/* -- Definitions -- */

#define METACALL_ARGS_SIZE 0x10
#define METACALL_SERIAL	   "simd_json"
#define METACALL_DETOUR	   "plthook"

/* -- Type Definitions -- */

typedef struct value_type *(*method_invoke_ptr)(void *, struct method_type *, struct value_type *[], size_t);

/* -- Static Assertions -- */

portability_static_assert(((int)TEMPLATE_ARGUMENT_TYPE == (int)METACALL_TEMPLATE_ARGUMENT_TYPE) &&
							  ((int)TEMPLATE_ARGUMENT_CLASS == (int)METACALL_TEMPLATE_ARGUMENT_CLASS) &&
							  ((int)TEMPLATE_ARGUMENT_TEMPLATE == (int)METACALL_TEMPLATE_ARGUMENT_TEMPLATE),
	"Internal reflect template argument kinds do not match with public metacall API template argument kinds");

/* -- Global Variables -- */

metacall_value_t *metacall_null_args[1] = { NULL };

/* -- Private Variables -- */

static int metacall_initialize_flag = 1;
static int metacall_log_null_flag = 1;
static int metacall_config_flags = 0;
static int metacall_initialize_argc = 0;
static char **metacall_initialize_argv = NULL;
static metacall_handle_t *plugin_extension_handle = NULL;
static metacall_handle_t *plugin_core_handle = NULL;
static loader_path plugin_path = { 0 };

/* -- Private Methods -- */

static int metacall_plugin_extension_load(void);
static struct value_type *metacallv_method(void *target, const char *name, method_invoke_ptr call, struct vector_type *v, struct value_type *args[], size_t size);
static type_id *metacall_type_ids(struct value_type *args[], size_t size);
static void metacall_detour_destructor(void);

/* -- Costructors -- */

portability_constructor(metacall_constructor)
{
	if (metacall_initialize_flag == 1)
	{
		const char *metacall_host = environment_variable_get("METACALL_HOST", NULL);

		/* Initialize at exit handlers */
		portability_atexit_initialize();

		/* We are running from a different host, initialize the loader of the host
		* and redirect it to the existing symbols, also avoiding initialization
		* and destruction of the runtime as it is being managed externally to MetaCall */
		if (metacall_host != NULL)
		{
			static const char host_str[] = "host";

			struct metacall_initialize_configuration_type config[] = {
				{ metacall_host, metacall_value_create_map(NULL, 1) },
				{ NULL, NULL }
			};

			/* Initialize the loader options with a map defining its options to { "host": true } */
			struct value_type **host_tuple, **options_map = metacall_value_to_map(config[0].options);

			options_map[0] = metacall_value_create_array(NULL, 2);

			host_tuple = metacall_value_to_array(options_map[0]);

			host_tuple[0] = metacall_value_create_string(host_str, sizeof(host_str) - 1);
			host_tuple[1] = metacall_value_create_bool(1);

			/* Initialize MetaCall with extra options, defining the host properly */
			if (metacall_initialize_ex(config) != 0)
			{
				log_write("metacall", LOG_LEVEL_ERROR, "MetaCall host constructor failed to initialize");
				exit(1);
			}

			/* Register the destructor on exit */
			portability_atexit_register(metacall_destroy);
		}
	}
}

/* -- Methods -- */

const char *metacall_serial(void)
{
	static const char metacall_serial_str[] = METACALL_SERIAL;

	return metacall_serial_str;
}

const char *metacall_detour(void)
{
	static const char metacall_detour_str[] = METACALL_DETOUR;

	return metacall_detour_str;
}

void metacall_log_null(void)
{
	metacall_log_null_flag = 0;
}

void metacall_flags(int flags)
{
	metacall_config_flags = flags;
}

int metacall_plugin_extension_load(void)
{
	static const char *ext_scripts[] = {
		"plugin_extension"
	};
	static const char plugin_suffix[] = "plugins";
	const char *library_path = loader_library_path();
	size_t plugin_path_size;
	struct value_type *args[2];
	void *ret;
	int result = 1;

	/* Load the plugin extension */
	if (metacall_load_from_file("ext", ext_scripts, sizeof(ext_scripts) / sizeof(ext_scripts[0]), &plugin_extension_handle) != 0)
	{
		goto plugin_extension_error;
	}

	/* Get the plugin path */
	plugin_path_size = portability_path_join(library_path, strnlen(library_path, PORTABILITY_PATH_SIZE) + 1, plugin_suffix, sizeof(plugin_suffix), plugin_path, PORTABILITY_PATH_SIZE);

	/* Load core plugins into plugin extension handle */
	args[0] = metacall_value_create_string(plugin_path, plugin_path_size - 1);
	args[1] = metacall_value_create_ptr(&plugin_core_handle);
	ret = metacallhv_s(plugin_extension_handle, "plugin_load_from_path", args, sizeof(args) / sizeof(args[0]));

	if (ret == NULL)
	{
		goto plugin_load_from_path_error;
	}

	if (metacall_value_id(ret) != METACALL_INT)
	{
		goto plugin_load_from_path_type_error;
	}

	/* Retrieve the result value */
	result = metacall_value_to_int(ret);

plugin_load_from_path_type_error:
	metacall_value_destroy(ret);
plugin_load_from_path_error:
	metacall_value_destroy(args[0]);
	metacall_value_destroy(args[1]);
plugin_extension_error:
	return result;
}

void metacall_detour_destructor(void)
{
	/* Destroy link */
	metacall_link_destroy();

	/* Destroy fork */
#ifdef METACALL_FORK_SAFE
	if (metacall_config_flags & METACALL_FLAGS_FORK_SAFE)
	{
		metacall_fork_destroy();
	}
#endif /* METACALL_FORK_SAFE */

	/* Destroy detour */
	detour_destroy();
}

int metacall_initialize(void)
{
	struct memory_allocator_type *allocator;

	if (metacall_initialize_flag == 0)
	{
		log_write("metacall", LOG_LEVEL_DEBUG, "MetaCall already initialized");

		return 0;
	}

	/* Initialize logs by default to stdout if none has been defined */
	if (metacall_log_null_flag != 0 && log_size() == 0)
	{
		metacall_log_stdio_t log_stdio;

		log_stdio.stream = stdout;

		if (metacall_log(METACALL_LOG_STDIO, (void *)&log_stdio) != 0)
		{
			return 1;
		}

		log_write("metacall", LOG_LEVEL_DEBUG, "MetaCall default logger to stdout initialized");
	}

	log_write("metacall", LOG_LEVEL_DEBUG, "Initializing MetaCall");

	/* Initialize MetaCall version environment variable */
	if (environment_variable_set_expand(METACALL_VERSION) != 0)
	{
		log_write("metacall", LOG_LEVEL_ERROR, "MetaCall environment variables could not be initialized");
		return 1;
	}

	/* Initialize detours */
	{
		if (detour_initialize() != 0)
		{
			log_write("metacall", LOG_LEVEL_ERROR, "MetaCall invalid detour initialization");
			return 1;
		}

#ifdef METACALL_FORK_SAFE
		if (metacall_config_flags & METACALL_FLAGS_FORK_SAFE)
		{
			if (metacall_fork_initialize() != 0)
			{
				log_write("metacall", LOG_LEVEL_ERROR, "Invalid MetaCall fork initialization");
				return 1;
			}

			log_write("metacall", LOG_LEVEL_DEBUG, "MetaCall fork initialized");
		}
#endif /* METACALL_FORK_SAFE */

		/* Define destructor for detouring (it must be executed at the end to prevent problems with fork mechanisms) */
		portability_atexit_register(metacall_detour_destructor);
	}

	/* Initialize configuration and serializer */
	allocator = memory_allocator_std(&malloc, &realloc, &free);

	if (configuration_initialize(metacall_serial(), NULL, allocator) != 0)
	{
		log_write("metacall", LOG_LEVEL_ERROR, "Invalid MetaCall configuration initialization");

		memory_allocator_destroy(allocator);

		return 1;
	}

	memory_allocator_destroy(allocator);

	/* TODO: Improve log initialization and configuration */
	{
		struct configuration_type *config = configuration_scope(CONFIGURATION_GLOBAL_SCOPE);

		if (config != NULL)
		{
			struct value_type *level = configuration_value_type(config, "log_level", TYPE_STRING);

			if (level != NULL)
			{
				const char *level_str = (const char *)value_to_string(level);

				if (log_level("metacall", level_str, value_type_size(level) - 1) != 0)
				{
					log_write("metacall", LOG_LEVEL_ERROR, "Invalid MetaCall configuration log_level, %s is not valid", level_str);
				}
				else
				{
					log_write("metacall", LOG_LEVEL_DEBUG, "Set MetaCall log level to %s", level_str);
				}
			}
		}
	}

	/* Initialize loader subsystem */
	if (loader_initialize() != 0)
	{
		configuration_destroy();

		return 1;
	}

	/* Initialize link */
	if (metacall_link_initialize() != 0)
	{
		log_write("metacall", LOG_LEVEL_ERROR, "Invalid MetaCall link initialization");
	}

	/* Load core plugins */
	if (metacall_plugin_extension_load() != 0)
	{
		log_write("metacall", LOG_LEVEL_WARNING, "MetaCall Plugin Extension could not be loaded");
	}

	metacall_initialize_flag = 0;

	return 0;
}

int metacall_initialize_ex(struct metacall_initialize_configuration_type initialize_config[])
{
	size_t index = 0;

	if (metacall_initialize() == 1)
	{
		return 1;
	}

	while (!(initialize_config[index].tag == NULL && initialize_config[index].options == NULL))
	{
		if (loader_set_options(initialize_config[index].tag, initialize_config[index].options) != 0)
		{
			log_write("metacall", LOG_LEVEL_ERROR, "MetaCall failed to set options of '%s_loader'", initialize_config[index].tag);
			return 1;
		}

		++index;
	}

	return 0;
}

void metacall_initialize_args(int argc, char *argv[])
{
	metacall_initialize_argc = argc;
	metacall_initialize_argv = argv;
}

char **metacall_argv(void)
{
	return metacall_initialize_argv;
}

int metacall_argc(void)
{
	return metacall_initialize_argc;
}

int metacall_is_initialized(const char *tag)
{
	if (tag == NULL)
	{
		return metacall_initialize_flag;
	}

	return loader_is_initialized(tag);
}

int metacall_loader_types(const char *tag, struct metacall_loader_type **out_array, size_t *size)
{
	struct set_type *types;
	struct set_iterator_type it;
	size_t type_it = 0;

	if (tag == NULL || out_array == NULL || size == NULL)
	{
		goto args_error;
	}

	types = loader_get_types(tag);

	if (types == NULL)
	{
		goto invalid_types_error;
	}

	*size = set_size(types);

	if (*size == 0)
	{
		*out_array = NULL;
		return 0;
	}

	*out_array = malloc((*size) * sizeof(struct metacall_loader_type));

	if (*out_array == NULL)
	{
		goto invalid_types_error;
	}

	for (set_iterator_begin(&it, types); set_iterator_end(&it) != 0; set_iterator_next(&it), ++type_it)
	{
		struct type_type *t = (struct type_type *)set_iterator_value(&it);

		(*out_array)[type_it].name = type_name(t);
		(*out_array)[type_it].id = type_index(t);
		(*out_array)[type_it].t = t;
	}

	return 0;

invalid_types_error:
	*out_array = NULL;
	*size = 0;
args_error:
	return 1;
}

int metacall_loader_type(const char *tag, const char *name, struct metacall_loader_type *out)
{
	struct set_type *types;
	struct type_type *t;

	if (out == NULL)
	{
		return 1;
	}

	if (tag == NULL || name == NULL)
	{
		goto type_error;
	}

	types = loader_get_types(tag);

	if (types == NULL)
	{
		goto type_error;
	}

	t = (struct type_type *)set_get(types, (const set_key)name);

	if (t == NULL)
	{
		goto type_error;
	}

	out->name = type_name(t);
	out->id = type_index(t);
	out->t = t;

	return 0;

type_error:
	out->name = NULL;
	out->id = METACALL_INVALID;
	out->t = NULL;
	return 1;
}

size_t metacall_args_size(void)
{
	static const size_t args_size = METACALL_ARGS_SIZE;

	return args_size;
}

int metacall_execution_path(const char *tag, const char *path)
{
	loader_path path_impl;
	size_t length;

	if (tag == NULL || path == NULL)
	{
		return 1;
	}

	length = strnlen(path, LOADER_PATH_SIZE);

	if (length >= LOADER_PATH_SIZE)
	{
		log_write("metacall", LOG_LEVEL_ERROR, "Path size too large");
		return 1;
	}

	strncpy(path_impl, path, length);
	path_impl[length] = '\0';

	return loader_execution_path(tag, path_impl);
}

int metacall_execution_path_s(const char *tag, size_t tag_length, const char *path, size_t path_length)
{
	loader_path path_impl;
	loader_tag tag_impl;

	if (tag == NULL || tag_length == 0 || tag_length >= LOADER_TAG_SIZE || path == NULL || path_length == 0 || path_length >= LOADER_PATH_SIZE)
	{
		return 1;
	}

	strncpy(path_impl, path, path_length);
	strncpy(tag_impl, tag, tag_length);

	path_impl[path_length] = '\0';
	tag_impl[tag_length] = '\0';

	return loader_execution_path(tag_impl, path_impl);
}

int metacall_load_from_file(const char *tag, const char *paths[], size_t size, metacall_handle_t **handle)
{
	return metacall_load_from_file_ex(tag, paths, size, handle, NULL);
}

int metacall_load_from_file_ex(const char *tag, const char *paths[], size_t size, metacall_handle_t **handle, metacall_value_t *data)
{
	loader_path *path_impl;
	size_t iterator;
	int result = 1;

	if (size == 0)
	{
		goto input_error;
	}

	path_impl = (loader_path *)malloc(sizeof(loader_path) * size);

	if (path_impl == NULL)
	{
		goto input_error;
	}

	for (iterator = 0; iterator < size; ++iterator)
	{
		size_t length;

		if (paths[iterator] == NULL)
		{
			goto malloc_error;
		}

		length = strnlen(paths[iterator], LOADER_PATH_SIZE);

		if (length >= LOADER_PATH_SIZE)
		{
			goto malloc_error;
		}

		strncpy(path_impl[iterator], paths[iterator], length);
		path_impl[iterator][length] = '\0';
	}

	result = loader_load_from_file(tag, (const loader_path *)path_impl, size, handle, data);

malloc_error:
	free(path_impl);
input_error:
	return result;
}

int metacall_load_from_memory(const char *tag, const char *buffer, size_t size, metacall_handle_t **handle)
{
	return metacall_load_from_memory_ex(tag, buffer, size, handle, NULL);
}

int metacall_load_from_memory_ex(const char *tag, const char *buffer, size_t size, metacall_handle_t **handle, metacall_value_t *data)
{
	return loader_load_from_memory(tag, buffer, size, handle, data);
}

int metacall_load_from_package(const char *tag, const char *path, metacall_handle_t **handle)
{
	return metacall_load_from_package_ex(tag, path, handle, NULL);
}

int metacall_load_from_package_ex(const char *tag, const char *path, metacall_handle_t **handle, metacall_value_t *data)
{
	return loader_load_from_package(tag, path, handle, data);
}

int metacall_load_from_configuration(const char *path, metacall_handle_t **handle, void *allocator)
{
	return loader_load_from_configuration(path, handle, allocator);
}

metacall_value_t *metacallv(const char *name, metacall_value_t *args[])
{
	struct value_type *f_val = loader_get(name);
	struct function_type *f = NULL;

	if (value_type_id(f_val) == TYPE_FUNCTION)
	{
		f = value_to_function(f_val);
	}

	return metacallfv(f, args);
}

metacall_value_t *metacallv_s(const char *name, metacall_value_t *args[], size_t size)
{
	struct value_type *f_val = loader_get(name);
	struct function_type *f = NULL;

	if (value_type_id(f_val) == TYPE_FUNCTION)
	{
		f = value_to_function(f_val);
	}

	return metacallfv_s(f, args, size);
}

metacall_value_t *metacallhv(metacall_handle_t *handle, const char *name, metacall_value_t *args[])
{
	if (loader_impl_handle_validate(handle) != 0)
	{
		// TODO: Implement type error return a value
		log_write("metacall", LOG_LEVEL_ERROR, "Handle %p passed to metacallhv is not valid", handle);
		return NULL;
	}

	struct value_type *f_val = loader_handle_get(handle, name);
	struct function_type *f = NULL;

	if (value_type_id(f_val) == TYPE_FUNCTION)
	{
		f = value_to_function(f_val);
	}

	return metacallfv(f, args);
}

metacall_value_t *metacallhv_s(metacall_handle_t *handle, const char *name, metacall_value_t *args[], size_t size)
{
	if (loader_impl_handle_validate(handle) != 0)
	{
		// TODO: Implement type error return a value
		log_write("metacall", LOG_LEVEL_ERROR, "Handle %p passed to metacallhv_s is not valid", handle);
		return NULL;
	}

	struct value_type *f_val = loader_handle_get(handle, name);
	struct function_type *f = NULL;

	if (value_type_id(f_val) == TYPE_FUNCTION)
	{
		f = value_to_function(f_val);
	}

	return metacallfv_s(f, args, size);
}

metacall_value_t *metacall(const char *name, ...)
{
	struct value_type *f_val = loader_get(name);
	struct function_type *f = NULL;

	if (value_type_id(f_val) == TYPE_FUNCTION)
	{
		f = value_to_function(f_val);
	}

	if (f != NULL)
	{
		struct value_type *args[METACALL_ARGS_SIZE];

		struct value_type *ret = NULL;

		struct signature_type *s = function_signature(f);

		size_t iterator, args_count = signature_count(s);

		va_list va;

		va_start(va, name);

		for (iterator = 0; iterator < args_count; ++iterator)
		{
			struct type_type *t = signature_get_type(s, iterator);

			type_id id = type_index(t);

			if (id == TYPE_BOOL)
			{
				args[iterator] = value_create_bool((boolean)va_arg(va, unsigned int));
			}
			else if (id == TYPE_CHAR)
			{
				args[iterator] = value_create_char((char)va_arg(va, int));
			}
			else if (id == TYPE_SHORT)
			{
				args[iterator] = value_create_short((short)va_arg(va, int));
			}
			else if (id == TYPE_INT)
			{
				args[iterator] = value_create_int(va_arg(va, int));
			}
			else if (id == TYPE_LONG)
			{
				args[iterator] = value_create_long(va_arg(va, long));
			}
			else if (id == TYPE_FLOAT)
			{
				args[iterator] = value_create_float((float)va_arg(va, double));
			}
			else if (id == TYPE_DOUBLE)
			{
				args[iterator] = value_create_double(va_arg(va, double));
			}
			else if (id == TYPE_STRING)
			{
				const char *str = va_arg(va, const char *);

				args[iterator] = value_create_string(str, strlen(str));
			}
			else if (id == TYPE_PTR)
			{
				args[iterator] = value_create_ptr(va_arg(va, const void *));
			}
			else
			{
				log_write("metacall", LOG_LEVEL_ERROR, "Calling metacall with unsupported type '%s', using null type instead", type_id_name(id));
				args[iterator] = metacall_value_create_null();
			}
		}

		va_end(va);

		ret = function_call(f, args, args_count);

		for (iterator = 0; iterator < args_count; ++iterator)
		{
			value_type_destroy(args[iterator]);
		}

		if (ret != NULL)
		{
			struct type_type *t = signature_get_return(s);

			if (t != NULL)
			{
				type_id id = type_index(t);

				if (id != value_type_id(ret))
				{
					struct value_type *cast_ret = value_type_cast(ret, id);

					return (cast_ret == NULL) ? ret : cast_ret;
				}
			}
		}

		return ret;
	}

	return NULL;
}

metacall_value_t *metacallt(const char *name, const enum metacall_value_id ids[], ...)
{
	struct value_type *f_val = loader_get(name);
	struct function_type *f = NULL;

	if (value_type_id(f_val) == TYPE_FUNCTION)
	{
		f = value_to_function(f_val);
	}

	if (f != NULL)
	{
		struct value_type *args[METACALL_ARGS_SIZE];

		struct value_type *ret = NULL;

		struct signature_type *s = function_signature(f);

		size_t iterator, args_count = signature_count(s);

		va_list va;

		va_start(va, ids);

		for (iterator = 0; iterator < args_count; ++iterator)
		{
			struct type_type *t = signature_get_type(s, iterator);

			type_id id = type_index(t);

			if (t != NULL)
			{
				id = type_index(t);
			}
			else
			{
				id = ids[iterator];
			}

			if (id == TYPE_BOOL)
			{
				args[iterator] = value_create_bool((boolean)va_arg(va, unsigned int));
			}
			else if (id == TYPE_CHAR)
			{
				args[iterator] = value_create_char((char)va_arg(va, int));
			}
			else if (id == TYPE_SHORT)
			{
				args[iterator] = value_create_short((short)va_arg(va, int));
			}
			else if (id == TYPE_INT)
			{
				args[iterator] = value_create_int(va_arg(va, int));
			}
			else if (id == TYPE_LONG)
			{
				args[iterator] = value_create_long(va_arg(va, long));
			}
			else if (id == TYPE_FLOAT)
			{
				args[iterator] = value_create_float((float)va_arg(va, double));
			}
			else if (id == TYPE_DOUBLE)
			{
				args[iterator] = value_create_double(va_arg(va, double));
			}
			else if (id == TYPE_STRING)
			{
				const char *str = va_arg(va, const char *);

				args[iterator] = value_create_string(str, strlen(str));
			}
			else if (id == TYPE_PTR)
			{
				args[iterator] = value_create_ptr(va_arg(va, const void *));
			}
			else
			{
				log_write("metacall", LOG_LEVEL_ERROR, "Calling metacallt with unsupported type '%s', using null type instead", type_id_name(id));
				args[iterator] = metacall_value_create_null();
			}
		}

		va_end(va);

		ret = function_call(f, args, args_count);

		for (iterator = 0; iterator < args_count; ++iterator)
		{
			value_type_destroy(args[iterator]);
		}

		return ret;
	}

	return NULL;
}

metacall_value_t *metacallt_s(const char *name, const enum metacall_value_id ids[], size_t size, ...)
{
	struct value_type *f_val = loader_get(name);
	struct function_type *f = NULL;

	if (value_type_id(f_val) == TYPE_FUNCTION)
	{
		f = value_to_function(f_val);
	}

	if (f != NULL)
	{
		struct value_type *args[METACALL_ARGS_SIZE];

		struct value_type *ret = NULL;

		struct signature_type *s = function_signature(f);

		size_t iterator;

		va_list va;

		va_start(va, size);

		for (iterator = 0; iterator < size; ++iterator)
		{
			struct type_type *t = signature_get_type(s, iterator);

			type_id id = type_index(t);

			if (t != NULL)
			{
				id = type_index(t);
			}
			else
			{
				id = ids[iterator];
			}

			if (id == TYPE_BOOL)
			{
				args[iterator] = value_create_bool((boolean)va_arg(va, unsigned int));
			}
			else if (id == TYPE_CHAR)
			{
				args[iterator] = value_create_char((char)va_arg(va, int));
			}
			else if (id == TYPE_SHORT)
			{
				args[iterator] = value_create_short((short)va_arg(va, int));
			}
			else if (id == TYPE_INT)
			{
				args[iterator] = value_create_int(va_arg(va, int));
			}
			else if (id == TYPE_LONG)
			{
				args[iterator] = value_create_long(va_arg(va, long));
			}
			else if (id == TYPE_FLOAT)
			{
				args[iterator] = value_create_float((float)va_arg(va, double));
			}
			else if (id == TYPE_DOUBLE)
			{
				args[iterator] = value_create_double(va_arg(va, double));
			}
			else if (id == TYPE_STRING)
			{
				const char *str = va_arg(va, const char *);

				args[iterator] = value_create_string(str, strlen(str));
			}
			else if (id == TYPE_PTR)
			{
				args[iterator] = value_create_ptr(va_arg(va, const void *));
			}
			else
			{
				log_write("metacall", LOG_LEVEL_ERROR, "Calling metacallt_s with unsupported type '%s', using null type instead", type_id_name(id));
				args[iterator] = metacall_value_create_null();
			}
		}

		va_end(va);

		ret = function_call(f, args, size);

		for (iterator = 0; iterator < size; ++iterator)
		{
			value_type_destroy(args[iterator]);
		}

		return ret;
	}

	return NULL;
}

metacall_value_t *metacallht_s(metacall_handle_t *handle, const char *name, const enum metacall_value_id ids[], size_t size, ...)
{
	if (loader_impl_handle_validate(handle) != 0)
	{
		// TODO: Implement type error return a value
		log_write("metacall", LOG_LEVEL_ERROR, "Handle %p passed to metacallht_s is not valid", handle);
		return NULL;
	}

	struct value_type *f_val = loader_handle_get(handle, name);
	struct function_type *f = NULL;

	if (value_type_id(f_val) == TYPE_FUNCTION)
	{
		f = value_to_function(f_val);
	}

	if (f != NULL)
	{
		struct value_type *args[METACALL_ARGS_SIZE];

		struct value_type *ret = NULL;

		struct signature_type *s = function_signature(f);

		size_t iterator;

		va_list va;

		va_start(va, size);

		for (iterator = 0; iterator < size; ++iterator)
		{
			struct type_type *t = signature_get_type(s, iterator);

			type_id id = type_index(t);

			if (t != NULL)
			{
				id = type_index(t);
			}
			else
			{
				id = ids[iterator];
			}

			if (id == TYPE_BOOL)
			{
				args[iterator] = value_create_bool((boolean)va_arg(va, unsigned int));
			}
			else if (id == TYPE_CHAR)
			{
				args[iterator] = value_create_char((char)va_arg(va, int));
			}
			else if (id == TYPE_SHORT)
			{
				args[iterator] = value_create_short((short)va_arg(va, int));
			}
			else if (id == TYPE_INT)
			{
				args[iterator] = value_create_int(va_arg(va, int));
			}
			else if (id == TYPE_LONG)
			{
				args[iterator] = value_create_long(va_arg(va, long));
			}
			else if (id == TYPE_FLOAT)
			{
				args[iterator] = value_create_float((float)va_arg(va, double));
			}
			else if (id == TYPE_DOUBLE)
			{
				args[iterator] = value_create_double(va_arg(va, double));
			}
			else if (id == TYPE_STRING)
			{
				const char *str = va_arg(va, const char *);

				args[iterator] = value_create_string(str, strlen(str));
			}
			else if (id == TYPE_PTR)
			{
				args[iterator] = value_create_ptr(va_arg(va, const void *));
			}
			else
			{
				log_write("metacall", LOG_LEVEL_ERROR, "Calling metacallht_s with unsupported type '%s', using null type instead", type_id_name(id));
				args[iterator] = metacall_value_create_null();
			}
		}

		va_end(va);

		ret = function_call(f, args, size);

		for (iterator = 0; iterator < size; ++iterator)
		{
			value_type_destroy(args[iterator]);
		}

		return ret;
	}

	return NULL;
}

metacall_function_t *metacall_function(const char *name)
{
	struct value_type *f_val = loader_get(name);
	struct function_type *f = NULL;

	if (value_type_id(f_val) == TYPE_FUNCTION)
	{
		f = value_to_function(f_val);
	}

	return f;
}

int metacall_handle_initialize(metacall_loader_t *loader, const char *name, metacall_handle_t **handle_ptr)
{
	if (loader == NULL)
	{
		return 1;
	}

	return loader_handle_initialize(loader, name, handle_ptr);
}

int metacall_handle_populate(metacall_handle_t *handle_dest, metacall_handle_t *handle_src)
{
	if (handle_dest == NULL || handle_src == NULL)
	{
		return 1;
	}

	return loader_handle_populate(handle_dest, handle_src);
}

metacall_function_t *metacall_handle_function(metacall_handle_t *handle, const char *name)
{
	if (loader_impl_handle_validate(handle) != 0)
	{
		// TODO: Implement type error return a value
		log_write("metacall", LOG_LEVEL_ERROR, "Handle %p passed to metacall_handle_function is not valid", handle);
		return NULL;
	}

	struct value_type *f_val = loader_handle_get(handle, name);
	struct function_type *f = NULL;

	if (value_type_id(f_val) == TYPE_FUNCTION)
	{
		f = value_to_function(f_val);
	}

	return f;
}

int metacall_function_parameter_type(metacall_function_t *func, size_t parameter, enum metacall_value_id *id)
{
	if (func != NULL)
	{
		struct function_type *f = (struct function_type *)func;
		struct signature_type *s = function_signature(f);

		if (parameter < signature_count(s))
		{
			*id = type_index(signature_get_type(s, parameter));

			return 0;
		}
	}

	*id = METACALL_INVALID;

	return 1;
}

int metacall_function_return_type(metacall_function_t *func, enum metacall_value_id *id)
{
	if (func != NULL)
	{
		struct function_type *f = (struct function_type *)func;
		struct signature_type *s = function_signature(f);

		*id = type_index(signature_get_return(s));

		return 0;
	}

	*id = METACALL_INVALID;

	return 1;
}

size_t metacall_function_size(metacall_function_t *func)
{
	struct function_type *f = (struct function_type *)func;

	if (f != NULL)
	{
		struct signature_type *s = function_signature(f);

		return signature_count(s);
	}

	return 0;
}

int metacall_function_async(metacall_function_t *func)
{
	struct function_type *f = (struct function_type *)func;

	if (f != NULL)
	{
		return function_async_id(f);
	}

	return -1;
}

metacall_template_t *metacall_template(const char *name)
{
	struct value_type *tpl_val = loader_get(name);
	struct template_type *tpl = NULL;

	if (value_type_id(tpl_val) == TYPE_TEMPLATE)
	{
		tpl = value_to_template(tpl_val);
	}

	return tpl;
}

metacall_template_t *metacall_handle_template(metacall_handle_t *handle, const char *name)
{
	struct value_type *tpl_val;
	struct template_type *tpl = NULL;

	if (loader_impl_handle_validate(handle) != 0)
	{
		log_write("metacall", LOG_LEVEL_ERROR, "Handle %p passed to metacall_handle_template is not valid", handle);
		return NULL;
	}

	tpl_val = loader_handle_get(handle, name);

	if (value_type_id(tpl_val) == TYPE_TEMPLATE)
	{
		tpl = value_to_template(tpl_val);
	}

	return tpl;
}

size_t metacall_template_size(metacall_template_t *tpl)
{
	return template_parameter_count((struct template_type *)tpl);
}

const char *metacall_template_parameter(metacall_template_t *tpl, size_t index)
{
	return template_parameter((struct template_type *)tpl, index);
}

static struct template_argument_type *metacall_template_arguments(struct template_type *tpl, struct metacall_template_argument args[], size_t size)
{
	struct template_argument_type *template_args;
	size_t iterator;

	if (tpl == NULL || args == NULL || size == 0)
	{
		log_write("metacall", LOG_LEVEL_ERROR, "Invalid template instantiation, the template and the arguments cannot be NULL");
		return NULL;
	}

	template_args = malloc(sizeof(struct template_argument_type) * size);

	if (template_args == NULL)
	{
		log_write("metacall", LOG_LEVEL_ERROR, "Invalid template (%s) arguments allocation", template_name(tpl));
		return NULL;
	}

	/* The arguments are positional, so the name is the parameter of the same position (NULL if out of range, then the validation fails) */
	for (iterator = 0; iterator < size; ++iterator)
	{
		template_args[iterator].name = template_parameter(tpl, iterator);
		template_args[iterator].kind = (enum template_argument_id)args[iterator].kind;

		switch (args[iterator].kind)
		{
			case METACALL_TEMPLATE_ARGUMENT_TYPE:
				template_args[iterator].data.t = (struct type_type *)args[iterator].data;
				break;

			case METACALL_TEMPLATE_ARGUMENT_CLASS:
				template_args[iterator].data.cls = (struct class_type *)args[iterator].data;
				break;

			case METACALL_TEMPLATE_ARGUMENT_TEMPLATE:
				template_args[iterator].data.tpl = (struct template_type *)args[iterator].data;
				break;

			default:
				/* The invalid kind is rejected by the validation */
				template_args[iterator].data.t = NULL;
				break;
		}
	}

	return template_args;
}

metacall_value_t *metacall_template_instantiate(metacall_template_t *tpl, struct metacall_template_argument args[], size_t size)
{
	struct template_argument_type *template_args = metacall_template_arguments((struct template_type *)tpl, args, size);
	struct value_type *v;

	if (template_args == NULL)
	{
		return NULL;
	}

	v = template_instantiate((struct template_type *)tpl, template_args, size);

	free(template_args);

	return v;
}

metacall_handle_t *metacall_handle(const char *tag, const char *name)
{
	return (void *)loader_get_handle(tag, name);
}

const char *metacall_handle_id(metacall_handle_t *handle)
{
	if (loader_impl_handle_validate(handle) != 0)
	{
		// TODO: Implement error handling
		log_write("metacall", LOG_LEVEL_ERROR, "Handle %p passed to metacall_handle_id is not valid", handle);
		return NULL;
	}

	return loader_handle_id(handle);
}

metacall_value_t *metacall_handle_export(metacall_handle_t *handle)
{
	if (loader_impl_handle_validate(handle) != 0)
	{
		// TODO: Implement type error return a value
		log_write("metacall", LOG_LEVEL_ERROR, "Handle %p passed to metacall_handle_export is not valid", handle);
		return NULL;
	}

	return loader_handle_export(handle);
}

metacall_value_t *metacallfv(metacall_function_t *func, metacall_value_t *args[])
{
	struct function_type *f = (struct function_type *)func;

	if (f != NULL)
	{
		struct signature_type *s = function_signature(f);

		return metacallfv_s(func, args, signature_count(s));
	}

	return NULL;
}

metacall_value_t *metacallfv_s(metacall_function_t *func, metacall_value_t *args[], size_t size)
{
	struct function_type *f = (struct function_type *)func;

	if (f != NULL)
	{
		struct signature_type *s = function_signature(f);

		size_t iterator;

		struct value_type *ret;

		for (iterator = 0; iterator < size; ++iterator)
		{
			if (value_validate(args[iterator]) != 0)
			{
				// TODO: Implement type error return a value
				log_write("metacall", LOG_LEVEL_ERROR, "Invalid argument at position %" PRIuS " when calling to metacallfv_s", iterator);
				return NULL;
			}

			struct type_type *t = signature_get_type(s, iterator);

			if (t != NULL)
			{
				type_id id = type_index(t);

				if (id != value_type_id((struct value_type *)args[iterator]))
				{
					struct value_type *cast_arg = value_type_cast((struct value_type *)args[iterator], id);

					if (cast_arg != NULL)
					{
						args[iterator] = cast_arg;
					}
				}
			}
		}

		ret = function_call(f, args, size);

		if (ret != NULL)
		{
			struct type_type *t = signature_get_return(s);

			if (t != NULL)
			{
				type_id id = type_index(t);

				if (id != value_type_id(ret))
				{
					struct value_type *cast_ret = value_type_cast(ret, id);

					return (cast_ret == NULL) ? ret : cast_ret;
				}
			}
		}

		return ret;
	}

	return NULL;
}

metacall_value_t *metacallf(metacall_function_t *func, ...)
{
	struct function_type *f = (struct function_type *)func;

	if (f != NULL)
	{
		struct value_type *args[METACALL_ARGS_SIZE];

		struct value_type *ret = NULL;

		struct signature_type *s = function_signature(f);

		size_t iterator, args_count = signature_count(s);

		va_list va;

		va_start(va, func);

		for (iterator = 0; iterator < args_count; ++iterator)
		{
			struct type_type *t = signature_get_type(s, iterator);

			type_id id = type_index(t);

			if (id == TYPE_BOOL)
			{
				args[iterator] = value_create_bool((boolean)va_arg(va, unsigned int));
			}
			else if (id == TYPE_CHAR)
			{
				args[iterator] = value_create_char((char)va_arg(va, int));
			}
			else if (id == TYPE_SHORT)
			{
				args[iterator] = value_create_short((short)va_arg(va, int));
			}
			else if (id == TYPE_INT)
			{
				args[iterator] = value_create_int(va_arg(va, int));
			}
			else if (id == TYPE_LONG)
			{
				args[iterator] = value_create_long(va_arg(va, long));
			}
			else if (id == TYPE_FLOAT)
			{
				args[iterator] = value_create_float((float)va_arg(va, double));
			}
			else if (id == TYPE_DOUBLE)
			{
				args[iterator] = value_create_double(va_arg(va, double));
			}
			else if (id == TYPE_STRING)
			{
				const char *str = va_arg(va, const char *);

				args[iterator] = value_create_string(str, strlen(str));
			}
			else if (id == TYPE_PTR)
			{
				args[iterator] = value_create_ptr(va_arg(va, const void *));
			}
			else
			{
				log_write("metacall", LOG_LEVEL_ERROR, "Calling metacallf with unsupported type '%s', using null type instead", type_id_name(id));
				args[iterator] = metacall_value_create_null();
			}
		}

		va_end(va);

		ret = function_call(f, args, args_count);

		for (iterator = 0; iterator < args_count; ++iterator)
		{
			value_type_destroy(args[iterator]);
		}

		return ret;
	}

	return NULL;
}

metacall_value_t *metacallfs(metacall_function_t *func, const char *buffer, size_t size, void *allocator)
{
	struct function_type *f = (struct function_type *)func;

	if (f != NULL)
	{
		struct signature_type *s = function_signature(f);

		if (buffer == NULL || size == 0)
		{
			if (signature_count(s) == 0)
			{
				struct value_type *ret = function_call(f, metacall_null_args, 0);

				if (ret != NULL)
				{
					struct type_type *t = signature_get_return(s);

					if (t != NULL)
					{
						type_id id = type_index(t);

						if (id != value_type_id(ret))
						{
							struct value_type *cast_ret = value_type_cast(ret, id);

							return (cast_ret == NULL) ? ret : cast_ret;
						}
					}
				}

				return ret;
			}

			return NULL;
		}
		else
		{
			struct value_type *args[METACALL_ARGS_SIZE];

			struct value_type **v_array, *ret, *v = (struct value_type *)metacall_deserialize(metacall_serial(), buffer, size, allocator);

			size_t iterator, args_count;

			if (v == NULL)
			{
				return NULL;
			}

			if (type_id_array(value_type_id(v)) != 0)
			{
				value_type_destroy(v);

				return NULL;
			}

			args_count = value_type_count(v);

			v_array = value_to_array(v);

			for (iterator = 0; iterator < args_count; ++iterator)
			{
				/* This step is necessary in order to handle type castings */
				args[iterator] = metacall_value_copy(v_array[iterator]);
			}

			ret = metacallfv_s(f, args, args_count);

			/* This step is necessary in order to handle type castings (otherwise it generates leaks) */
			for (iterator = 0; iterator < args_count; ++iterator)
			{
				value_type_destroy(args[iterator]);
			}

			value_type_destroy(v);

			if (ret != NULL)
			{
				struct type_type *t = signature_get_return(s);

				if (t != NULL)
				{
					type_id id = type_index(t);

					if (id != value_type_id(ret))
					{
						struct value_type *cast_ret = value_type_cast(ret, id);

						if (cast_ret != NULL)
						{
							ret = cast_ret;
						}
					}
				}
			}

			return ret;
		}
	}

	return NULL;
}

metacall_value_t *metacallfmv(metacall_function_t *func, metacall_value_t *keys[], metacall_value_t *values[])
{
	struct function_type *f = (struct function_type *)func;

	if (f != NULL)
	{
		struct value_type *args[METACALL_ARGS_SIZE];

		struct signature_type *s = function_signature(f);

		size_t iterator, args_count = signature_count(s);

		struct value_type *ret;

		for (iterator = 0; iterator < args_count; ++iterator)
		{
			if (value_validate(keys[iterator]) != 0)
			{
				// TODO: Implement type error return a value
				log_write("metacall", LOG_LEVEL_ERROR, "Invalid key at position %" PRIuS " when calling to metacallfmv", iterator);
				return NULL;
			}

			if (value_validate(values[iterator]) != 0)
			{
				// TODO: Implement type error return a value
				log_write("metacall", LOG_LEVEL_ERROR, "Invalid value at position %" PRIuS " when calling to metacallfmv", iterator);
				return NULL;
			}

			type_id key_id = value_type_id((struct value_type *)keys[iterator]);

			size_t index = METACALL_ARGS_SIZE;

			/* Obtain signature index */
			if (type_id_string(key_id) == 0)
			{
				const char *key = value_to_string(keys[iterator]);

				index = signature_get_index(s, key);
			}
			else if (type_id_integer(key_id) == 0)
			{
				struct value_type *cast_key = value_type_cast((struct value_type *)keys[iterator], TYPE_INT);

				int key_index;

				if (cast_key != NULL)
				{
					keys[iterator] = cast_key;
				}

				key_index = value_to_int((struct value_type *)keys[iterator]);

				if (key_index >= 0 && key_index < METACALL_ARGS_SIZE)
				{
					index = (size_t)key_index;
				}
			}

			/* If index is valid, cast values and build arguments */
			if (index < METACALL_ARGS_SIZE)
			{
				struct type_type *t = signature_get_type(s, iterator);

				if (t != NULL)
				{
					type_id id = type_index(t);

					if (id != value_type_id((struct value_type *)values[iterator]))
					{
						struct value_type *cast_arg = value_type_cast((struct value_type *)values[iterator], id);

						if (cast_arg != NULL)
						{
							values[iterator] = cast_arg;
						}
					}
				}

				args[index] = values[iterator];
			}
			else
			{
				/* TODO: Handle properly exceptions */
				return NULL;
			}
		}

		ret = function_call(f, args, args_count);

		if (ret != NULL)
		{
			struct type_type *t = signature_get_return(s);

			if (t != NULL)
			{
				type_id id = type_index(t);

				if (id != value_type_id(ret))
				{
					struct value_type *cast_ret = value_type_cast(ret, id);

					return (cast_ret == NULL) ? ret : cast_ret;
				}
			}
		}

		return ret;
	}

	return NULL;
}

metacall_value_t *metacallfms(metacall_function_t *func, const char *buffer, size_t size, void *allocator)
{
	struct function_type *f = (struct function_type *)func;

	if (f != NULL)
	{
		struct signature_type *s = function_signature(f);

		if (buffer == NULL || size == 0)
		{
			if (signature_count(s) == 0)
			{
				struct value_type *ret = function_call(f, metacall_null_args, 0);

				if (ret != NULL)
				{
					struct type_type *t = signature_get_return(s);

					if (t != NULL)
					{
						type_id id = type_index(t);

						if (id != value_type_id(ret))
						{
							struct value_type *cast_ret = value_type_cast(ret, id);

							return (cast_ret == NULL) ? ret : cast_ret;
						}
					}
				}

				return ret;
			}

			return NULL;
		}
		else
		{
			struct value_type *keys[METACALL_ARGS_SIZE];
			struct value_type *values[METACALL_ARGS_SIZE];

			struct value_type **v_map, *ret, *v = (struct value_type *)metacall_deserialize(metacall_serial(), buffer, size, allocator);

			size_t iterator, args_count;

			if (v == NULL)
			{
				return NULL;
			}

			if (type_id_map(value_type_id(v)) != 0)
			{
				value_type_destroy(v);
				return NULL;
			}

			args_count = signature_count(s);

			/* TODO: No optional arguments allowed, review in the future */
			if (args_count != value_type_count(v))
			{
				value_type_destroy(v);
				return NULL;
			}

			v_map = value_to_map(v);

			for (iterator = 0; iterator < args_count; ++iterator)
			{
				struct value_type *element = v_map[iterator];
				struct value_type **v_element = value_to_array(element);

				/* This step is necessary in order to handle type castings */
				keys[iterator] = value_type_copy(v_element[0]);
				values[iterator] = value_type_copy(v_element[1]);
			}

			ret = metacallfmv(f, keys, values);

			/* This step is necessary in order to handle type castings (otherwise it generates leaks) */
			for (iterator = 0; iterator < args_count; ++iterator)
			{
				value_type_destroy(keys[iterator]);
				value_type_destroy(values[iterator]);
			}

			value_type_destroy(v);

			if (ret != NULL)
			{
				struct type_type *t = signature_get_return(s);

				if (t != NULL)
				{
					type_id id = type_index(t);

					if (id != value_type_id(ret))
					{
						struct value_type *cast_ret = value_type_cast(ret, id);

						if (cast_ret != NULL)
						{
							ret = cast_ret;
						}
					}
				}
			}

			return ret;
		}
	}

	return NULL;
}

int metacall_register(const char *name, metacall_value_t *(*invoke)(size_t, metacall_value_t *[], void *), metacall_value_t **func, enum metacall_value_id return_type, size_t size, ...)
{
	type_id types[METACALL_ARGS_SIZE];

	va_list va;

	va_start(va, size);

	size_t iterator;

	for (iterator = 0; iterator < size; ++iterator)
	{
		types[iterator] = (type_id)va_arg(va, enum metacall_value_id);
	}

	va_end(va);

	return loader_register(name, invoke, func, (type_id)return_type, size, (type_id *)types, NULL);
}

int metacall_registerv(const char *name, metacall_value_t *(*invoke)(size_t, metacall_value_t *[], void *), metacall_value_t **func, enum metacall_value_id return_type, size_t size, enum metacall_value_id types[])
{
	return loader_register(name, invoke, func, (type_id)return_type, size, (type_id *)types, NULL);
}

int metacall_registerv_closure(const char *name, metacall_value_t *(*invoke)(size_t, metacall_value_t *[], void *), metacall_value_t **func, enum metacall_value_id return_type, size_t size, enum metacall_value_id types[], void *data)
{
	return loader_register(name, invoke, func, (type_id)return_type, size, (type_id *)types, data);
}

metacall_loader_t *metacall_loader(const char *tag)
{
	return loader_get_impl(tag);
}

int metacall_register_loaderv(metacall_loader_t *loader, metacall_handle_t *handle, const char *name, metacall_value_t *(*invoke)(size_t, metacall_value_t *[], void *), enum metacall_value_id return_type, size_t size, enum metacall_value_id types[], void *data)
{
	return loader_register_handle(loader, handle, name, invoke, (type_id)return_type, size, (type_id *)types, data);
}

metacall_value_t *metacall_await(const char *name, metacall_value_t *args[], metacall_value_t *(*resolve_callback)(metacall_value_t *, void *), metacall_value_t *(*reject_callback)(metacall_value_t *, void *), void *data)
{
	struct value_type *f_val = loader_get(name);
	struct function_type *f = NULL;

	if (value_type_id(f_val) == TYPE_FUNCTION)
	{
		f = value_to_function(f_val);
	}

	struct signature_type *s = function_signature(f);

	return function_await(f, args, signature_count(s), resolve_callback, reject_callback, data);
}

metacall_value_t *metacall_await_future(metacall_future_t *f, metacall_value_t *(*resolve_callback)(metacall_value_t *, void *), metacall_value_t *(*reject_callback)(metacall_value_t *, void *), void *data)
{
	if (f != NULL)
	{
		return future_await((struct future_type *)f, resolve_callback, reject_callback, data);
	}

	// TODO: Error handling
	return NULL;
}

metacall_value_t *metacall_await_s(const char *name, metacall_value_t *args[], size_t size, metacall_value_t *(*resolve_callback)(metacall_value_t *, void *), metacall_value_t *(*reject_callback)(metacall_value_t *, void *), void *data)
{
	struct value_type *f_val = loader_get(name);
	struct function_type *f = NULL;

	if (value_type_id(f_val) == TYPE_FUNCTION)
	{
		f = value_to_function(f_val);
	}

	return function_await(f, args, size, resolve_callback, reject_callback, data);
}

metacall_value_t *metacallfv_await(metacall_function_t *func, metacall_value_t *args[], metacall_value_t *(*resolve_callback)(metacall_value_t *, void *), metacall_value_t *(*reject_callback)(metacall_value_t *, void *), void *data)
{
	struct function_type *f = (struct function_type *)func;

	struct signature_type *s = function_signature(f);

	return function_await(func, args, signature_count(s), resolve_callback, reject_callback, data);
}

metacall_value_t *metacallfv_await_s(metacall_function_t *func, metacall_value_t *args[], size_t size, metacall_value_t *(*resolve_callback)(metacall_value_t *, void *), metacall_value_t *(*reject_callback)(metacall_value_t *, void *), void *data)
{
	return function_await(func, args, size, resolve_callback, reject_callback, data);
}

metacall_value_t *metacallfv_await_struct_s(metacall_function_t *func, metacall_value_t *args[], size_t size, metacall_await_callbacks_t cb, void *data)
{
	return function_await(func, args, size, cb.resolve, cb.reject, data);
}

metacall_value_t *metacallfmv_await(metacall_function_t *func, metacall_value_t *keys[], metacall_value_t *values[], metacall_value_t *(*resolve_callback)(metacall_value_t *, void *), metacall_value_t *(*reject_callback)(metacall_value_t *, void *), void *data)
{
	struct function_type *f = (struct function_type *)func;

	if (f != NULL)
	{
		struct signature_type *s = function_signature(f);

		return metacallfmv_await_s(func, keys, values, signature_count(s), resolve_callback, reject_callback, data);
	}

	// TODO: Error handling
	return NULL;
}

/* TODO: Unify code between metacallfmv and metacallfmv_await_s */
metacall_value_t *metacallfmv_await_s(metacall_function_t *func, metacall_value_t *keys[], metacall_value_t *values[], size_t size, metacall_value_t *(*resolve_callback)(metacall_value_t *, void *), metacall_value_t *(*reject_callback)(metacall_value_t *, void *), void *data)
{
	struct function_type *f = (struct function_type *)func;

	if (f != NULL)
	{
		struct value_type *args[METACALL_ARGS_SIZE];

		struct signature_type *s = function_signature(f);

		size_t iterator;

		struct value_type *ret;

		for (iterator = 0; iterator < size; ++iterator)
		{
			if (value_validate(keys[iterator]) != 0)
			{
				// TODO: Implement type error return a value
				log_write("metacall", LOG_LEVEL_ERROR, "Invalid key at position %" PRIuS " when calling to metacallfmv_await_s", iterator);
				return NULL;
			}

			if (value_validate(values[iterator]) != 0)
			{
				// TODO: Implement type error return a value
				log_write("metacall", LOG_LEVEL_ERROR, "Invalid value at position %" PRIuS " when calling to metacallfmv_await_s", iterator);
				return NULL;
			}

			type_id key_id = value_type_id((struct value_type *)keys[iterator]);

			size_t index = METACALL_ARGS_SIZE;

			/* Obtain signature index */
			if (type_id_string(key_id) == 0)
			{
				const char *key = value_to_string(keys[iterator]);

				index = signature_get_index(s, key);
			}
			else if (type_id_integer(key_id) == 0)
			{
				struct value_type *cast_key = value_type_cast((struct value_type *)keys[iterator], TYPE_INT);

				int key_index;

				if (cast_key != NULL)
				{
					keys[iterator] = cast_key;
				}

				key_index = value_to_int((struct value_type *)keys[iterator]);

				if (key_index >= 0 && key_index < METACALL_ARGS_SIZE)
				{
					index = (size_t)key_index;
				}
			}

			/* If index is valid, cast values and build arguments */
			if (index < METACALL_ARGS_SIZE)
			{
				struct type_type *t = signature_get_type(s, iterator);

				if (t != NULL)
				{
					type_id id = type_index(t);

					if (id != value_type_id((struct value_type *)values[iterator]))
					{
						struct value_type *cast_arg = value_type_cast((struct value_type *)values[iterator], id);

						if (cast_arg != NULL)
						{
							values[iterator] = cast_arg;
						}
					}
				}

				args[index] = values[iterator];
			}
			else
			{
				/* TODO: Handle properly exceptions */
				return NULL;
			}
		}

		ret = function_await(f, args, size, resolve_callback, reject_callback, data);

		if (ret != NULL)
		{
			struct type_type *t = signature_get_return(s);

			if (t != NULL)
			{
				type_id id = type_index(t);

				if (id != value_type_id(ret))
				{
					struct value_type *cast_ret = value_type_cast(ret, id);

					return (cast_ret == NULL) ? ret : cast_ret;
				}
			}
		}

		return ret;
	}

	return NULL;
}

metacall_value_t *metacallfs_await(metacall_function_t *func, const char *buffer, size_t size, void *allocator, metacall_value_t *(*resolve_callback)(metacall_value_t *, void *), metacall_value_t *(*reject_callback)(metacall_value_t *, void *), void *data)
{
	struct function_type *f = (struct function_type *)func;

	if (f != NULL)
	{
		struct signature_type *s = function_signature(f);

		if (buffer == NULL || size == 0)
		{
			if (signature_count(s) == 0)
			{
				struct value_type *ret = function_await(f, metacall_null_args, 0, resolve_callback, reject_callback, data);

				if (ret != NULL)
				{
					struct type_type *t = signature_get_return(s);

					if (t != NULL)
					{
						type_id id = type_index(t);

						if (id != value_type_id(ret))
						{
							struct value_type *cast_ret = value_type_cast(ret, id);

							return (cast_ret == NULL) ? ret : cast_ret;
						}
					}
				}

				return ret;
			}

			return NULL;
		}
		else
		{
			struct value_type *args[METACALL_ARGS_SIZE];

			struct value_type **v_array, *ret, *v = (struct value_type *)metacall_deserialize(metacall_serial(), buffer, size, allocator);

			size_t iterator, args_count;

			if (v == NULL)
			{
				return NULL;
			}

			if (type_id_array(value_type_id(v)) != 0)
			{
				value_type_destroy(v);

				return NULL;
			}

			args_count = value_type_count(v);

			v_array = value_to_array(v);

			for (iterator = 0; iterator < args_count; ++iterator)
			{
				/* This step is necessary in order to handle type castings */
				args[iterator] = value_type_copy(v_array[iterator]);
			}

			ret = metacallfv_await(f, args, resolve_callback, reject_callback, data);

			/* This step is necessary in order to handle type castings (otherwise it generates leaks) */
			for (iterator = 0; iterator < args_count; ++iterator)
			{
				value_type_destroy(args[iterator]);
			}

			value_type_destroy(v);

			if (ret != NULL)
			{
				struct type_type *t = signature_get_return(s);

				if (t != NULL)
				{
					type_id id = type_index(t);

					if (id != value_type_id(ret))
					{
						struct value_type *cast_ret = value_type_cast(ret, id);

						if (cast_ret != NULL)
						{
							ret = cast_ret;
						}
					}
				}
			}

			return ret;
		}
	}

	return NULL;
}

/* TODO: Unify code between metacallfms and metacallfms_await */
metacall_value_t *metacallfms_await(metacall_function_t *func, const char *buffer, size_t size, void *allocator, metacall_value_t *(*resolve_callback)(metacall_value_t *, void *), metacall_value_t *(*reject_callback)(metacall_value_t *, void *), void *data)
{
	struct function_type *f = (struct function_type *)func;

	if (f != NULL)
	{
		struct signature_type *s = function_signature(f);

		if (buffer == NULL || size == 0)
		{
			if (signature_count(s) == 0)
			{
				struct value_type *ret = function_await(f, metacall_null_args, 0, resolve_callback, reject_callback, data);

				if (ret != NULL)
				{
					struct type_type *t = signature_get_return(s);

					if (t != NULL)
					{
						type_id id = type_index(t);

						if (id != value_type_id(ret))
						{
							struct value_type *cast_ret = value_type_cast(ret, id);

							return (cast_ret == NULL) ? ret : cast_ret;
						}
					}
				}

				return ret;
			}

			return NULL;
		}
		else
		{
			struct value_type *keys[METACALL_ARGS_SIZE];
			struct value_type *values[METACALL_ARGS_SIZE];

			struct value_type **v_map, *ret, *v = (struct value_type *)metacall_deserialize(metacall_serial(), buffer, size, allocator);

			size_t iterator, args_count;

			if (v == NULL)
			{
				return NULL;
			}

			if (type_id_map(value_type_id(v)) != 0)
			{
				value_type_destroy(v);

				return NULL;
			}

			args_count = signature_count(s);

			/* TODO: No optional arguments allowed, review in the future */
			if (args_count != value_type_count(v))
			{
				value_type_destroy(v);

				return NULL;
			}

			v_map = value_to_map(v);

			for (iterator = 0; iterator < args_count; ++iterator)
			{
				struct value_type *element = v_map[iterator];
				struct value_type **v_element = value_to_array(element);

				/* This step is necessary in order to handle type castings */
				keys[iterator] = value_type_copy(v_element[0]);
				values[iterator] = value_type_copy(v_element[1]);
			}

			ret = metacallfmv_await(f, keys, values, resolve_callback, reject_callback, data);

			/* This step is necessary in order to handle type castings (otherwise it generates leaks) */
			for (iterator = 0; iterator < args_count; ++iterator)
			{
				value_type_destroy(keys[iterator]);
				value_type_destroy(values[iterator]);
			}

			value_type_destroy(v);

			if (ret != NULL)
			{
				struct type_type *t = signature_get_return(s);

				if (t != NULL)
				{
					type_id id = type_index(t);

					if (id != value_type_id(ret))
					{
						struct value_type *cast_ret = value_type_cast(ret, id);

						if (cast_ret != NULL)
						{
							ret = cast_ret;
						}
					}
				}
			}

			return ret;
		}
	}

	return NULL;
}

metacall_class_t *metacall_class(const char *name)
{
	struct value_type *c_val = loader_get(name);
	struct class_type *c = NULL;

	if (value_type_id(c_val) == TYPE_CLASS)
	{
		c = value_to_class(c_val);
	}

	return c;
}

metacall_class_t *metacall_handle_class(metacall_handle_t *handle, const char *name)
{
	struct value_type *c_val;
	struct class_type *c = NULL;

	if (loader_impl_handle_validate(handle) != 0)
	{
		log_write("metacall", LOG_LEVEL_ERROR, "Handle %p passed to metacall_handle_class is not valid", handle);
		return NULL;
	}

	c_val = loader_handle_get(handle, name);

	if (value_type_id(c_val) == TYPE_CLASS)
	{
		c = value_to_class(c_val);
	}

	return c;
}

metacall_value_t *metacall_class_new(metacall_class_t *cls, const char *name, metacall_value_t *args[], size_t size)
{
	type_id *ids = metacall_type_ids(args, size);

	struct constructor_type *ctor = class_constructor(cls, ids, size);

	struct object_type *o = class_new(cls, name, ctor, args, size);

	if (ids != NULL)
	{
		free(ids);
	}

	if (o == NULL)
	{
		return NULL;
	}

	struct value_type *v = value_create_object(o);

	if (v == NULL)
	{
		object_destroy(o);
	}

	return v;
}

metacall_value_t *metacall_class_static_get(metacall_class_t *cls, const char *key)
{
	return class_static_get(cls, key);
}

int metacall_class_static_set(metacall_class_t *cls, const char *key, metacall_value_t *v)
{
	return class_static_set(cls, key, v);
}

struct value_type *metacallv_method(void *target, const char *name, method_invoke_ptr call, struct vector_type *v, struct value_type *args[], size_t size)
{
	if (v == NULL)
	{
		// TODO: Implement type error return a value
		log_write("metacall", LOG_LEVEL_ERROR, "Method %s in %p is not implemented (bad allocation)", name, target);
		return NULL;
	}

	if (vector_size(v) == 0)
	{
		// TODO: Implement type error return a value
		log_write("metacall", LOG_LEVEL_ERROR, "Method %s in %p is not implemented", name, target);
		vector_destroy(v);
		return NULL;
	}

	if (vector_size(v) > 1)
	{
		// TODO: Implement type error return a value
		log_write("metacall", LOG_LEVEL_ERROR, "Method %s in %p is overloaded, you should use 'metacallt_class' instead for disambiguate the call", name, target);
		vector_destroy(v);
		return NULL;
	}

	struct method_type *m = vector_at_type(v, 0, struct method_type *);

	if (m == NULL)
	{
		// TODO: Implement type error return a value
		log_write("metacall", LOG_LEVEL_ERROR, "Method %s in %p is invalid (NULL)", name, target);
		vector_destroy(v);
		return NULL;
	}

	struct signature_type *s = method_signature(m);
	size_t iterator;

	for (iterator = 0; iterator < size; ++iterator)
	{
		if (value_validate(args[iterator]) != 0)
		{
			// TODO: Implement type error return a value
			log_write("metacall", LOG_LEVEL_ERROR, "Invalid argument at position %" PRIuS " when calling to metacallv_method", iterator);
			vector_destroy(v);
			return NULL;
		}

		struct type_type *t = signature_get_type(s, iterator);

		if (t != NULL)
		{
			type_id id = type_index(t);

			if (id != value_type_id((struct value_type *)args[iterator]))
			{
				struct value_type *cast_arg = value_type_cast((struct value_type *)args[iterator], id);

				if (cast_arg != NULL)
				{
					args[iterator] = cast_arg;
				}
			}
		}
	}

	struct value_type *ret = call(target, m, args, size);

	vector_destroy(v);

	if (ret != NULL)
	{
		struct type_type *t = signature_get_return(s);

		if (t != NULL)
		{
			type_id id = type_index(t);

			if (id != value_type_id(ret))
			{
				struct value_type *cast_ret = value_type_cast(ret, id);

				return (cast_ret == NULL) ? ret : cast_ret;
			}
		}
	}

	return ret;
}

metacall_value_t *metacallv_class(metacall_class_t *cls, const char *name, metacall_value_t *args[], size_t size)
{
	return metacallv_method(cls, name, (method_invoke_ptr)&class_static_call, class_static_methods(cls, name), args, size);
}

type_id *metacall_type_ids(struct value_type *args[], size_t size)
{
	type_id *ids = NULL;

	if (size > 0)
	{
		ids = (type_id *)malloc(sizeof(type_id) * size);

		if (ids != NULL)
		{
			for (size_t iterator = 0; iterator < size; ++iterator)
			{
				ids[iterator] = metacall_value_id(args[iterator]);
			}
		}
	}

	return ids;
}

metacall_value_t *metacallt_class(metacall_class_t *cls, const char *name, const enum metacall_value_id ret, metacall_value_t *args[], size_t size)
{
	type_id *ids = metacall_type_ids(args, size);

	struct method_type *m = class_static_method(cls, name, ret, ids, size);

	if (ids != NULL)
	{
		free(ids);
	}

	if (m == NULL)
	{
		log_write("metacall", LOG_LEVEL_ERROR, "Method %s in class <%p> is not implemented with the parameter types being received", name, cls);
		return NULL;
	}

	return class_static_call(cls, m, args, size);
}

metacall_value_t *metacallv_object(metacall_object_t *obj, const char *name, metacall_value_t *args[], size_t size)
{
	return metacallv_method(obj, name, (method_invoke_ptr)&object_call, object_methods(obj, name), args, size);
}

metacall_value_t *metacallt_object(metacall_object_t *obj, const char *name, const enum metacall_value_id ret, metacall_value_t *args[], size_t size)
{
	type_id *ids = NULL;

	if (size > 0)
	{
		ids = (type_id *)malloc(sizeof(type_id) * size);

		if (ids != NULL)
		{
			for (size_t iterator = 0; iterator < size; ++iterator)
			{
				ids[iterator] = metacall_value_id(args[iterator]);
			}
		}
	}

	struct method_type *m = object_method(obj, name, ret, ids, size);

	if (ids != NULL)
	{
		free(ids);
	}

	if (m == NULL)
	{
		log_write("metacall", LOG_LEVEL_ERROR, "Method %s in object <%p> is not implemented with the parameter types being received", name, obj);
		return NULL;
	}

	return object_call(obj, m, args, size);
}

metacall_value_t *metacall_object_get(metacall_object_t *obj, const char *key)
{
	return object_get(obj, key);
}

int metacall_object_set(metacall_object_t *obj, const char *key, metacall_value_t *v)
{
	return object_set(obj, key, v);
}

metacall_value_t *metacall_throwable_value(metacall_throwable_t *th)
{
	return throwable_value(th);
}

char *metacall_inspect(size_t *size, void *allocator)
{
	struct plugin_type *s;

	struct value_type *v = loader_metadata();

	char *str;

	if (v == NULL)
	{
		v = value_create_map(NULL, 0);

		if (v == NULL)
		{
			log_write("metacall", LOG_LEVEL_ERROR, "Invalid MetaCall inspect map creation");

			return NULL;
		}
	}

	s = serial_create(metacall_serial());

	str = serial_serialize(s, v, size, allocator);

	value_type_destroy(v);

	return str;
}

metacall_value_t *metacall_inspect_value(void)
{
	return loader_metadata();
}

char *metacall_serialize(const char *name, metacall_value_t *v, size_t *size, void *allocator)
{
	struct plugin_type *s = serial_create(name);

	return serial_serialize(s, (struct value_type *)v, size, (struct memory_allocator_type *)allocator);
}

metacall_value_t *metacall_deserialize(const char *name, const char *buffer, size_t size, void *allocator)
{
	struct plugin_type *s = serial_create(name);

	return (void *)serial_deserialize(s, buffer, size, (struct memory_allocator_type *)allocator);
}

int metacall_clear(metacall_handle_t *handle)
{
	if (loader_impl_handle_validate(handle) != 0)
	{
		/* TODO: Implement error handling */
		log_write("metacall", LOG_LEVEL_ERROR, "Handle %p passed to metacall_clear is not valid", handle);
		return 1;
	}

	return loader_clear(handle);
}

metacall_handle_t *metacall_plugin_extension(void)
{
	return plugin_extension_handle;
}

metacall_handle_t *metacall_plugin_core(void)
{
	return plugin_core_handle;
}

const char *metacall_plugin_path(void)
{
	if (plugin_extension_handle == NULL)
	{
		return NULL;
	}

	return plugin_path;
}

void metacall_destroy(void)
{
	if (metacall_initialize_flag == 0)
	{
		/* Destroy loaders */
		loader_destroy();

		/* Destroy configurations */
		configuration_destroy();

		/* Print stats from functions, classes, objects and exceptions */
		reflect_memory_tracker_debug();

		/* Set to null the plugin extension and core plugin handles */
		plugin_extension_handle = NULL;
		plugin_core_handle = NULL;

		/* Set initialization flag to destroyed */
		metacall_initialize_flag = 1;
	}
}

const struct metacall_version_type *metacall_version(void)
{
	static const struct metacall_version_type version = {
		METACALL_VERSION_MAJOR_ID,
		METACALL_VERSION_MINOR_ID,
		METACALL_VERSION_PATCH_ID,
		METACALL_VERSION_REVISION,
		METACALL_VERSION,
		METACALL_NAME_VERSION
	};

	return &version;
}

uint32_t metacall_version_hex_make(unsigned int major, unsigned int minor, unsigned int patch)
{
	const uint32_t version_hex = (major << 0x18) + (minor << 0x10) + patch;

	return version_hex;
}

uint32_t metacall_version_hex(void)
{
	static const uint32_t version_hex =
		(METACALL_VERSION_MAJOR_ID << 0x18) +
		(METACALL_VERSION_MINOR_ID << 0x10) +
		METACALL_VERSION_PATCH_ID;

	return version_hex;
}

const char *metacall_version_str(void)
{
	static const char version_string[] = METACALL_VERSION;

	return version_string;
}

const char *metacall_version_revision(void)
{
	static const char version_revision[] = METACALL_VERSION_REVISION;

	return version_revision;
}

const char *metacall_version_name(void)
{
	static const char version_name[] = METACALL_NAME_VERSION;

	return version_name;
}

const char *metacall_print_info(void)
{
	static const char metacall_info[] =
		"MetaCall Library " METACALL_VERSION "\n"
		"Copyright (C) 2016 - 2026 Vicente Eduardo Ferrer Garcia <vic798@gmail.com>\n"

#ifdef METACALL_STATIC_DEFINE
		"Compiled as static library type"
#else
		"Compiled as shared library type"
#endif

		"\n";

	return metacall_info;
}
