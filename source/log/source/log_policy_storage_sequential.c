/*
*	Logger Library by Parra Studios
*	Copyright (C) 2016 - 2026 Vicente Eduardo Ferrer Garcia <vic798@gmail.com>
*
*	A generic logger library providing application execution reports.
*
*/

/* -- Headers -- */

#include <log/log_policy_storage.h>
#include <log/log_policy_storage_sequential.h>

/* -- Private Methods -- */

static int log_policy_storage_sequential_create(struct log_policy_type *policy, const log_policy_ctor ctor);

static int log_policy_storage_sequential_append(struct log_policy_type *policy, struct log_record_type *const record);

static int log_policy_storage_sequential_flush(struct log_policy_type *policy);

static int log_policy_storage_sequential_destroy(struct log_policy_type *policy);

/* -- Methods -- */

struct log_policy_interface_type *log_policy_storage_sequential_interface(void)
{
	static struct log_policy_storage_impl_type log_policy_storage_sequential_impl_obj = {
		&log_policy_storage_sequential_append,
		&log_policy_storage_sequential_flush
	};

	static struct log_policy_interface_type policy_interface_storage = {
		&log_policy_storage_sequential_create,
		&log_policy_storage_sequential_impl_obj,
		&log_policy_storage_sequential_destroy
	};

	return &policy_interface_storage;
}

static int log_policy_storage_sequential_create(struct log_policy_type *policy, const log_policy_ctor ctor)
{
	(void)ctor;

	log_policy_instantiate(policy, NULL, LOG_POLICY_STORAGE_SEQUENTIAL);

	return 0;
}

static int log_policy_storage_sequential_append(struct log_policy_type *policy, struct log_record_type *const record)
{
	(void)policy;
	(void)record;

	/* TODO */

	return 0;
}

static int log_policy_storage_sequential_flush(struct log_policy_type *policy)
{
	(void)policy;

	/* TODO */

	return 0;
}

static int log_policy_storage_sequential_destroy(struct log_policy_type *policy)
{
	(void)policy;

	return 0;
}
