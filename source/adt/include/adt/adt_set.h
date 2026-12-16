/*
 *	Abstract Data Type Library by Parra Studios
 *	Copyright (C) 2016 - 2026 Vicente Eduardo Ferrer Garcia <vic798@gmail.com>
 *
 *	A abstract data type library providing generic containers.
 *
 */

#ifndef ADT_SET_H
#define ADT_SET_H

/* -- Headers -- */

#include <adt/adt_api.h>

#include <adt/adt_comparable.h>
#include <adt/adt_hash.h>

#ifdef __cplusplus
extern "C" {
#endif

/* -- Headers -- */

#include <stdlib.h>

/* -- Forward Declarations -- */

struct set_type;

struct set_iterator_type;

/* -- Type Definitions -- */

typedef hash set_hash;

typedef comparable set_key;

typedef void *set_value;

typedef void *set_cb_iterate_args;

typedef hash_callback set_cb_hash;

typedef comparable_callback set_cb_compare;

typedef int (*set_cb_iterate)(struct set_type *, set_key, set_value, set_cb_iterate_args);

/* -- Member Data -- */

struct set_iterator_type
{
	struct set_type *s;
	size_t current_bucket;
	size_t current_pair;
};

/* -- Methods -- */

ADT_API struct set_type *set_create(set_cb_hash hash_cb, set_cb_compare compare_cb);

ADT_API size_t set_size(struct set_type *s);

ADT_API int set_insert(struct set_type *s, set_key key, set_value value);

ADT_API int set_insert_array(struct set_type *s, set_key keys[], set_value values[], size_t size);

ADT_API set_value set_get(struct set_type *s, set_key key);

ADT_API int set_contains(struct set_type *s, set_key key);

ADT_API int set_contains_any(struct set_type *dest, struct set_type *src);

ADT_API int set_contains_which(struct set_type *dest, struct set_type *src, set_key *key);

ADT_API set_value set_remove(struct set_type *s, set_key key);

ADT_API void set_iterate(struct set_type *s, set_cb_iterate iterate_cb, set_cb_iterate_args args);

ADT_API int set_append(struct set_type *dest, struct set_type *src);

ADT_API int set_disjoint(struct set_type *dest, struct set_type *src);

ADT_API int set_clear(struct set_type *s);

ADT_API void set_destroy(struct set_type *s);

ADT_API void set_iterator_begin(struct set_iterator_type *it, struct set_type *s);

ADT_API set_key set_iterator_key(struct set_iterator_type *it);

ADT_API set_value set_iterator_value(struct set_iterator_type *it);

ADT_API void set_iterator_next(struct set_iterator_type *it);

ADT_API int set_iterator_end(struct set_iterator_type *it);

#ifdef __cplusplus
}
#endif

#endif /* ADT_SET_H */
