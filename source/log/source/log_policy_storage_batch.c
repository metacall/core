/*
*	Logger Library by Parra Studios
*	Copyright (C) 2016 - 2026 Vicente Eduardo Ferrer Garcia <vic798@gmail.com>
*
*	A generic logger library providing application execution reports.
*
*/

/* -- Headers -- */

#include <log/log_policy_storage.h>
#include <log/log_policy_storage_batch.h>

/* -- Definitions -- */

#define LOG_POLICY_STORAGE_BATCH_MIN_SIZE ((size_t)0x00000200)
#define LOG_POLICY_STORAGE_BATCH_MAX_SIZE ((size_t)0x00010000)

/* -- Forward Declarations -- */

struct log_policy_storage_batch_data_type;

/* -- Member Data -- */

struct log_policy_storage_batch_data_type
{
	void *buffer;
	size_t count;
	size_t size;
};

/* -- Private Methods -- */

static int log_policy_storage_batch_create(struct log_policy_type *policy, const log_policy_ctor ctor);

static int log_policy_storage_batch_append(struct log_policy_type *policy, struct log_record_type *const record);

static int log_policy_storage_batch_flush(struct log_policy_type *policy);

static int log_policy_storage_batch_destroy(struct log_policy_type *policy);

/* -- Methods -- */

struct log_policy_interface_type *log_policy_storage_batch_interface(void)
{
	static struct log_policy_storage_impl_type log_policy_storage_batch_impl_obj = {
		&log_policy_storage_batch_append,
		&log_policy_storage_batch_flush
	};

	static struct log_policy_interface_type policy_interface_storage = {
		&log_policy_storage_batch_create,
		&log_policy_storage_batch_impl_obj,
		&log_policy_storage_batch_destroy
	};

	return &policy_interface_storage;
}

static int log_policy_storage_batch_create(struct log_policy_type *policy, const log_policy_ctor ctor)
{
	struct log_policy_storage_batch_data_type *batch_data = malloc(sizeof(struct log_policy_storage_batch_data_type));

	struct log_policy_storage_batch_ctor_type *const batch_ctor = ctor;

	if (batch_data == NULL)
	{
		return 1;
	}

	batch_data->count = 0;

	if (batch_ctor != NULL && batch_ctor->size >= LOG_POLICY_STORAGE_BATCH_MIN_SIZE && batch_ctor->size <= LOG_POLICY_STORAGE_BATCH_MAX_SIZE)
	{
		batch_data->size = batch_ctor->size;
	}
	else
	{
		batch_data->size = LOG_POLICY_STORAGE_BATCH_MIN_SIZE;
	}

	batch_data->buffer = malloc(batch_data->size);

	if (batch_data->buffer == NULL)
	{
		free(batch_data);

		return 1;
	}

	log_policy_instantiate(policy, batch_data, LOG_POLICY_STORAGE_BATCH);

	return 0;
}

static int log_policy_storage_batch_append(struct log_policy_type *policy, struct log_record_type *const record)
{
	(void)policy;
	(void)record;

	/* TODO */

	return 0;
}

static int log_policy_storage_batch_flush(struct log_policy_type *policy)
{
	(void)policy;

	/* TODO */

	return 0;
}

static int log_policy_storage_batch_destroy(struct log_policy_type *policy)
{
	struct log_policy_storage_batch_data_type *batch_data = log_policy_instance(policy);

	if (batch_data != NULL)
	{
		if (batch_data->buffer != NULL)
		{
			free(batch_data->buffer);
		}

		free(batch_data);
	}

	return 0;
}
