/*
 *	Logger Library by Parra Studios
 *	Copyright (C) 2016 - 2026 Vicente Eduardo Ferrer Garcia <vic798@gmail.com>
 *
 *	A generic logger library providing application execution reports.
 *
 */

#ifndef LOG_POLICY_STORAGE_H
#define LOG_POLICY_STORAGE_H

/* -- Headers -- */

#include <log/log_api.h>

#include <log/log_policy.h>
#include <log/log_record.h>

#ifdef __cplusplus
extern "C" {
#endif

/* -- Definitions -- */

enum log_policy_storage_id
{
	LOG_POLICY_STORAGE_BATCH = 0x00,
	LOG_POLICY_STORAGE_SEQUENTIAL = 0x01,

	LOG_POLICY_STORAGE_SIZE
};

/* -- Forward Declarations -- */

struct log_policy_storage_impl_type;

/* -- Type Definitions -- */

typedef int (*log_policy_storage_append)(struct log_policy_type *, struct log_record_type *const);
typedef int (*log_policy_storage_flush)(struct log_policy_type *);

/* -- Member Data -- */

struct log_policy_storage_impl_type
{
	log_policy_storage_append append;
	log_policy_storage_flush flush;
};

/* -- Methods -- */

LOG_API struct log_policy_interface_type *log_policy_storage(const log_policy_id policy_storage_id);

LOG_API struct log_policy_type *log_policy_storage_batch(size_t size);

LOG_API struct log_policy_type *log_policy_storage_sequential(void);

#ifdef __cplusplus
}
#endif

#endif /* LOG_POLICY_STORAGE_H */
