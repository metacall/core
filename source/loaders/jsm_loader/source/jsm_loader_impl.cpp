/*
 *	Loader Library by Parra Studios
 *	A plugin for loading javascript code at run-time into a process.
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

#include <jsm_loader/jsm_loader_impl.h>

#include <loader/loader.h>
#include <loader/loader_impl.h>

#include <reflect/reflect_context.h>
#include <reflect/reflect_function.h>
#include <reflect/reflect_scope.h>
#include <reflect/reflect_type.h>

#include <stdlib.h>

#include <js/Initialization.h>
#include <js/RootingAPI.h>

/* Assume we can't use more than 5e5 bytes of C stack by default */
#if (defined(DEBUG) && defined(__SUNPRO_CC)) || defined(JS_CPU_SPARC)
/*
	 * Sun compiler uses a larger stack space for js::Interpret() with
	 * debug (use a bigger gMaxStackSize to make "make check" happy)
	*/
	#define JSM_STACK_MAX_SIZE size_t(5000000)
#else
	#define JSM_STACK_MAX_SIZE size_t(500000)
#endif

/*using namespace JS;*/

struct loader_impl_jsm_type
{
	JSRuntime *runtime;
	JSContext *cx;
};

struct loader_impl_jsm_handle_type
{
	void *todo;
};

int function_jsm_interface_create(struct function_type *func, function_impl impl)
{
	(void)func;
	(void)impl;

	return 0;
}

struct value_type *function_jsm_interface_invoke(struct function_type *func, function_impl impl, struct value_type *args[], size_t size)
{
	/* TODO */

	(void)func;
	(void)impl;
	(void)args;
	(void)size;

	return NULL;
}

struct value_type *function_jsm_interface_await(struct function_type *func, function_impl impl, struct value_type *args[], size_t size, function_resolve_callback resolve_callback, function_reject_callback reject_callback, void *context)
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

void function_jsm_interface_destroy(struct function_type *func, function_impl impl)
{
	(void)func;
	(void)impl;
}

struct function_interface_type *function_jsm_singleton()
{
	static struct function_interface_type jsm_interface = {
		&function_jsm_interface_create,
		&function_jsm_interface_invoke,
		&function_jsm_interface_await,
		&function_jsm_interface_destroy
	};

	return &jsm_interface;
}

const JSClass *jsm_global_class(void)
{
	static const JSClass global_class = {
		"global", JSCLASS_GLOBAL_FLAGS,
		NULL, NULL, NULL, NULL,
		NULL, NULL, NULL, NULL,
		NULL, NULL, NULL,
		JS_GlobalObjectTraceHook
	};

	return &global_class;
}

void jsm_report_error(JSContext *cx, const char *msg, JSErrorReport *report)
{
	const char *file_name = (report->filename != NULL) ? report->filename : "[no filename]";

	(void)cx;

	log_write("metacall", LOG_LEVEL_ERROR, "%s:%u:\n%s", file_name, (unsigned int)report->lineno, msg);
}

loader_impl_data jsm_loader_impl_initialize(struct loader_impl_type *impl, struct configuration_type *config)
{
	(void)impl;
	(void)config;

	if (JS_Init() == true)
	{
		struct loader_impl_jsm_type *jsm_impl = static_cast<struct loader_impl_jsm_type *>(malloc(sizeof(struct loader_impl_jsm_type)));

		if (jsm_impl != NULL)
		{
			jsm_impl->runtime = JS_NewRuntime(size_t(8 * 1024 * 1024));

			if (jsm_impl->runtime != NULL)
			{
				const size_t stack_max_size = JSM_STACK_MAX_SIZE;

				JS_SetErrorReporter(jsm_impl->runtime, &jsm_report_error);

				JS_SetNativeStackQuota(jsm_impl->runtime, stack_max_size);

				jsm_impl->cx = JS_NewContext(jsm_impl->runtime, 8192);

				if (jsm_impl->cx != NULL)
				{
					/* Register initialization */
					loader_initialization_register(impl);

					return (loader_impl_data)jsm_impl;
				}

				JS_DestroyRuntime(jsm_impl->runtime);
			}

			free(jsm_impl);
		}

		JS_ShutDown();
	}

	return NULL;
}

int jsm_loader_impl_execution_path(struct loader_impl_type *impl, const loader_path path)
{
	(void)impl;
	(void)path;

	return 0;
}

loader_handle jsm_loader_impl_load(struct loader_impl_type *impl, const loader_path path, loader_name name)
{
	struct loader_impl_jsm_handle_type *jsm_handle = static_cast<struct loader_impl_jsm_handle_type *>(malloc(sizeof(struct loader_impl_jsm_handle_type)));

	(void)impl;
	(void)path;
	(void)name;

	if (jsm_handle != NULL)
	{
		return (loader_handle)jsm_handle;
	}

	return NULL;
}

int jsm_loader_impl_clear(struct loader_impl_type *impl, loader_handle handle)
{
	struct loader_impl_jsm_handle_type *jsm_handle = (struct loader_impl_jsm_handle_type *)handle;

	(void)impl;

	if (jsm_handle != NULL)
	{
		free(jsm_handle);

		return 0;
	}

	return 1;
}

int jsm_loader_impl_discover(struct loader_impl_type *impl, loader_handle handle, struct context_type *ctx)
{
	/* struct loader_impl_jsm_handle_type *jsm_handle = (struct loader_impl_jsm_handle_type *)handle; */

	(void)impl;
	(void)handle;
	(void)ctx;

	return 0;
}

int jsm_loader_impl_destroy(struct loader_impl_type *impl)
{
	struct loader_impl_jsm_type *jsm_impl = (struct loader_impl_jsm_type *)loader_impl_get(impl);

	if (jsm_impl != NULL)
	{
		/* Destroy children loaders */
		loader_unload_children(impl);

		/* Destroy Spider Monkey */
		if (jsm_impl->cx != NULL)
		{
			JS_DestroyContext(jsm_impl->cx);

			jsm_impl->cx = NULL;
		}

		if (jsm_impl->runtime != NULL)
		{
			JS_DestroyRuntime(jsm_impl->runtime);

			jsm_impl->runtime = NULL;
		}

		free(jsm_impl);

		JS_ShutDown();

		return 0;
	}

	return 1;
}
