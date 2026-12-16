/*
 *	Logger Library by Parra Studios
 *	Copyright (C) 2016 - 2026 Vicente Eduardo Ferrer Garcia <vic798@gmail.com>
 *
 *	A generic logger library providing application execution reports.
 *
 */

/* -- Headers -- */

#include <log/log_aspect_stream.h>
#include <log/log_policy_stream.h>

#include <log/log_aspect_schedule.h>
#include <log/log_policy_schedule.h>

#include <log/log_aspect_format.h>
#include <log/log_policy_format.h>

#include <log/log_impl.h>
#include <log/log_record.h>

/* -- Forward Declarations -- */

struct log_aspect_stream_execute_cb_data_type;

struct log_aspect_stream_write_cb_data_type;

/* -- Member Data -- */

struct log_aspect_stream_write_cb_data_type
{
	struct log_impl_type *impl;
	struct log_record_type *record;
};

struct log_aspect_stream_execute_cb_data_type
{
	struct log_impl_type *impl;
	struct log_aspect_type *aspect;
	struct log_record_ctor_type *record_ctor;
};

/* -- Private Methods -- */

static log_aspect_data log_aspect_stream_create(struct log_aspect_type *aspect, const log_aspect_ctor ctor);

static int log_aspect_stream_impl_write_cb(struct log_aspect_type *aspect, struct log_policy_type *policy, log_aspect_notify_data notify_data);

static int log_aspect_stream_impl_write(struct log_aspect_type *aspect, struct log_record_ctor_type *const record_ctor);

static int log_aspect_stream_impl_flush_cb(struct log_aspect_type *aspect, struct log_policy_type *policy, log_aspect_notify_data notify_data);

static int log_aspect_stream_impl_flush(struct log_aspect_type *aspect);

static int log_aspect_stream_destroy(struct log_aspect_type *aspect);

/* -- Methods -- */

struct log_aspect_interface_type *log_aspect_stream_interface(void)
{
	static struct log_aspect_stream_impl_type log_aspect_stream_impl_obj = {
		&log_aspect_stream_impl_write,
		&log_aspect_stream_impl_flush
	};

	static struct log_aspect_interface_type aspect_interface_stream = {
		&log_aspect_stream_create,
		&log_aspect_stream_impl_obj,
		&log_aspect_stream_destroy
	};

	return &aspect_interface_stream;
}

static log_aspect_data log_aspect_stream_create(struct log_aspect_type *aspect, const log_aspect_ctor ctor)
{
	/* TODO */
	(void)aspect;
	(void)ctor;

	return NULL;
}

static int log_aspect_stream_impl_write_cb(struct log_aspect_type *aspect, struct log_policy_type *policy, log_aspect_notify_data notify_data)
{
	struct log_aspect_stream_write_cb_data_type *write_args = notify_data;

	struct log_policy_stream_impl_type *stream_impl = log_policy_derived(policy);

	struct log_aspect_type *format = log_impl_aspect(write_args->impl, LOG_ASPECT_FORMAT);

	struct log_aspect_format_impl_type *format_impl = log_aspect_derived(format);

	size_t size = format_impl->size(format, write_args->record);

	(void)aspect;

	if (size == 0)
	{
		return 1;
	}

	/* TODO: remove this, use storage policy instead */
	{
		void *buffer = malloc(size);

		int result = 1;

		if (buffer == NULL)
		{
			return 1;
		}

		if (format_impl->serialize(format, write_args->record, buffer, size) != 0)
		{
			free(buffer);

			return 1;
		}

		if (stream_impl->write(policy, buffer, size) == 0)
		{
			result = stream_impl->flush(policy);
		}

		free(buffer);

		return result;
	}
}

static int log_aspect_stream_impl_write_execute_cb(struct log_policy_type *policy, log_aspect_schedule_data data)
{
	struct log_aspect_stream_execute_cb_data_type *execute_data = data;

	struct log_policy_schedule_impl_type *schedule_impl = log_policy_derived(policy);

	struct log_handle_type *handle = log_impl_handle(execute_data->impl);

	struct log_record_type *record;

	int result;

	struct log_aspect_stream_write_cb_data_type write_data;

	if (schedule_impl->lock(policy) != 0)
	{
		return 1;
	}

	record = log_handle_push(handle, execute_data->record_ctor);

	if (schedule_impl->unlock(policy) != 0)
	{
		return 1;
	}

	if (record == NULL)
	{
		return 1;
	}

	write_data.impl = execute_data->impl;
	write_data.record = record;

	result = log_aspect_notify_all(execute_data->aspect, &log_aspect_stream_impl_write_cb, (log_aspect_notify_data)&write_data);

	if (schedule_impl->lock(policy) != 0)
	{
		return 1;
	}

	log_handle_pop(handle);

	if (schedule_impl->unlock(policy) != 0)
	{
		return 1;
	}

	return result;
}

static int log_aspect_stream_impl_write(struct log_aspect_type *aspect, struct log_record_ctor_type *const record_ctor)
{
	struct log_impl_type *impl = log_aspect_parent(aspect);

	struct log_aspect_type *schedule = log_impl_aspect(impl, LOG_ASPECT_SCHEDULE);

	struct log_aspect_schedule_impl_type *schedule_impl = log_aspect_derived(schedule);

	struct log_aspect_stream_execute_cb_data_type data;

	data.impl = impl;
	data.aspect = aspect;
	data.record_ctor = record_ctor;

	return schedule_impl->execute(schedule, &log_aspect_stream_impl_write_execute_cb, (log_aspect_schedule_data)&data);
}

static int log_aspect_stream_impl_flush_cb(struct log_aspect_type *aspect, struct log_policy_type *policy, log_aspect_notify_data notify_data)
{
	struct log_policy_stream_impl_type *stream_impl = log_policy_derived(policy);

	(void)aspect;
	(void)notify_data;

	return stream_impl->flush(policy);
}

static int log_aspect_stream_impl_flush(struct log_aspect_type *aspect)
{
	return log_aspect_notify_all(aspect, &log_aspect_stream_impl_flush_cb, NULL);
}

static int log_aspect_stream_destroy(struct log_aspect_type *aspect)
{
	/* TODO */
	(void)aspect;

	return 0;
}
