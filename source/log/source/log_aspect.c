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

#include <log/log_aspect.h>
#include <log/log_impl.h>
#include <log/log_policy.h>
#include <log/log_valid_size.h>

#include <string.h>

/* -- Definitions -- */

#define LOG_ASPECT_POLICIES_MIN_SIZE	 ((size_t)0x00000001)
#define LOG_ASPECT_POLICIES_DEFAULT_SIZE ((size_t)0x00000004)
#define LOG_ASPECT_POLICIES_MAX_SIZE	 ((size_t)0x00000100)

/* -- Member Data -- */

struct log_aspect_type
{
	struct log_impl_type *impl;
	log_aspect_restrict_cb restrict_cb;
	struct log_policy_type **policies;
	size_t count;
	size_t size;
	log_aspect_data data;
	struct log_aspect_interface_type *iface;
};

/* -- Methods -- */

struct log_aspect_type *log_aspect_create(struct log_impl_type *impl, struct log_aspect_interface_type *const iface, const log_aspect_ctor ctor)
{
	if (iface != NULL)
	{
		struct log_aspect_type *aspect = malloc(sizeof(struct log_aspect_type));

		if (aspect == NULL)
		{
			return NULL;
		}

		aspect->impl = impl;
		aspect->restrict_cb = NULL;
		aspect->policies = NULL;
		aspect->count = 0;
		aspect->size = 0;
		aspect->data = NULL;
		aspect->iface = iface;

		if (aspect->iface->create(aspect, ctor) != 0)
		{
			free(aspect);

			return NULL;
		}

		if (aspect->policies == NULL && aspect->size == 0)
		{
			if (log_aspect_reserve(aspect, LOG_ASPECT_POLICIES_DEFAULT_SIZE) != 0)
			{
				free(aspect);

				return NULL;
			}
		}

		return aspect;
	}

	return NULL;
}

int log_aspect_reserve(struct log_aspect_type *aspect, size_t size)
{
	size = log_valid_size(size);

	if (size < LOG_ASPECT_POLICIES_MIN_SIZE || size > LOG_ASPECT_POLICIES_MAX_SIZE)
	{
		return 1;
	}

	if (aspect->policies != NULL)
	{
		free(aspect->policies);
	}

	aspect->policies = malloc(sizeof(struct log_policy_type *) * size);

	if (aspect->policies == NULL)
	{
		return 1;
	}

	aspect->count = 0;
	aspect->size = size;

	return 0;
}

void log_aspect_restrict(struct log_aspect_type *aspect, log_aspect_restrict_cb restrict_cb)
{
	aspect->restrict_cb = restrict_cb;
}

log_aspect_data log_aspect_instance(struct log_aspect_type *aspect)
{
	return aspect->data;
}

struct log_aspect_interface_type *log_aspect_behavior(struct log_aspect_type *aspect)
{
	return aspect->iface;
}

struct log_impl_type *log_aspect_parent(struct log_aspect_type *aspect)
{
	return aspect->impl;
}

log_aspect_impl log_aspect_derived(struct log_aspect_type *aspect)
{
	return aspect->iface->impl;
}

int log_aspect_attach(struct log_aspect_type *aspect, struct log_policy_type *policy)
{
	if (aspect->restrict_cb != NULL && aspect->restrict_cb(aspect, policy) != 0)
	{
		return 1;
	}

	if ((aspect->count + 1) >= aspect->size)
	{
		register void *data;

		size_t size = 0;

		if (aspect->size >= LOG_ASPECT_POLICIES_MAX_SIZE)
		{
			return 1;
		}

		size = aspect->size << 0x01;

		if ((size - 1) >= LOG_ASPECT_POLICIES_MAX_SIZE)
		{
			size = LOG_ASPECT_POLICIES_MAX_SIZE;
		}

		data = realloc(aspect->policies, sizeof(struct log_policy_type *) * size);

		if (data == NULL)
		{
			return 1;
		}

		aspect->policies = data;

		aspect->size = size;
	}

	log_policy_classify(policy, aspect);

	aspect->policies[aspect->count] = policy;

	++aspect->count;

	return 0;
}

int log_aspect_notify_first(struct log_aspect_type *aspect, log_aspect_notify_cb notify_cb, log_aspect_notify_data notify_data)
{
	size_t iterator;

	for (iterator = 0; iterator < aspect->count; ++iterator)
	{
		if (aspect->policies[iterator] != NULL)
		{
			if (notify_cb(aspect, aspect->policies[iterator], notify_data) == 0)
			{
				return 0;
			}
		}
	}

	return 1;
}

int log_aspect_notify_all(struct log_aspect_type *aspect, log_aspect_notify_cb notify_cb, log_aspect_notify_data notify_data)
{
	int result = 0;

	size_t iterator;

	for (iterator = 0; iterator < aspect->count; ++iterator)
	{
		if (aspect->policies[iterator] != NULL)
		{
			result |= notify_cb(aspect, aspect->policies[iterator], notify_data);
		}
	}

	return result;
}

int log_aspect_detach(struct log_aspect_type *aspect, struct log_policy_type *policy)
{
	size_t iterator;

	for (iterator = 0; iterator < aspect->count; ++iterator)
	{
		if (policy == aspect->policies[iterator])
		{
			int result = log_policy_destroy(aspect->policies[iterator]);

			memmove(&aspect->policies[iterator], &aspect->policies[iterator + 1], aspect->count - iterator - 1);

			--aspect->count;

			return result;
		}
	}

	return 1;
}

int log_aspect_destroy(struct log_aspect_type *aspect)
{
	if (aspect != NULL)
	{
		int result = aspect->iface->destroy(aspect);

		if (aspect->policies)
		{
			size_t iterator;

			for (iterator = 0; iterator < aspect->count; ++iterator)
			{
				result |= log_policy_destroy(aspect->policies[iterator]);
			}

			free(aspect->policies);
		}

		free(aspect);

		return result;
	}

	return 0;
}
