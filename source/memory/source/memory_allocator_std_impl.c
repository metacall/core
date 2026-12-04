/*
 *	Memory Library by Parra Studios
 *	A generic cross-platform memory utility.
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

#include <memory/memory_allocator_std_impl.h>

#include <stdlib.h>

/* -- Forward Declarations -- */

struct memory_allocator_std_impl_type;

/* -- Member Data -- */

struct memory_allocator_std_impl_type
{
	memory_allocator_std_impl_malloc malloc;
	memory_allocator_std_impl_realloc realloc;
	memory_allocator_std_impl_free free;
};

/* -- Private Methods -- */

static memory_allocator_impl memory_allocator_std_create(void *ctx);

static void *memory_allocator_std_allocate(memory_allocator_impl impl, size_t size);

static void *memory_allocator_std_reallocate(memory_allocator_impl impl, void *data, size_t size, size_t new_size);

static void memory_allocator_std_deallocate(memory_allocator_impl impl, void *data);

static void memory_allocator_std_destroy(memory_allocator_impl impl);

/* -- Methods -- */

struct memory_allocator_iface_type *memory_allocator_std_iface(void)
{
	static struct memory_allocator_iface_type allocator_std_iface = {
		&memory_allocator_std_create,
		&memory_allocator_std_allocate,
		&memory_allocator_std_reallocate,
		&memory_allocator_std_deallocate,
		&memory_allocator_std_destroy
	};

	return &allocator_std_iface;
}

memory_allocator_impl memory_allocator_std_create(void *ctx)
{
	struct memory_allocator_std_ctx_type *std_ctx = (struct memory_allocator_std_ctx_type *)ctx;

	struct memory_allocator_std_impl_type *std_impl = std_ctx->malloc(sizeof(struct memory_allocator_std_impl_type));

	if (std_impl == NULL)
	{
		return NULL;
	}

	std_impl->malloc = std_ctx->malloc;
	std_impl->realloc = std_ctx->realloc;
	std_impl->free = std_ctx->free;

	return (memory_allocator_impl)std_impl;
}

void *memory_allocator_std_allocate(memory_allocator_impl impl, size_t size)
{
	struct memory_allocator_std_impl_type *std_impl = (struct memory_allocator_std_impl_type *)impl;

	return std_impl->malloc(size);
}

void *memory_allocator_std_reallocate(memory_allocator_impl impl, void *data, size_t size, size_t new_size)
{
	struct memory_allocator_std_impl_type *std_impl = (struct memory_allocator_std_impl_type *)impl;

	(void)size;

	return std_impl->realloc(data, new_size);
}

void memory_allocator_std_deallocate(memory_allocator_impl impl, void *data)
{
	struct memory_allocator_std_impl_type *std_impl = (struct memory_allocator_std_impl_type *)impl;

	std_impl->free(data);
}

void memory_allocator_std_destroy(memory_allocator_impl impl)
{
	struct memory_allocator_std_impl_type *std_impl = (struct memory_allocator_std_impl_type *)impl;

	memory_allocator_std_impl_free free = std_impl->free;

	free(std_impl);
}
