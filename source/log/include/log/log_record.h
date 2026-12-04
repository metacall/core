/*
 *	Logger Library by Parra Studios
 *	Copyright (C) 2016 - 2026 Vicente Eduardo Ferrer Garcia <vic798@gmail.com>
 *
 *	A generic logger library providing application execution reports.
 *
 */

#ifndef LOG_RECORD_H
#define LOG_RECORD_H

/* -- Headers -- */

#include <log/log_api.h>

#include <log/log_level.h>

#include <threading/threading_thread_id.h>

#ifdef __cplusplus
extern "C" {
#endif

/* -- Headers -- */

#include <stdarg.h>
#include <stdlib.h>
#include <time.h>

/* -- Macros -- */

#if defined(_MSC_VER) && (_MSC_VER >= 1300)
	#define log_record_function() __FUNCTION__
#elif defined(__GNUC__) || defined(__MINGW32__) || defined(__MINGW64__) || defined(__CYGWIN__)
	#if (defined(__cplusplus) && (__cplusplus >= 201103L)) || \
		(defined(__STDC__) && defined(__STDC_VERSION__) && (__STDC_VERSION__ >= 199901L))

		#define log_record_function() __func__
	#else
		#define log_record_function() __PRETTY_FUNCTION__
	#endif
#elif defined(__BORLANDC__)
	#define log_record_function() __FUNC__
#elif defined(__STDC__) && defined(__STDC_VERSION__) && (__STDC_VERION__ >= 199901L)
	#define log_record_function() __func__
#else
	#define LOG_RECORD_FUNCTION_UNKNOWN_IMPL 1
	#log_record_function() __log_record_unknown_function__()
#endif

/* -- Forward Declarations -- */

struct log_record_ctor_type;

struct log_record_type;

/* -- Member Data -- */

struct log_record_va_list_type
{
	va_list data;
};

struct log_record_ctor_type
{
	size_t line;
	const char *func;
	const char *file;
	enum log_level_id level;
	const char *message;
	struct log_record_va_list_type *variable_args;
};

/* -- Private Methods -- */

#if defined(LOG_RECORD_FUNCTION_UNKNOWN_IMPL)
LOG_API const char *__log_record_unknown_function__(void);
#endif

/* -- Protected Methods -- */

LOG_NO_EXPORT size_t log_record_size(void);

/* -- Methods -- */

LOG_API struct log_record_type *log_record_create(struct log_record_ctor_type *const record_ctor);

LOG_API struct log_record_type *log_record_initialize(struct log_record_type *record, struct log_record_ctor_type *const record_ctor);

LOG_API const time_t *log_record_time(struct log_record_type *record);

LOG_API uint64_t log_record_thread_id(struct log_record_type *record);

LOG_API size_t log_record_line(struct log_record_type *record);

LOG_API const char *log_record_func(struct log_record_type *record);

LOG_API const char *log_record_file(struct log_record_type *record);

LOG_API enum log_level_id log_record_level(struct log_record_type *record);

LOG_API const char *log_record_message(struct log_record_type *record);

LOG_API struct log_record_va_list_type *log_record_variable_args(struct log_record_type *record);

LOG_API int log_record_destroy(struct log_record_type *record);

#ifdef __cplusplus
}
#endif

#endif /* LOG_RECORD_H */
