/*
 *	Logger Library by Parra Studios
 *	Copyright (C) 2016 - 2026 Vicente Eduardo Ferrer Garcia <vic798@gmail.com>
 *
 *	A generic logger library providing application execution reports.
 *
 */

#include <log/log_map.h>
#include <log/log_singleton.h>

#include <portability/portability_atexit.h>

#include <stdlib.h>

/* -- Definitions -- */

#define LOG_SINGLETON_MAP_SIZE ((size_t)0x0200)

/* -- Member Data -- */

struct log_singleton_type
{
	struct log_map_type *map;
};

/* -- Private Methods -- */

static struct log_singleton_type *log_singleton_create(void);

static int log_singleton_destroy(void);

static struct log_singleton_type *log_singleton_instance_impl(void);

/* -- Methods -- */

static void log_atexit_callback(void)
{
	int result = log_singleton_destroy();

	(void)result;
}

struct log_singleton_type *log_singleton_create(void)
{
	struct log_singleton_type *s = malloc(sizeof(struct log_singleton_type));

	if (s == NULL)
	{
		return NULL;
	}

	s->map = log_map_create(LOG_SINGLETON_MAP_SIZE);

	if (s->map == NULL)
	{
		free(s);

		return NULL;
	}

	return s;
}

int log_singleton_destroy(void)
{
	struct log_singleton_type **s = log_singleton_instance();

	if (*s == NULL)
	{
		abort();
	}

	log_singleton_clear();

	if (log_map_destroy((*s)->map) != 0)
	{
		return 1;
	}

	(*s)->map = NULL;

	free(*s);

	*s = NULL;

	return 0;
}

struct log_singleton_type *log_singleton_instance_impl(void)
{
	struct log_singleton_type **singleton_ptr = log_singleton_instance();

	if (*singleton_ptr == NULL)
	{
		*singleton_ptr = log_singleton_create();

		if (*singleton_ptr == NULL)
		{
			abort();
		}

		/* Initialize at exit handlers */
		portability_atexit_initialize();

		if (portability_atexit_register(&log_atexit_callback) != 0)
		{
			if (log_singleton_destroy() != 0)
			{
				/* ... */
			}

			abort();
		}
	}

	return *singleton_ptr;
}

struct log_singleton_type **log_singleton_instance(void)
{
	static struct log_singleton_type *s = NULL;

	return &s;
}

void log_singleton_initialize(struct log_singleton_type *singleton)
{
	struct log_singleton_type **s = log_singleton_instance();

	if (*s == NULL)
	{
		*s = singleton;
	}
}

size_t log_singleton_size(void)
{
	struct log_singleton_type *s = log_singleton_instance_impl();

	return log_map_size(s->map);
}

int log_singleton_insert(const char *name, struct log_impl_type *impl)
{
	struct log_singleton_type *s = log_singleton_instance_impl();

	return log_map_insert(s->map, name, impl);
}

struct log_impl_type *log_singleton_get(const char *name)
{
	struct log_singleton_type *s = log_singleton_instance_impl();

	return (struct log_impl_type *)log_map_get(s->map, name);
}

struct log_impl_type *log_singleton_remove(const char *name)
{
	struct log_singleton_type *s = log_singleton_instance_impl();

	return (struct log_impl_type *)log_map_remove(s->map, name);
}

void log_singleton_clear(void)
{
	struct log_singleton_type *s = log_singleton_instance_impl();

	if (log_map_clear(s->map) != 0)
	{
		/* ... */
	}
}
