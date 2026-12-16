/*
 *	Reflect Library by Parra Studios
 *	A library for provide reflection and metadata representation.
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

#include <reflect/reflect_value.h>

#include <stdint.h>
#include <string.h>

/* -- Forward Declarations -- */

struct value_impl_type;

/* -- Member Data -- */

struct value_impl_type
{
	uintptr_t magic;
	size_t bytes;
	size_t ref_count;
	value_finalizer_cb finalizer;
	void *finalizer_data;
};

/* -- Private Member Data -- */

static const char value_impl_magic_alloc[] = "value_impl_magic_alloc";
static const char value_impl_magic_free[] = "value_impl_magic_free";

/* -- Private Methods -- */

/**
*  @brief
*    Access to the descriptor of a value
*
*  @param[in] v
*    Reference to the value
*
*  @return
*    Pointer to the header of a value
*/
struct value_impl_type *value_descriptor(struct value_type *v);

/* -- Methods -- */

struct value_impl_type *value_descriptor(struct value_type *v)
{
	if (v == NULL)
	{
		return NULL;
	}

	return (struct value_impl_type *)(((uintptr_t)v) - sizeof(struct value_impl_type));
}

struct value_type *value_alloc(size_t bytes)
{
	struct value_impl_type *impl = malloc(sizeof(struct value_impl_type) + bytes);

	if (impl == NULL)
	{
		return NULL;
	}

	impl->magic = (uintptr_t)value_impl_magic_alloc;
	impl->bytes = bytes;
	impl->ref_count = 1;
	impl->finalizer = NULL;
	impl->finalizer_data = NULL;

	return (struct value_type *)(((uintptr_t)impl) + sizeof(struct value_impl_type));
}

struct value_type *value_create(const void *data, size_t bytes)
{
	struct value_type *v = value_alloc(bytes);

	if (v == NULL)
	{
		return NULL;
	}

	memcpy(v, data, bytes);

	return v;
}

int value_validate(struct value_type *v)
{
	struct value_impl_type *impl = value_descriptor(v);

	return !(impl != NULL && impl->magic == (uintptr_t)value_impl_magic_alloc);
}

struct value_type *value_copy(struct value_type *v)
{
	size_t size = value_size(v);

	struct value_type *copy = value_alloc(size);

	if (copy == NULL)
	{
		return NULL;
	}

	memcpy(copy, value_data(v), size);

	return copy;
}

void value_move(struct value_type *src, struct value_type *dst)
{
	if (src != NULL && dst != NULL)
	{
		struct value_impl_type *impl_src = value_descriptor(src);
		struct value_impl_type *impl_dst = value_descriptor(dst);

		impl_dst->finalizer = impl_src->finalizer;
		impl_dst->finalizer_data = impl_src->finalizer_data;

		impl_src->finalizer = NULL;
		impl_src->finalizer_data = NULL;
	}
}

size_t value_size(struct value_type *v)
{
	struct value_impl_type *impl = value_descriptor(v);

	if (impl == NULL)
	{
		return 0;
	}

	return impl->bytes;
}

void value_ref_inc(struct value_type *v)
{
	struct value_impl_type *impl = value_descriptor(v);

	if (impl != NULL)
	{
		++impl->ref_count;
	}
}

void value_ref_dec(struct value_type *v)
{
	struct value_impl_type *impl = value_descriptor(v);

	if (impl != NULL)
	{
		--impl->ref_count;

		if (impl->ref_count == 0)
		{
			value_destroy(v);
		}
	}
}

void value_finalizer(struct value_type *v, value_finalizer_cb finalizer, void *finalizer_data)
{
	struct value_impl_type *impl = value_descriptor(v);

	if (impl != NULL)
	{
		impl->finalizer = finalizer;
		impl->finalizer_data = finalizer_data;
	}
}

void *value_data(struct value_type *v)
{
	if (v == NULL)
	{
		return NULL;
	}

	/* Right now the memory layout is designed in a way that
	* the first byte of the value is the data itself, so returning
	* the value as (void *) has the same effect as accessing the data
	*/
	return v;
}

struct value_type *value_container(void *data)
{
	if (data == NULL)
	{
		return NULL;
	}

	/* Right now the memory layout is designed in a way that
	* the first byte of the value is the data itself, so returning
	* the data as (value) has the same effect as container_of(data, struct value, data)
	*/
	return (struct value_type *)data;
}

void value_to(struct value_type *v, void *data, size_t bytes)
{
	void *src = value_data(v);

	if (src != NULL && data != NULL && bytes > 0)
	{
		memcpy(data, src, bytes);
	}
}

struct value_type *value_from(struct value_type *v, const void *data, size_t bytes)
{
	void *dest = value_data(v);

	if (dest != NULL && bytes > 0)
	{
		if (data != NULL)
		{
			memcpy(dest, data, bytes);
		}
		else
		{
			memset(dest, 0, bytes);
		}
	}

	return v;
}

void value_destroy(struct value_type *v)
{
	struct value_impl_type *impl = value_descriptor(v);

	if (impl != NULL && impl->ref_count <= 1)
	{
		if (impl->finalizer != NULL)
		{
			impl->finalizer(v, impl->finalizer_data);
		}

		impl->magic = (uintptr_t)value_impl_magic_free;

		free(impl);
	}
}
