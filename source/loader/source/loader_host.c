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

#include <loader/loader_host.h>

#include <reflect/reflect_context.h>
#include <reflect/reflect_scope.h>

/* -- Definitions -- */

#define LOADER_HOST_NAME "__metacall_host__"

portability_static_assert((size_t)sizeof(LOADER_HOST_NAME) <= (size_t)LOADER_TAG_SIZE,
	"Loader host tag size exceeds the size limit of LOADER_TAG_SIZE");

/* -- Member Data -- */

union loader_host_invoke_cast
{
	function_impl ptr;
	loader_register_invoke fn;
};

/* -- Private Methods -- */

static struct value_type *function_host_interface_invoke(struct function_type *func, function_impl func_impl, struct value_type *args[], size_t size);

static struct value_type *function_host_interface_await(struct function_type *func, function_impl impl, struct value_type *args[], size_t size, function_resolve_callback resolve_callback, function_reject_callback reject_callback, void *ctx);

static struct function_interface_type *function_host_singleton(void);

static void loader_host_destroy_dtor(struct plugin_type *p);

static void loader_host_destroy(struct loader_impl_type *host);

/* -- Private Member Data -- */

static struct plugin_type *loader_host_plugin = NULL;

/* -- Methods -- */

struct value_type *function_host_interface_invoke(struct function_type *func, function_impl func_impl, struct value_type *args[], size_t size)
{
	union loader_host_invoke_cast invoke_cast;
	void *data = function_closure(func);

	invoke_cast.ptr = func_impl;

	return invoke_cast.fn(size, args, data);
}

struct value_type *function_host_interface_await(struct function_type *func, function_impl impl, struct value_type *args[], size_t size, function_resolve_callback resolve_callback, function_reject_callback reject_callback, void *ctx)
{
	/* TODO */

	(void)func;
	(void)impl;
	(void)args;
	(void)size;
	(void)resolve_callback;
	(void)reject_callback;
	(void)ctx;

	return NULL;
}

struct function_interface_type *function_host_singleton(void)
{
	static struct function_interface_type host_interface = {
		NULL,
		&function_host_interface_invoke,
		&function_host_interface_await,
		NULL
	};

	return &host_interface;
}

void loader_host_destroy_dtor(struct plugin_type *p)
{
	struct loader_impl_type *host = plugin_impl_type(p, struct loader_impl_type *);

	if (host != NULL)
	{
		loader_host_destroy(host);
	}
}

void loader_host_destroy(struct loader_impl_type *host)
{
	loader_impl_destroy_objects(host);
	loader_impl_destroy_deallocate(host);
}

struct plugin_type *loader_host_initialize(void)
{
	static const loader_tag tag = LOADER_HOST_NAME;
	struct loader_impl_type *host = loader_impl_create_host(tag);
	struct plugin_type *p;
	type_id id;

	if (host == NULL)
	{
		return NULL;
	}

	for (id = 0; id < TYPE_SIZE; ++id)
	{
		struct type_type *t = type_create(id, type_id_name(id), NULL, NULL);

		if (t != NULL)
		{
			if (loader_impl_type_define(host, type_name(t), t) != 0)
			{
				type_destroy(t);
				goto error;
			}
		}
	}

	p = plugin_create(LOADER_HOST_NAME, NULL, NULL, host, &loader_host_destroy_dtor);

	if (p == NULL)
	{
		goto error;
	}

	loader_host_plugin = p;

	return p;
error:
	loader_host_destroy(host);
	return NULL;
}

struct plugin_type *loader_host_get(void)
{
	return loader_host_plugin;
}

int loader_host_register(struct loader_impl_type *host, struct context_type *ctx, const char *name, loader_register_invoke invoke, struct value_type **func, type_id return_type, size_t arg_size, type_id args_type_id[], void *data)
{
	void **invoke_ptr;
	struct function_type *f;
	struct signature_type *s;
	struct type_type *t;
	struct value_type *v;
	size_t iterator;

	if (name == NULL && func == NULL)
	{
		/* It must have a function pointer to set if the name is null otherwise it creates memory leak */
		return 1;
	}

	invoke_ptr = (void *)&invoke;

	/* Create function */
	f = function_create(name, arg_size, *invoke_ptr, &function_host_singleton);

	if (f == NULL)
	{
		return 1;
	}

	/* Set signature */
	s = function_signature(f);

	for (iterator = 0; iterator < arg_size; ++iterator)
	{
		static const char empty_argument_name[] = "";

		t = loader_impl_type(host, type_id_name(args_type_id[iterator]));

		signature_set(s, iterator, empty_argument_name, t);
	}

	t = loader_impl_type(host, type_id_name(return_type));

	signature_set_return(s, t);

	/* Set closure */
	function_bind(f, data);

	/* Create the function value */
	v = value_create_function(f);

	if (v == NULL)
	{
		return 1;
	}

	/* Register into context by name */
	if (name != NULL)
	{
		struct scope_type *sp;

		if (ctx == NULL)
		{
			ctx = loader_impl_context(host);
		}

		sp = context_scope(ctx);

		if (scope_define(sp, name, v) != 0)
		{
			value_type_destroy(v);
			return 1;
		}
	}

	if (func != NULL)
	{
		*func = v;
	}

	return 0;
}
