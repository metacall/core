/*
 *	Logger Library by Parra Studios
 *	Copyright (C) 2016 - 2026 Vicente Eduardo Ferrer Garcia <vic798@gmail.com>
 *
 *	A generic logger library providing application execution reports.
 *
 */

#include <log/log_impl.h>
#include <log/log_map.h>
#include <log/log_valid_size.h>

#include <string.h>

/* -- Definitions -- */

#define LOG_MAP_BUCKET_SIZE ((size_t)0x00000100)

/* -- Forward Declarations -- */

struct log_map_bucket_type;

/* -- Member Data -- */

struct log_map_bucket_type
{
	const char *key;
	const void *value;
	struct log_map_bucket_type *next;
};

struct log_map_type
{
	struct log_map_table_type
	{
		struct log_map_bucket_type *data; /**< Hash table pointer */
		size_t count;					  /**< Number of unique key-value pairs introduced */
		size_t size;					  /**< Fixed capacity of the hash table */
	} table;

	struct log_map_block_type
	{
		struct log_map_bucket_type **data; /**< Block storage holding arrays of buckets */
		size_t count;					   /**< Number of blocks used in the storage */
		size_t size;					   /**< Fixed capacity of the storage */
		size_t position;				   /**< Current block bucket iterator */
	} block;
};

struct log_map_iterator_type
{
	struct log_map_type *map;
	struct log_map_bucket_type *bucket;
	struct log_map_bucket_type *next;
	size_t position;
};

/* -- Private Methods -- */

static size_t log_map_hash_fnv1(const char *key)
{
	size_t hash = ((size_t)0x811C9DC5);

	const char *iterator = key;

	while (*iterator != '\0')
	{
		hash = (((size_t)0x01000193) * hash) ^ (*iterator);

		++iterator;
	}

	return hash;
}

/* -- Methods -- */

struct log_map_type *log_map_create(size_t size)
{
	size_t iterator;

	struct log_map_type *map = NULL;

	size = log_valid_size(size);

	if (size < LOG_MAP_MIN_SIZE)
	{
		size = LOG_MAP_MIN_SIZE;
	}
	else if (size > LOG_MAP_MAX_SIZE)
	{
		size = LOG_MAP_MAX_SIZE;
	}

	map = malloc(sizeof(struct log_map_type));

	if (map == NULL)
	{
		return NULL;
	}

	map->table.data = malloc(sizeof(struct log_map_bucket_type) * size);

	if (map->table.data == NULL)
	{
		free(map);

		return NULL;
	}

	map->table.count = 0;
	map->table.size = size;

	for (iterator = 0; iterator < map->table.size; ++iterator)
	{
		struct log_map_bucket_type *bucket = &map->table.data[iterator];

		bucket->key = NULL;
		bucket->value = NULL;
		bucket->next = NULL;
	}

	map->block.data = malloc(sizeof(struct log_map_bucket_type *) * size);

	if (map->block.data == NULL)
	{
		free(map->table.data);

		free(map);

		return NULL;
	}

	map->block.count = 0;
	map->block.size = size;
	map->block.position = LOG_MAP_BUCKET_SIZE;

	for (iterator = 0; iterator < map->block.size; ++iterator)
	{
		map->block.data[iterator] = NULL;
	}

	return map;
}

size_t log_map_size(struct log_map_type *map)
{
	return map->table.count;
}

size_t log_map_collisions(struct log_map_type *map)
{
	return map->block.count;
}

int log_map_insert(struct log_map_type *map, const char *key, const void *value)
{
	size_t hash = log_map_hash_fnv1(key) & (map->table.size - 1);

	struct log_map_bucket_type *head = &map->table.data[hash];

	struct log_map_bucket_type *bucket = head;

	if (head->key != NULL)
	{
		do
		{
			if (strcmp(bucket->key, key) == 0)
			{
				bucket->value = value;

				return 0;
			}

			bucket = bucket->next;

		} while (bucket != NULL);
	}

	++map->table.count;

	if (head->key == NULL)
	{
		head->key = key;
		head->value = value;
		head->next = NULL;

		return 0;
	}

	if (map->block.position >= LOG_MAP_BUCKET_SIZE)
	{
		struct log_map_bucket_type *buckets = NULL;

		if (map->block.count >= map->block.size)
		{
			return 1;
		}

		buckets = malloc(sizeof(struct log_map_bucket_type) * LOG_MAP_BUCKET_SIZE);

		if (buckets == NULL)
		{
			return 1;
		}

		map->block.data[map->block.count] = buckets;

		map->block.position = 0;

		++map->block.count;
	}

	bucket = map->block.data[map->block.count - 1] + map->block.position;

	bucket->key = key;
	bucket->value = value;
	bucket->next = head->next;
	head->next = bucket;

	++map->block.position;

	return 0;
}

