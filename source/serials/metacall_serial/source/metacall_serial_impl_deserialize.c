/*
 *	Serial Library by Parra Studios
 *	A cross-platform library for managing multiple serialization and deserialization formats.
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

/* -- Headers -- */

#include <metacall_serial/metacall_serial_impl_deserialize.h>

#include <log/log.h>

#include <ctype.h>
#include <limits.h>
#include <stdlib.h>
#include <string.h>

/* -- Private Methods -- */

static int metacall_serial_impl_deserialize_bool(struct value_type **v, const char *src, size_t length);

static int metacall_serial_impl_deserialize_char(struct value_type **v, const char *src, size_t length);

static int metacall_serial_impl_deserialize_short(struct value_type **v, const char *src, size_t length);

static int metacall_serial_impl_deserialize_int(struct value_type **v, const char *src, size_t length);

static int metacall_serial_impl_deserialize_long(struct value_type **v, const char *src, size_t length);

static int metacall_serial_impl_deserialize_float(struct value_type **v, const char *src, size_t length);

static int metacall_serial_impl_deserialize_double(struct value_type **v, const char *src, size_t length);

static int metacall_serial_impl_deserialize_string(struct value_type **v, const char *src, size_t length);

static int metacall_serial_impl_deserialize_buffer(struct value_type **v, const char *src, size_t length);

static int metacall_serial_impl_deserialize_array(struct value_type **v, const char *src, size_t length);

static int metacall_serial_impl_deserialize_map(struct value_type **v, const char *src, size_t length);

static int metacall_serial_impl_deserialize_ptr(struct value_type **v, const char *src, size_t length);

static int metacall_serial_impl_deserialize_null(struct value_type **v, const char *src, size_t length);

/* -- Private Methods (Implementation) -- */

/* Copy a token of the given length into a buffer we terminate ourselves, so the
 * C library parsers never read past the buffer the caller handed us. */
static int metacall_serial_impl_copy_token(char *dest, size_t dest_size, const char *src, size_t length)
{
	if (length >= dest_size)
	{
		return 1;
	}

	memcpy(dest, src, length);

	dest[length] = '\0';

	return 0;
}

/* -- Methods -- */

metacall_deserialize_impl_ptr metacall_serial_impl_deserialize_func(type_id id)
{
	static metacall_deserialize_impl_ptr deserialize_func[TYPE_SIZE] = {
		&metacall_serial_impl_deserialize_bool,
		&metacall_serial_impl_deserialize_char,
		&metacall_serial_impl_deserialize_short,
		&metacall_serial_impl_deserialize_int,
		&metacall_serial_impl_deserialize_long,
		&metacall_serial_impl_deserialize_float,
		&metacall_serial_impl_deserialize_double,
		&metacall_serial_impl_deserialize_string,
		&metacall_serial_impl_deserialize_buffer,
		&metacall_serial_impl_deserialize_array,
		&metacall_serial_impl_deserialize_map,
		&metacall_serial_impl_deserialize_ptr,
		metacall_serial_impl_deserialize_null
	};

	return deserialize_func[id];
}

int metacall_serial_impl_deserialize_bool(struct value_type **v, const char *src, size_t length)
{
	static const char true_str[] = "true";

	static const char false_str[] = "false";

	if (strncmp(src, true_str, length) == 0)
	{
		*v = value_create_bool((boolean)1L);

		return (*v == NULL);
	}

	if (strncmp(src, false_str, length) == 0)
	{
		*v = value_create_bool((boolean)0L);

		return (*v == NULL);
	}

	return 1;
}

int metacall_serial_impl_deserialize_char(struct value_type **v, const char *src, size_t length)
{
	char buffer[8];

	long l = 0;

	if (length < 3 || src[0] != '0' || src[1] != 'x')
	{
		return 1;
	}

	if (metacall_serial_impl_copy_token(buffer, sizeof(buffer), src, length) != 0)
	{
		return 1;
	}

	l = strtol(buffer, NULL, 16);

	if (l < 0 || l > 255)
	{
		return 1;
	}

	*v = value_create_char((char)(l & 0xFF));

	return (*v == NULL);
}

int metacall_serial_impl_deserialize_short(struct value_type **v, const char *src, size_t length)
{
	/* TODO */
	(void)v;
	(void)src;
	(void)length;

	return 1;
}

