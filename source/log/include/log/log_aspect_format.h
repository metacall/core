/*
 *	Logger Library by Parra Studios
 *	Copyright (C) 2016 - 2026 Vicente Eduardo Ferrer Garcia <vic798@gmail.com>
 *
 *	A generic logger library providing application execution reports.
 *
 */

#ifndef LOG_ASPECT_FORMAT_H
#define LOG_ASPECT_FORMAT_H

/* -- Headers -- */

#include <log/log_api.h>

#include <log/log_aspect.h>
#include <log/log_record.h>

#ifdef __cplusplus
extern "C" {
#endif

/* -- Forward Declarations -- */

struct log_aspect_format_impl_type;

/* -- Type Definitions -- */

typedef size_t (*log_aspect_format_size)(struct log_aspect_type *, struct log_record_type *);
typedef int (*log_aspect_format_serialize)(struct log_aspect_type *, struct log_record_type *, void *, const size_t);
typedef int (*log_aspect_format_deserialize)(struct log_aspect_type *, struct log_record_type *, const void *, const size_t);

/* -- Member Data -- */

struct log_aspect_format_impl_type
{
	log_aspect_format_size size;
	log_aspect_format_serialize serialize;
	log_aspect_format_deserialize deserialize;
};

/* -- Methods -- */

LOG_API struct log_aspect_interface_type *log_aspect_format_interface(void);

#ifdef __cplusplus
}
#endif

#endif /* LOG_ASPECT_FORMAT_H */
