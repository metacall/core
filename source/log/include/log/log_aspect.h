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

#ifndef LOG_ASPECT_H
#define LOG_ASPECT_H

/* -- Headers -- */

#include <log/log_api.h>

#ifdef __cplusplus
extern "C" {
#endif

/* -- Headers -- */

#include <stdlib.h>

/* -- Definitions -- */

enum log_aspect_id
{
	LOG_ASPECT_FORMAT = 0x00,
	LOG_ASPECT_SCHEDULE = 0x01,
	LOG_ASPECT_STORAGE = 0x02,
	LOG_ASPECT_STREAM = 0x03,

	LOG_ASPECT_SIZE
};

/* -- Forward Declarations -- */

struct log_policy_type;

struct log_aspect_type;

struct log_aspect_impl_type;

struct log_impl_type;

/* -- Type Definitions -- */

typedef void *log_aspect_impl;

typedef void *log_aspect_data;

typedef void *log_aspect_ctor;

typedef void *log_aspect_notify_data;

struct log_aspect_interface_type;

typedef int (*log_aspect_restrict_cb)(struct log_aspect_type *, struct log_policy_type *);

typedef int (*log_aspect_notify_cb)(struct log_aspect_type *, struct log_policy_type *, log_aspect_notify_data);

typedef log_aspect_data (*log_aspect_impl_create)(struct log_aspect_type *, const log_aspect_ctor);

typedef int (*log_aspect_impl_destroy)(struct log_aspect_type *);

typedef struct log_aspect_interface_type *(*log_aspect_singleton)(void);

/* -- Member Data -- */

struct log_aspect_interface_type
{
	log_aspect_impl_create create;
	log_aspect_impl impl;
	log_aspect_impl_destroy destroy;
};

/* -- Methods -- */

LOG_API struct log_aspect_type *log_aspect_create(struct log_impl_type *impl, struct log_aspect_interface_type *const iface, const log_aspect_ctor ctor);

LOG_API int log_aspect_reserve(struct log_aspect_type *aspect, size_t size);

LOG_API void log_aspect_restrict(struct log_aspect_type *aspect, log_aspect_restrict_cb restrict_cb);

LOG_API log_aspect_data log_aspect_instance(struct log_aspect_type *aspect);

LOG_API struct log_aspect_interface_type *log_aspect_behavior(struct log_aspect_type *aspect);

LOG_API struct log_impl_type *log_aspect_parent(struct log_aspect_type *aspect);

LOG_API log_aspect_impl log_aspect_derived(struct log_aspect_type *aspect);

LOG_API int log_aspect_attach(struct log_aspect_type *aspect, struct log_policy_type *policy);

LOG_API int log_aspect_notify_first(struct log_aspect_type *aspect, log_aspect_notify_cb notify_cb, log_aspect_notify_data notify_data);

LOG_API int log_aspect_notify_all(struct log_aspect_type *aspect, log_aspect_notify_cb notify_cb, log_aspect_notify_data notify_data);

LOG_API int log_aspect_detach(struct log_aspect_type *aspect, struct log_policy_type *policy);

LOG_API int log_aspect_destroy(struct log_aspect_type *aspect);

#ifdef __cplusplus
}
#endif

#endif /* LOG_ASPECT_H */
