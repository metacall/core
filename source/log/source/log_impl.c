/*
 *	Logger Library by Parra Studios
 *	A generic logger library providing application execution reports.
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

#include <log/log_impl.h>

#include <log/log_aspect_format.h>
#include <log/log_aspect_schedule.h>
#include <log/log_aspect_storage.h>
#include <log/log_aspect_stream.h>

#include <stdlib.h>

#if (defined(__ADDRESS_SANITIZER__) || defined(__THREAD_SANITIZER__) || defined(__MEMORY_SANITIZER__)) && !(defined(_WIN32) && defined(_MSC_VER) && (_MSC_VER < 1932))
	#include <sanitizer/common_interface_defs.h>
#endif

/* -- Member Data -- */

struct log_impl_type
{
	const char *name;
	struct log_handle_type *handle;
	struct log_aspect_type *aspects[LOG_ASPECT_SIZE];
	enum log_level_id level;
};

/* -- Methods -- */

struct log_aspect_interface_type *log_impl_aspect_interface(enum log_aspect_id aspect_id)
{
	static log_aspect_singleton aspect_impl[LOG_ASPECT_SIZE] = {
		&log_aspect_format_interface,
		&log_aspect_schedule_interface,
		&log_aspect_storage_interface,
		&log_aspect_stream_interface
	};

	return aspect_impl[aspect_id]();
}

struct log_impl_type *log_impl_create(const char *name)
{
	struct log_impl_type *impl = malloc(sizeof(struct log_impl_type));

	if (impl != NULL)
	{
		size_t iterator;

		impl->name = name;
		impl->handle = log_handle_create();

#if !defined(NDEBUG) || defined(DEBUG) || defined(_DEBUG) || defined(__DEBUG) || defined(__DEBUG__)
		impl->level = LOG_LEVEL_DEBUG;
#else
		impl->level = LOG_LEVEL_INFO;
#endif

		for (iterator = 0; iterator < LOG_ASPECT_SIZE; ++iterator)
		{
			impl->aspects[iterator] = NULL;
		}
	}

	return impl;
}

void log_impl_define(struct log_impl_type *impl, struct log_aspect_type *aspect, enum log_aspect_id aspect_id)
{
	impl->aspects[aspect_id] = aspect;
}

const char *log_impl_name(struct log_impl_type *impl)
{
	return impl->name;
}

struct log_handle_type *log_impl_handle(struct log_impl_type *impl)
{
	return impl->handle;
}

struct log_aspect_type *log_impl_aspect(struct log_impl_type *impl, enum log_aspect_id aspect_id)
{
	if (aspect_id == LOG_ASPECT_SIZE)
	{
		return NULL;
	}

	return impl->aspects[aspect_id];
}

enum log_level_id log_impl_level(struct log_impl_type *impl)
{
	return impl->level;
}

void log_impl_verbosity(struct log_impl_type *impl, enum log_level_id level)
{
	impl->level = level;
}

int log_impl_write(struct log_impl_type *impl, struct log_record_ctor_type *const record_ctor)
{
	struct log_aspect_type *stream = log_impl_aspect(impl, LOG_ASPECT_STREAM);

	struct log_aspect_stream_impl_type *stream_impl = log_aspect_derived(stream);

	int result = stream_impl->write(stream, record_ctor);

#if defined(__ADDRESS_SANITIZER__) || defined(__THREAD_SANITIZER__) || defined(__MEMORY_SANITIZER__)
	if (record_ctor->level >= LOG_LEVEL_WARNING /* TODO: Also check if stream is stdout */)
	{
		__sanitizer_print_stack_trace();
	}
#endif

	if (result != 0)
	{
		return 1;
	}

	return 0;
}

int log_impl_clear(struct log_impl_type *impl)
{
	/* TODO: remove all tags associated to records */

	return log_handle_clear(impl->handle);
}

int log_impl_destroy(struct log_impl_type *impl)
{
	if (impl != NULL)
	{
		int result;

		size_t iterator;

		for (iterator = 0; iterator < LOG_ASPECT_SIZE; ++iterator)
		{
			if (impl->aspects[iterator] != NULL)
			{
				log_aspect_destroy(impl->aspects[iterator]);
			}
		}

		result = log_handle_destroy(impl->handle);

		free(impl);

		return result;
	}

	return 0;
}
