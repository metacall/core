/*
 *	Abstract Data Type Library by Parra Studios
 *	Copyright (C) 2016 - 2026 Vicente Eduardo Ferrer Garcia <vic798@gmail.com>
 *
 *	A abstract data type library providing generic containers.
 *
 */

#ifndef ADT_BUCKET_H
#define ADT_BUCKET_H

/* -- Headers -- */

#include <adt/adt_api.h>

#include <adt/adt_comparable.h>
#include <adt/adt_vector.h>

#ifdef __cplusplus
extern "C" {
#endif

/* -- Headers -- */

#include <stdlib.h>

/* -- Forward Declarations -- */

struct pair_type;
struct bucket_type;

/* -- Member Data -- */

struct pair_type
{
	void *key;
	void *value;
};

struct bucket_type
{
	size_t count;
	size_t capacity;
	struct pair_type *pairs;
};

/* -- Methods -- */

ADT_API size_t bucket_capacity(size_t prime);

ADT_API struct bucket_type *bucket_create(size_t size);

ADT_API int bucket_alloc_pairs(struct bucket_type *b, size_t capacity);

ADT_API int bucket_realloc_pairs(struct bucket_type *b, size_t new_capacity);

ADT_API struct pair_type *bucket_get_pair(struct bucket_type *b, comparable_callback compare_cb, void *key);

ADT_API struct vector_type *bucket_get_pairs_value(struct bucket_type *b, comparable_callback compare_cb, void *key);

ADT_API int bucket_insert(struct bucket_type *b, void *key, void *value);

ADT_API int bucket_remove(struct bucket_type *b, comparable_callback compare_cb, void *key, void **value);

#ifdef __cplusplus
}
#endif

#endif /* ADT_BUCKET_H */