const void *log_map_get(struct log_map_type *map, const char *key)
{
	size_t hash = log_map_hash_fnv1(key) & (map->table.size - 1);

	struct log_map_bucket_type *bucket = &map->table.data[hash];

	if (bucket->key != NULL)
	{
		do
		{
			if (strcmp(bucket->key, key) == 0)
			{
				return bucket->value;
			}

			bucket = bucket->next;

		} while (bucket != NULL);
	}

	return NULL;
}

const void *log_map_remove(struct log_map_type *map, const char *key)
{
	/* TODO: remove log impl from map and clear bucket */
	(void)map;
	(void)key;

	return NULL;
}

int log_map_clear(struct log_map_type *map)
{
	struct log_map_iterator_type *map_iterator;

	size_t block_iterator;

	int result = 0;

	if (!(map != NULL && log_map_size(map) > 0))
	{
		return 0;
	}

	map_iterator = log_map_iterator_begin(map);

	do
	{
		struct log_impl_type *impl = (struct log_impl_type *)log_map_iterator_value(map_iterator);

		if (!(log_impl_clear(impl) == 0 && log_impl_destroy(impl) == 0))
		{
			result = 1;
		}

		if (log_map_iterator_next(map_iterator) != 0)
		{
			result = 1;
		}

	} while (log_map_iterator_end(map_iterator) != 0);

	map->table.count = 0;

	for (block_iterator = 0; block_iterator < map->block.count; ++block_iterator)
	{
		if (map->block.data[block_iterator] != NULL)
		{
			free(map->block.data[block_iterator]);

			map->block.data[block_iterator] = NULL;
		}
	}

	map->block.count = 0;
	map->block.position = LOG_MAP_BUCKET_SIZE;

	return result;
}

int log_map_destroy(struct log_map_type *map)
{
	if (map == NULL)
	{
		return 1;
	}

	if (map->table.data != NULL)
	{
		free(map->table.data);
	}

	if (map->block.data != NULL)
	{
		size_t iterator;

		for (iterator = 0; iterator < map->block.count; ++iterator)
		{
			if (map->block.data[iterator] != NULL)
			{
				free(map->block.data[iterator]);
			}
		}

		free(map->block.data);
	}

	free(map);

	return 0;
}

struct log_map_iterator_type *log_map_iterator_begin(struct log_map_type *map)
{
	struct log_map_iterator_type *iterator = NULL;

	if (map == NULL)
	{
		return NULL;
	}

	iterator = malloc(sizeof(struct log_map_iterator_type));

	if (iterator == NULL)
	{
		return NULL;
	}

	iterator->map = map;
	iterator->position = 0;
	iterator->bucket = NULL;
	iterator->next = &iterator->map->table.data[iterator->position];

	if (log_map_iterator_next(iterator) != 0)
	{
		free(iterator);

		return NULL;
	}

	return iterator;
}

const char *log_map_iterator_key(struct log_map_iterator_type *iterator)
{
	if (iterator == NULL)
	{
		return NULL;
	}

	return iterator->bucket->key;
}

const void *log_map_iterator_value(struct log_map_iterator_type *iterator)
{
	if (iterator == NULL)
	{
		return NULL;
	}

	return iterator->bucket->value;
}

int log_map_iterator_next(struct log_map_iterator_type *iterator)
{
	if (iterator == NULL)
	{
		return 1;
	}

	iterator->bucket = iterator->next;

	while (iterator->position < iterator->map->table.size)
	{
		while (iterator->bucket != NULL)
		{
			if (iterator->bucket->key != NULL && iterator->bucket->value != NULL)
			{
				iterator->next = iterator->bucket->next;

				return 0;
			}

			iterator->bucket = iterator->bucket->next;
		}

		++iterator->position;

		iterator->bucket = &iterator->map->table.data[iterator->position];
	}

	return 1;
}

int log_map_iterator_end(struct log_map_iterator_type *iterator)
{
	if (iterator == NULL)
	{
		return 1;
	}

	if (iterator->position < iterator->map->table.size && iterator->bucket != NULL)
	{
		return 1;
	}

	free(iterator);

	return 0;
}
