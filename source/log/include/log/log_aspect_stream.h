/*
 *	Logger Library by Parra Studios
 *	Copyright (C) 2016 - 2026 Vicente Eduardo Ferrer Garcia <vic798@gmail.com>
 *
 *	A generic logger library providing application execution reports.
 *
 */

#ifndef LOG_ASPECT_STREAM_H
#define LOG_ASPECT_STREAM_H

/* -- Headers -- */

#include <log/log_api.h>

#include <log/log_aspect.h>
#include <log/log_handle.h>
#include <log/log_record.h>

#ifdef __cplusplus
extern "C" {
#endif

/* -- Forward Declarations -- */

struct log_aspect_stream_impl_type;

/* -- Type Definitions -- */

typedef int (*log_aspect_stream_write)(struct log_aspect_type *, struct log_record_ctor_type *const);
typedef int (*log_aspect_stream_flush)(struct log_aspect_type *);

/* -- Member Data -- */

struct log_aspect_stream_impl_type
{
	log_aspect_stream_write write;
	log_aspect_stream_flush flush;
};

/* -- Methods -- */

LOG_API struct log_aspect_interface_type *log_aspect_stream_interface(void);

#ifdef __cplusplus
}
#endif

#endif /* LOG_ASPECT_STREAM_H */
