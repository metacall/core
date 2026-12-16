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

#include <memory/memory.h>

/* -- Member Data -- */

struct memory_allocator_type
{
	struct memory_allocator_iface_type *iface;
	memory_allocator_impl impl;

#ifdef TODO_MAKE_THIS_ATOMIC
	struct
	{
		size_t alloc;
		size_t bad_alloc;
		size_t realloc;
		size_t bad_realloc;
		size_t dealloc;
	} size;
#endif
};

/* -- Methods -- */

struct memory_allocator_type *memory_allocator_create(struct memory_allocator_iface_type *iface, void *ctx)
{
	struct memory_allocator_type *allocator;

	memory_allocator_impl impl = iface->create(ctx);

	if (impl == NULL)
	{
		return NULL;
	}

	allocator = iface->allocate(impl, sizeof(struct memory_allocator_type));

	if (allocator == NULL)
	{
		iface->destroy(impl);

		return NULL;
	}

	allocator->iface = iface;
	allocator->impl = impl;

#ifdef TODO_MAKE_THIS_ATOMIC
	allocator->size.alloc = 0;
	allocator->size.bad_alloc = 0;
	allocator->size.realloc = 0;
	allocator->size.bad_realloc = 0;
	allocator->size.dealloc = 0;
#endif

	return allocator;
}

void *memory_allocator_allocate(struct memory_allocator_type *allocator, size_t size)
{
	void *data = allocator->iface->allocate(allocator->impl, size);

#ifdef TODO_MAKE_THIS_ATOMIC
	if (data == NULL)
	{
		++allocator->size.bad_alloc;
	}
	else
	{
		++allocator->size.alloc;
	}
#endif

	return data;
}

void *memory_allocator_reallocate(struct memory_allocator_type *allocator, void *data, size_t size, size_t new_size)
{
	void *new_data = allocator->iface->reallocate(allocator->impl, data, size, new_size);

#ifdef TODO_MAKE_THIS_ATOMIC
	if (new_data == NULL)
	{
		++allocator->size.bad_realloc;
	}
	else
	{
		++allocator->size.realloc;
	}
#endif

	return new_data;
}

void memory_allocator_deallocate(struct memory_allocator_type *allocator, void *data)
{
	allocator->iface->deallocate(allocator->impl, data);

#ifdef TODO_MAKE_THIS_ATOMIC
	++allocator->size.dealloc;
#endif
}

size_t memory_allocator_used(struct memory_allocator_type *allocator)
{
	/* TODO: Implement implicit set to hold pointer to size mapping and global byte count*/
	(void)allocator;

	return 0;
}

void memory_allocator_destroy(struct memory_allocator_type *allocator)
{
	memory_allocator_impl impl = allocator->impl;

	memory_allocator_destroy_ptr destroy = allocator->iface->destroy;

	allocator->iface->deallocate(impl, allocator);

	destroy(impl);
}
