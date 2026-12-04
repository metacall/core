/*
 *	Logger Library by Parra Studios
 *	Copyright (C) 2016 - 2026 Vicente Eduardo Ferrer Garcia <vic798@gmail.com>
 *
 *	A generic logger library providing application execution reports.
 *
 */

#ifndef LOG_POLICY_SCHEDULE_H
#define LOG_POLICY_SCHEDULE_H

/* -- Headers -- */

#include <log/log_api.h>

#include <log/log_policy.h>

#ifdef __cplusplus
extern "C" {
#endif

/* -- Definitions -- */

enum log_policy_schedule_id
{
	LOG_POLICY_SCHEDULE_ASYNC = 0x00,
	LOG_POLICY_SCHEDULE_SYNC = 0x01,

	LOG_POLICY_SCHEDULE_SIZE
};

/* -- Forward Declarations -- */

struct log_policy_schedule_impl_type;

/* -- Type Definitions -- */

typedef void *log_policy_schedule_data;

typedef int (*log_policy_schedule_execute_cb)(struct log_policy_type *, log_policy_schedule_data);

typedef int (*log_policy_schedule_lock)(struct log_policy_type *);
typedef int (*log_policy_schedule_execute)(struct log_policy_type *, log_policy_schedule_execute_cb, log_policy_schedule_data);
typedef int (*log_policy_schedule_unlock)(struct log_policy_type *);

/* -- Member Data -- */

struct log_policy_schedule_impl_type
{
	log_policy_schedule_lock lock;
	log_policy_schedule_execute execute;
	log_policy_schedule_unlock unlock;
};

/* -- Methods -- */

LOG_API struct log_policy_interface_type *log_policy_schedule(const log_policy_id policy_schedule_id);

LOG_API struct log_policy_type *log_policy_schedule_async(void);

LOG_API struct log_policy_type *log_policy_schedule_sync(void);

#ifdef __cplusplus
}
#endif

#endif /* LOG_POLICY_SCHEDULE_H */