int metacall_serial_impl_deserialize_int(struct value_type **v, const char *src, size_t length)
{
	char buffer[16];

	long number;

	size_t iterator;

	if (isdigit((int)src[0]) == 0 && src[0] != '-' && src[0] != '+')
	{
		return 1;
	}

	for (iterator = 1; iterator < length; ++iterator)
	{
		if (isdigit((int)src[iterator]) == 0)
		{
			return 1;
		}
	}

	if (metacall_serial_impl_copy_token(buffer, sizeof(buffer), src, length) != 0)
	{
		return 1;
	}

	number = strtol(buffer, NULL, 10);

	if (number < INT_MIN || number > INT_MAX)
	{
		return 1;
	}

	*v = value_create_int((int)number);

	return (*v == NULL);
}

int metacall_serial_impl_deserialize_long(struct value_type **v, const char *src, size_t length)
{
	char buffer[24];

	size_t last, iterator;

	if (length < 2)
	{
		return 1;
	}

	last = length - 1;

	if (isdigit((int)src[0]) == 0 && src[0] != '-' && src[0] != '+')
	{
		return 1;
	}

	for (iterator = 1; iterator < last; ++iterator)
	{
		if (isdigit((int)src[iterator]) == 0)
		{
			return 1;
		}
	}

	if (src[last] != 'L')
	{
		return 1;
	}

	if (metacall_serial_impl_copy_token(buffer, sizeof(buffer), src, last) != 0)
	{
		return 1;
	}

	*v = value_create_long(strtol(buffer, NULL, 10));

	return (*v == NULL);
}

int metacall_serial_impl_deserialize_float(struct value_type **v, const char *src, size_t length)
{
	char buffer[64];

	size_t iterator, is_digit;

	/* TODO: Improve parser */
	for (is_digit = 0, iterator = 0; iterator < length; ++iterator)
	{
		if (isdigit((int)src[iterator]) == 0 &&
			src[iterator] != '.' &&
			src[iterator] != '-' &&
			src[iterator] != '+' &&
			src[iterator] != 'E' &&
			src[iterator] != 'f')
		{
			return 1;
		}

		if (src[iterator] == '.')
		{
			if (is_digit == 1)
			{
				return 1;
			}

			is_digit = 1;
		}
	}

	if (metacall_serial_impl_copy_token(buffer, sizeof(buffer), src, length) != 0)
	{
		return 1;
	}

	/* TODO: Warning possible information lost in casting */
	*v = value_create_float((float)strtod(buffer, NULL));

	return (*v == NULL);
}

int metacall_serial_impl_deserialize_double(struct value_type **v, const char *src, size_t length)
{
	char buffer[64];

	size_t iterator, is_digit;

	/* TODO: Improve parser */
	for (is_digit = 0, iterator = 0; iterator < length; ++iterator)
	{
		if (isdigit((int)src[iterator]) == 0 &&
			src[iterator] != '.' &&
			src[iterator] != '-' &&
			src[iterator] != '+' &&
			src[iterator] != 'E')
		{
			return 1;
		}

		if (src[iterator] == '.')
		{
			if (is_digit == 1)
			{
				return 1;
			}

			is_digit = 1;
		}
	}

	if (metacall_serial_impl_copy_token(buffer, sizeof(buffer), src, length) != 0)
	{
		return 1;
	}

	*v = value_create_double(strtod(buffer, NULL));

	return (*v == NULL);
}

int metacall_serial_impl_deserialize_string(struct value_type **v, const char *src, size_t length)
{
	size_t iterator;

	for (iterator = 0; iterator < length; ++iterator)
	{
		if (isalnum((int)src[iterator]) == 0)
		{
			return 1;
		}
	}

	*v = value_create_string(src, length);

	return (*v == NULL);
}

int metacall_serial_impl_deserialize_buffer(struct value_type **v, const char *src, size_t length)
{
	/* TODO */
	(void)v;
	(void)src;
	(void)length;

	return 1;
}

int metacall_serial_impl_deserialize_array(struct value_type **v, const char *src, size_t length)
{
	/* TODO */
	(void)v;
	(void)src;
	(void)length;

	return 1;
}

int metacall_serial_impl_deserialize_map(struct value_type **v, const char *src, size_t length)
{
	/* TODO */
	(void)v;
	(void)src;
	(void)length;

	return 1;
}

int metacall_serial_impl_deserialize_ptr(struct value_type **v, const char *src, size_t length)
{
	/* TODO */
	(void)v;
	(void)src;
	(void)length;

	return 1;
}

int metacall_serial_impl_deserialize_null(struct value_type **v, const char *src, size_t length)
{
	static const char null_str[] = "(null)";

	if (strncmp(src, null_str, length) == 0)
	{
		*v = value_create_null();

		return (*v == NULL);
	}

	return 1;
}
