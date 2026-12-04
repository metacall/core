/*
 *	Abstract Data Type Library by Parra Studios
 *	Copyright (C) 2016 - 2026 Vicente Eduardo Ferrer Garcia <vic798@gmail.com>
 *
 *	A abstract data type library providing generic containers.
 *
 */

#ifndef ADT_TRIE_H
#define ADT_TRIE_H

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

struct trie_type;

/* -- Type Definitions -- */

typedef hash trie_hash;

typedef comparable trie_key;

typedef void *trie_value;

typedef void *trie_cb_iterate_args;

typedef hash_callback trie_cb_hash;

typedef comparable_callback trie_cb_compare;

typedef int (*trie_cb_iterate)(struct trie_type *, trie_key, trie_value, trie_cb_iterate_args);

/* -- Methods -- */

ADT_API struct trie_type *trie_create(trie_cb_hash hash_cb, trie_cb_compare compare_cb);

ADT_API struct trie_type *trie_create_reserve(size_t capacity, size_t key_limit, size_t depth_limit, trie_cb_hash hash_cb, trie_cb_compare compare_cb);

ADT_API size_t trie_size(struct trie_type *t);

ADT_API size_t trie_capacity(struct trie_type *t);

ADT_API int trie_insert(struct trie_type *t, struct vector_type *keys, trie_value value);

ADT_API trie_value trie_get(struct trie_type *t, struct vector_type *keys);

ADT_API trie_value trie_remove(struct trie_type *t, struct vector_type *keys);

ADT_API void trie_iterate_recursive(struct trie_type *t, trie_cb_iterate iterate_cb, trie_cb_iterate_args args);

ADT_API void trie_iterate(struct trie_type *t, trie_cb_iterate iterate_cb, trie_cb_iterate_args args);

ADT_API int trie_append(struct trie_type *dest, struct trie_type *src);

ADT_API int trie_clear(struct trie_type *t);

ADT_API int trie_prefixes(struct trie_type *t, trie_key key, struct vector_type *prefixes);

ADT_API struct trie_type *trie_suffixes(struct trie_type *t, trie_key key);

ADT_API void trie_destroy(struct trie_type *t);

#ifdef __cplusplus
}
#endif

#endif /* ADT_TRIE_H */
