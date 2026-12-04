/*
 *	Logger Library by Parra Studios
 *	Copyright (C) 2016 - 2026 Vicente Eduardo Ferrer Garcia <vic798@gmail.com>
 *
 *	A generic logger library providing application execution reports.
 *
 */

#ifndef LOG_POLICY_STREAM_CUSTOM_H
#define LOG_POLICY_STREAM_CUSTOM_H

/* -- Headers -- */

#include <log/log_api.h>

#include <log/log_policy.h>

#ifdef __cplusplus
extern "C" {
#endif

/* -- Headers -- */

#include <stdint.h>

/* -- Forward Declarations -- */

struct log_policy_stream_custom_ctor_type;

/* -- Member Data -- */

struct log_policy_stream_custom_ctor_type
{
	void *context;
	int (*stream_write)(void *, const char *, const size_t);
	int (*stream_flush)(void *);
};

/* -- Methods -- */

LOG_API struct log_policy_interface_type *log_policy_stream_custom_interface(void);

#ifdef __cplusplus
}
#endif

#endif /* LOG_POLICY_STREAM_CUSTOM_H */
