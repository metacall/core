/*
 *	Abstract Data Type Library by Parra Studios
 *	Copyright (C) 2016 - 2026 Vicente Eduardo Ferrer Garcia <vic798@gmail.com>
 *
 *	A abstract data type library providing generic containers.
 *
 */

#ifndef ADT_MAP_H
#define ADT_MAP_H

/* -- Headers -- */

#include <adt/adt_api.h>

#include <adt/adt_comparable.h>
#include <adt/adt_hash.h>
#include <adt/adt_vector.h>

#ifdef __cplusplus
extern "C" {
#endif

/* -- Headers -- */

#include <stdlib.h>

/* -- Forward Declarations -- */

struct map_type;

struct map_iterator_type;

/* -- Type Definitions -- */

typedef hash map_hash;

typedef comparable map_key;

typedef void *map_value;

typedef void *map_cb_iterate_args;

typedef hash_callback map_cb_hash;

typedef comparable_callback map_cb_compare;

typedef int (*map_cb_iterate)(struct map_type *, map_key, map_value, map_cb_iterate_args);

/* -- Member Data -- */

struct map_iterator_type
{
	struct map_type *m;
	size_t current_bucket;
	size_t current_pair;
};

/* -- Methods -- */

ADT_API struct map_type *map_create(map_cb_hash hash_cb, map_cb_compare compare_cb);

ADT_API size_t map_size(struct map_type *m);

ADT_API int map_insert(struct map_type *m, map_key key, map_value value);

ADT_API int map_insert_array(struct map_type *m, map_key keys[], map_value values[], size_t size);

ADT_API struct vector_type *map_get(struct map_type *m, map_key key);

ADT_API int map_contains(struct map_type *m, map_key key);

ADT_API int map_contains_any(struct map_type *dest, struct map_type *src);

ADT_API map_value map_remove(struct map_type *m, map_key key);

ADT_API struct vector_type *map_remove_all(struct map_type *m, map_key key);

ADT_API void map_iterate(struct map_type *m, map_cb_iterate iterate_cb, map_cb_iterate_args args);

ADT_API int map_append(struct map_type *dest, struct map_type *src);

ADT_API int map_clear(struct map_type *m);

ADT_API void map_destroy(struct map_type *m);

ADT_API void map_iterator_begin(struct map_iterator_type *it, struct map_type *m);

ADT_API map_key map_iterator_key(struct map_iterator_type *it);

ADT_API map_value map_iterator_value(struct map_iterator_type *it);

ADT_API void map_iterator_next(struct map_iterator_type *it);

ADT_API int map_iterator_end(struct map_iterator_type *it);

#ifdef __cplusplus
}
#endif

#endif /* ADT_MAP_H */
