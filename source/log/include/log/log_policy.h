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

#ifndef LOG_POLICY_H
#define LOG_POLICY_H

/* -- Headers -- */

#include <log/log_api.h>

#include <log/log_aspect.h>

#ifdef __cplusplus
extern "C" {
#endif

/* -- Headers -- */

#include <stdlib.h>

/* -- Forward Declarations -- */

struct log_policy_ctor_type;

struct log_policy_interface_type;

/* -- Type Definitions -- */

typedef size_t log_policy_id;

typedef void *log_policy_impl;

typedef void *log_policy_data;

typedef void *log_policy_ctor;

typedef int (*log_policy_interface_create)(struct log_policy_type *, const log_policy_ctor);

typedef int (*log_policy_interface_destroy)(struct log_policy_type *);

typedef struct log_policy_interface_type *(*log_policy_singleton)(void);

/* -- Member Data -- */

struct log_policy_interface_type
{
	log_policy_interface_create create;
	log_policy_impl impl;
	log_policy_interface_destroy destroy;
};

/* -- Methods -- */

LOG_API struct log_policy_type *log_policy_create(enum log_aspect_id aspect_id, struct log_policy_interface_type *const iface, const log_policy_ctor ctor);

LOG_API void log_policy_instantiate(struct log_policy_type *policy, log_policy_data instance, const log_policy_id id);

LOG_API void log_policy_classify(struct log_policy_type *policy, struct log_aspect_type *aspect);

LOG_API struct log_aspect_type *log_policy_aspect(struct log_policy_type *policy);

LOG_API enum log_aspect_id log_policy_aspect_id(struct log_policy_type *policy);

LOG_API log_policy_data log_policy_instance(struct log_policy_type *policy);

LOG_API struct log_policy_interface_type *log_policy_behavior(struct log_policy_type *policy);

LOG_API log_policy_impl log_policy_derived(struct log_policy_type *policy);

LOG_API int log_policy_destroy(struct log_policy_type *policy);

#ifdef __cplusplus
}
#endif

#endif /* LOG_POLICY_H */
