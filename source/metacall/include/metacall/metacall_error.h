/*
 *	MetaCall Library by Parra Studios
 *	A library for providing a foreign function interface calls.
 *
 *	Copyright (C) 2016 - 2026 Vicente Eduardo Ferrer Garcia <vic798@gmail.com>
 *
 *	Licensed under the Apache License, Version 2.0 (the "License");
 *	you may not use this file except in compliance with the License.
 *	You may obtain a copy of the License at
 *
 *		http://www.apache.org/licenses/LICENSE-2.0
 *
 *	Unless required by applicable law or agreed to in writing, software
 *	distributed under the License is distributed on an "AS IS" BASIS,
 *	WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
 *	See the License for the specific language governing permissions and
 *	limitations under the License.
 *
 */

#ifndef METACALL_ERROR_H
#define METACALL_ERROR_H

/* -- Headers -- */

#include <metacall/metacall_api.h>
#include <metacall/metacall_decl.h>

#ifdef __cplusplus
extern "C" {
#endif

/* -- Headers -- */

#include <stdint.h>

/* -- Member Data -- */

struct metacall_exception_type
{
	const char *message;
	const char *label;
	int64_t code;
	const char *stacktrace;
};

/* -- Type Definitions -- */

typedef struct metacall_exception_type metacall_error_t;

/* -- Methods -- */

/**
*  @brief
*    Create a value of type exception, the strings are copied into it
*
*  @param[in] message
*    Message of the exception
*
*  @param[in] label
*    Label of the exception
*
*  @param[in] code
*    Error code of the exception
*
*  @param[in] stacktrace
*    Stack trace of the exception
*
*  @return
*    The value of type exception if success, null otherwise
*/
METACALL_API metacall_value_t *metacall_error_exception(const char *message, const char *label, int64_t code, const char *stacktrace);

/**
*  @brief
*    Create an throwable value from an exception with a simple API in a single instruction
*
*  @param[in] label
*    Label of the exception
*
*  @param[in] code
*    Error code of the exception
*
*  @param[in] stacktrace
*    Stack trace of the exception
*
*  @param[in] message
*    Message of the exception to be formatted with the variable arguments
*
*  @param[in] va_args
*    Arguments for formatting the message
*
*  @return
*    The value of type throwable containing the exception created
*/
METACALL_API metacall_value_t *metacall_error_throw(const char *label, int64_t code, const char *stacktrace, const char *message, ...);

/**
*  @brief
*    Retrieve the exception from a value, it can be either a throwable value with an exception inside or an exception itself
*
*  @param[in] v
*    Value that represents the exception to be retrieved
*
*  @param[out] ex
*    Exception that will be used as out parameter, the lifetime of the struct fields is attached to @v
*
*  @return
*    Zero if success, different from zero otherwise
*/
METACALL_API int metacall_error_from_value(metacall_value_t *v, metacall_error_t *ex);

/**
*  @brief
*    Retrieve last error that has happened after a call to any API from MetaCall
*
*  @param[out] ex
*    Exception that will be used as out parameter, the lifetime of the struct fields is attached to the internal MetaCall exception
*
*  @return
*    Zero if success, different from zero otherwise
*/
METACALL_API int metacall_error_last(metacall_error_t *ex);

/**
*  @brief
*    Clear last error that has happened after a call to any API from MetaCall
*/
METACALL_API void metacall_error_clear(void);

/**
*  @brief
*    Record a throwable value as the last error for the calling thread. Called
*    internally by metacallfv_s when a loader returns a TYPE_THROWABLE value.
*    May also be called by ports or loaders that want to set the last error
*    directly. Copies @v so the caller retains ownership of the original value.
*
*  @param[in] v
*    Throwable value to record; must be of type TYPE_THROWABLE
*/
METACALL_API void metacall_error_set_last(void *v);

#ifdef __cplusplus
}
#endif

#endif /* METACALL_ERROR_H */
