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

#ifndef REFLECT_VALUE_H
#define REFLECT_VALUE_H

/* -- Headers -- */

#include <reflect/reflect_api.h>

#ifdef __cplusplus
extern "C" {
#endif

/* -- Headers -- */

#include <stdlib.h>

/* -- Definitions -- */

#if !defined(boolean)
	#define boolean unsigned char
#endif

/* -- Type Definitions -- */

/* A value points to its payload, the header of the value is placed before it (see
reflect_value.c), so the struct is never defined, it is only an opaque type */
struct value_type;

typedef void (*value_finalizer_cb)(struct value_type *, void *);

/* -- Methods -- */

/**
*  @brief
*    Reserve memory for a value with size @bytes
*
*  @param[in] bytes
*    Size in bytes to be allocated
*
*  @return
*    Pointer to uninitialized value if success, null otherwise
*/
REFLECT_API struct value_type *value_alloc(size_t bytes);

/**
*  @brief
*    Create a value from @data with size @bytes
*
*  @param[in] data
*    Pointer to memory block
*
*  @param[in] bytes
*    Size in bytes of the memory block @data
*
*  @return
*    Pointer to value if success, null otherwhise
*/
REFLECT_API struct value_type *value_create(const void *data, size_t bytes);

/**
*  @brief
*    Check if the value @v is valid or the memory is corrupted
*
*  @param[in] v
*    Reference of value to be checked
*
*  @return
*    Zero if the value is valid, null otherwise
*/
REFLECT_API int value_validate(struct value_type *v);

/**
*  @brief
*    Copy a value from @v
*
*  @param[in] v
*    Reference of value to be copied
*
*  @return
*    Reference to new value copied from @v
*/
REFLECT_API struct value_type *value_copy(struct value_type *v);

/**
*  @brief
*    Copies the ownership from @src to @dst, including the finalizer,
*    and resets the owner and finalizer of @src
*
*  @param[in] src
*    Source value which will lose the ownership
*
*  @param[in] dst
*    Destination value which will recieve the ownership
*/
REFLECT_API void value_move(struct value_type *src, struct value_type *dst);

/**
*  @brief
*    Returns the size of the value
*
*  @param[in] v
*    Reference to the value
*
*  @return
*    Size in bytes of the value
*/
REFLECT_API size_t value_size(struct value_type *v);

/**
*  @brief
*    Increment reference count of a value
*
*  @param[in] v
*    Reference to the value
*/
REFLECT_API void value_ref_inc(struct value_type *v);

/**
*  @brief
*    Decrement reference count of a value
*
*  @param[in] v
*    Reference to the value
*/
REFLECT_API void value_ref_dec(struct value_type *v);

/**
*  @brief
*    Set up the value finalizer, a callback that
*    will be executed when the value life ends
*
*  @param[in] v
*    Reference to the value
*
*  @param[in] finalizer
*    Reference to the callback
*
*  @param[in] finalizer_data
*    Reference to additional data to be passed when the finalizer is called
*/
REFLECT_API void value_finalizer(struct value_type *v, value_finalizer_cb finalizer, void *finalizer_data);

/**
*  @brief
*    Get pointer reference to value data
*
*  @param[in] v
*    Reference to the value
*
*  @return
*    Pointer to writeable memory block of value @v
*/
REFLECT_API void *value_data(struct value_type *v);

/**
*  @brief
*    From the data get the value pointer (inverse of value_data function)
*
*  @param[in] data
*    Reference to the data of a value
*
*  @return
*    Pointer to the container of the data @data
*/
REFLECT_API struct value_type *value_container(void *data);

/**
*  @brief
*    Convert value @v to memory block @data
*
*  @param[in] v
*    Reference to the value
*
*  @param[in] data
*    Pointer to memory block where value will be stored
*
*  @param[in] bytes
*    Size in bytes of the memory block @data
*/
REFLECT_API void value_to(struct value_type *v, void *data, size_t bytes);

/**
*  @brief
*    Assing memory block @data to value @v
*
*  @param[in] v
*    Reference to the value
*
*  @param[in] data
*    Pointer to memory block to be copied into @v
*
*  @param[in] bytes
*    Size in bytes of the memory block @data
*
*  @return
*    Value with @data of size @bytes assigned to it
*/
REFLECT_API struct value_type *value_from(struct value_type *v, const void *data, size_t bytes);

/**
*  @brief
*    Destroy a value from scope stack
*
*  @param[in] v
*    Reference to the value
*/
REFLECT_API void value_destroy(struct value_type *v);

#ifdef __cplusplus
}
#endif

#endif /* REFLECT_VALUE_H */
