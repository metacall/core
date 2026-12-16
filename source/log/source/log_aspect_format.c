/*
 *	Logger Library by Parra Studios
 *	Copyright (C) 2016 - 2026 Vicente Eduardo Ferrer Garcia <vic798@gmail.com>
 *
 *	A generic logger library providing application execution reports.
 *
 */

/* -- Headers -- */

#include <log/log_aspect_format.h>
#include <log/log_policy_format.h>

/* -- Member Data -- */

struct log_aspect_format_size_type
{
	struct log_record_type *record;
	size_t size;
};

struct log_aspect_format_serialize_type
{
	struct log_record_type *record;
	void *buffer;
	size_t size;
};

struct log_aspect_format_deserialize_type
{
	struct log_record_type *record;
	const void *buffer;
	size_t size;
};

/* -- Private Methods -- */

static log_aspect_data log_aspect_format_create(struct log_aspect_type *aspect, const log_aspect_ctor ctor);

static int log_aspect_format_impl_size_cb(struct log_aspect_type *aspect, struct log_policy_type *policy, log_aspect_notify_data notify_data);

static size_t log_aspect_format_impl_size(struct log_aspect_type *aspect, struct log_record_type *record);

static int log_aspect_format_impl_serialize_cb(struct log_aspect_type *aspect, struct log_policy_type *policy, log_aspect_notify_data notify_data);

static int log_aspect_format_impl_serialize(struct log_aspect_type *aspect, struct log_record_type *record, void *buffer, const size_t size);

static int log_aspect_format_impl_deserialize_cb(struct log_aspect_type *aspect, struct log_policy_type *policy, log_aspect_notify_data notify_data);

static int log_aspect_format_impl_deserialize(struct log_aspect_type *aspect, struct log_record_type *record, const void *buffer, const size_t size);

static int log_aspect_format_destroy(struct log_aspect_type *aspect);

/* -- Methods -- */

struct log_aspect_interface_type *log_aspect_format_interface(void)
{
	static struct log_aspect_format_impl_type log_aspect_format_impl_obj = {
		&log_aspect_format_impl_size,
		&log_aspect_format_impl_serialize,
		&log_aspect_format_impl_deserialize
	};

	static struct log_aspect_interface_type aspect_interface_format = {
		&log_aspect_format_create,
		&log_aspect_format_impl_obj,
		&log_aspect_format_destroy
	};

	return &aspect_interface_format;
}

static log_aspect_data log_aspect_format_create(struct log_aspect_type *aspect, const log_aspect_ctor ctor)
{
	/* TODO */
	(void)aspect;
	(void)ctor;

	return NULL;
}

static int log_aspect_format_impl_size_cb(struct log_aspect_type *aspect, struct log_policy_type *policy, log_aspect_notify_data notify_data)
{
	struct log_aspect_format_size_type *size_args = notify_data;

	struct log_policy_format_impl_type *format_impl = log_policy_derived(policy);

	size_args->size = format_impl->size(policy, size_args->record);

	(void)aspect;

	if (size_args->size == 0)
	{
		return 1;
	}

	return 0;
}

static size_t log_aspect_format_impl_size(struct log_aspect_type *aspect, struct log_record_type *record)
{
	struct log_aspect_format_size_type notify_data;

	notify_data.record = record;
	notify_data.size = 0;

	/* TODO: design error (critical), repleace this in the future */
	if (log_aspect_notify_first(aspect, &log_aspect_format_impl_size_cb, (log_aspect_notify_data)&notify_data) != 0)
	{
		return 0;
	}

	return notify_data.size;
}

static int log_aspect_format_impl_serialize_cb(struct log_aspect_type *aspect, struct log_policy_type *policy, log_aspect_notify_data notify_data)
{
	struct log_aspect_format_serialize_type *serialize_args = notify_data;

	struct log_policy_format_impl_type *format_impl = log_policy_derived(policy);

	size_t written_size = format_impl->serialize(policy, serialize_args->record, serialize_args->buffer, serialize_args->size);

	(void)aspect;

	return (written_size != serialize_args->size);
}

static int log_aspect_format_impl_serialize(struct log_aspect_type *aspect, struct log_record_type *record, void *buffer, const size_t size)
{
	struct log_aspect_format_serialize_type notify_data;

	notify_data.record = record;
	notify_data.buffer = buffer;
	notify_data.size = size;

	return log_aspect_notify_all(aspect, &log_aspect_format_impl_serialize_cb, (log_aspect_notify_data)&notify_data);
}

static int log_aspect_format_impl_deserialize_cb(struct log_aspect_type *aspect, struct log_policy_type *policy, log_aspect_notify_data notify_data)
{
	struct log_aspect_format_deserialize_type *deserialize_args = notify_data;

	struct log_policy_format_impl_type *format_impl = log_policy_derived(policy);

	size_t size = format_impl->deserialize(policy, deserialize_args->record, deserialize_args->buffer, deserialize_args->size);

	(void)aspect;

	return (deserialize_args->size != size);
}

static int log_aspect_format_impl_deserialize(struct log_aspect_type *aspect, struct log_record_type *record, const void *buffer, const size_t size)
{
	struct log_aspect_format_deserialize_type notify_data;

	notify_data.record = record;
	notify_data.buffer = buffer;
	notify_data.size = size;

	return log_aspect_notify_all(aspect, &log_aspect_format_impl_deserialize_cb, (log_aspect_notify_data)&notify_data);
}

static int log_aspect_format_destroy(struct log_aspect_type *aspect)
{
	/* TODO */
	(void)aspect;

	return 0;
}
