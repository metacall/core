/*
 *	Logger Library by Parra Studios
 *	Copyright (C) 2016 - 2026 Vicente Eduardo Ferrer Garcia <vic798@gmail.com>
 *
 *	A generic logger library providing application execution reports.
 *
 */

#ifndef LOG_POLICY_FORMAT_H
#define LOG_POLICY_FORMAT_H

/* -- Headers -- */

#include <log/log_api.h>

#include <log/log_policy.h>
#include <log/log_policy_format_binary.h>
#include <log/log_policy_format_custom.h>
#include <log/log_policy_format_text.h>

#include <log/log_record.h>

#ifdef __cplusplus
extern "C" {
#endif

/* -- Enumerations -- */

enum log_policy_format_id
{
	LOG_POLICY_FORMAT_BINARY = 0x00,
	LOG_POLICY_FORMAT_TEXT = 0x01,
	LOG_POLICY_FORMAT_CUSTOM = 0x02,

	LOG_POLICY_FORMAT_SIZE
};

/* -- Forward Declarations -- */

struct log_policy_format_impl_type;

/* -- Type Definitions -- */

typedef size_t (*log_policy_format_size)(struct log_policy_type *, struct log_record_type *const);
typedef size_t (*log_policy_format_serialize)(struct log_policy_type *, struct log_record_type *const, void *, const size_t);
typedef size_t (*log_policy_format_deserialize)(struct log_policy_type *, struct log_record_type *, const void *, const size_t);

/* -- Member Data -- */

struct log_policy_format_impl_type
{
	log_policy_format_size size;
	log_policy_format_serialize serialize;
	log_policy_format_deserialize deserialize;
};

/* -- Methods -- */

LOG_API struct log_policy_interface_type *log_policy_format(const log_policy_id policy_format_id);

LOG_API struct log_policy_type *log_policy_format_binary(void);

LOG_API struct log_policy_type *log_policy_format_text(void);

LOG_API struct log_policy_type *log_policy_format_text_flags(unsigned int flags);

LOG_API struct log_policy_type *log_policy_format_custom(void *context, log_policy_format_custom_size_ptr format_size, log_policy_format_custom_serialize_ptr format_serialize, log_policy_format_custom_deserialize_ptr format_deserialize);

#ifdef __cplusplus
}
#endif

#endif /* LOG_POLICY_FORMAT_H */
