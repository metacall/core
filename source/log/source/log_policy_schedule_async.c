/*
*	Logger Library by Parra Studios
*	Copyright (C) 2016 - 2026 Vicente Eduardo Ferrer Garcia <vic798@gmail.com>
*
*	A generic logger library providing application execution reports.
*
*/

/* -- Headers -- */

#include <log/log_policy_schedule.h>
#include <log/log_policy_schedule_async.h>

/* -- Forward Declarations -- */

struct log_policy_schedule_async_data_type;

/* -- Member Data -- */

struct log_policy_schedule_async_data_type
{
	/* TODO: this must be implemented with free-lock */
	void *mutex;
};

/* -- Private Methods -- */

static int log_policy_schedule_async_create(struct log_policy_type *policy, const log_policy_ctor ctor);

static int log_policy_schedule_async_lock(struct log_policy_type *policy);

static int log_policy_schedule_async_execute(struct log_policy_type *policy, log_policy_schedule_execute_cb callback, log_policy_schedule_data data);

static int log_policy_schedule_async_unlock(struct log_policy_type *policy);

static int log_policy_schedule_async_destroy(struct log_policy_type *policy);

/* -- Methods -- */

struct log_policy_interface_type *log_policy_schedule_async_interface(void)
{
	static struct log_policy_schedule_impl_type log_policy_schedule_async_impl_obj = {
		&log_policy_schedule_async_lock,
		&log_policy_schedule_async_execute,
		&log_policy_schedule_async_unlock
	};

	static struct log_policy_interface_type policy_interface_schedule = {
		&log_policy_schedule_async_create,
		&log_policy_schedule_async_impl_obj,
		&log_policy_schedule_async_destroy
	};

	return &policy_interface_schedule;
}

static int log_policy_schedule_async_create(struct log_policy_type *policy, const log_policy_ctor ctor)
{
	struct log_policy_schedule_async_data_type *async_data = malloc(sizeof(struct log_policy_schedule_async_data_type));

	(void)ctor;

	if (async_data == NULL)
	{
		return 1;
	}

	async_data->mutex = NULL;

	log_policy_instantiate(policy, async_data, LOG_POLICY_SCHEDULE_ASYNC);

	return 0;
}

static int log_policy_schedule_async_lock(struct log_policy_type *policy)
{
	(void)policy;

	/* mutex_lock(mutex); */

	return 0;
}

static int log_policy_schedule_async_execute(struct log_policy_type *policy, log_policy_schedule_execute_cb callback, log_policy_schedule_data data)
{
	(void)policy;

	return callback(policy, data);
}

static int log_policy_schedule_async_unlock(struct log_policy_type *policy)
{
	(void)policy;

	/* mutex_unlock(mutex); */

	return 0;
}

static int log_policy_schedule_async_destroy(struct log_policy_type *policy)
{
	struct log_policy_schedule_async_data_type *async_data = log_policy_instance(policy);

	if (async_data != NULL)
	{
		free(async_data);
	}

	return 0;
}
