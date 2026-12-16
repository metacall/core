/*
 *	Logger Library by Parra Studios
 *	Copyright (C) 2016 - 2026 Vicente Eduardo Ferrer Garcia <vic798@gmail.com>
 *
 *	A generic logger library providing application execution reports.
 *
 */

#ifndef LOG_MAP_H
#define LOG_MAP_H

/* -- Headers -- */

#include <log/log_api.h>

#ifdef __cplusplus
extern "C" {
#endif

/* -- Headers -- */

#include <stdlib.h>

/* -- Definitions -- */

#define LOG_MAP_MIN_SIZE ((size_t)0x00000100)
#define LOG_MAP_MAX_SIZE ((size_t)0x00010000)

/* -- Forward Declarations -- */

struct log_map_type;

struct log_map_iterator_type;

/* -- Methods -- */

LOG_API struct log_map_type *log_map_create(size_t size);

LOG_API size_t log_map_size(struct log_map_type *map);

LOG_API size_t log_map_collisions(struct log_map_type *map);

LOG_API int log_map_insert(struct log_map_type *map, const char *key, const void *value);

LOG_API const void *log_map_get(struct log_map_type *map, const char *key);

LOG_API const void *log_map_remove(struct log_map_type *map, const char *key);

LOG_API int log_map_clear(struct log_map_type *map);

LOG_API int log_map_destroy(struct log_map_type *map);

LOG_API struct log_map_iterator_type *log_map_iterator_begin(struct log_map_type *map);

LOG_API const char *log_map_iterator_key(struct log_map_iterator_type *iterator);

LOG_API const void *log_map_iterator_value(struct log_map_iterator_type *iterator);

LOG_API int log_map_iterator_next(struct log_map_iterator_type *iterator);

LOG_API int log_map_iterator_end(struct log_map_iterator_type *iterator);

#ifdef __cplusplus
}
#endif

#endif /* LOG_MAP_H */
