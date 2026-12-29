/*
 *	Portability Library by Parra Studios
 *	A generic cross-platform portability utility.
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

#include <portability/portability_path.h>

#include <stdint.h>
#include <stdlib.h>
#include <string.h>

/* Define separator checking for any platform */
#define PORTABILITY_PATH_SEPARATOR_ALL(chr) (chr == '\\' || chr == '/')

static size_t portability_path_basename_offset(const char *const path, const size_t path_size)
{
	size_t offset = path_size;

	while (offset > 0 && !PORTABILITY_PATH_SEPARATOR(path[offset - 1]))
	{
		--offset;
	}

	return offset;
}

size_t portability_path_get_name(const char *const path, const size_t path_size, char *const name, const size_t name_size)
{
	size_t name_start, rightmost_dot, length, size;

	if (path == NULL)
	{
		if (name == NULL || name_size == 0)
		{
			return 0;
		}

		name[0] = '\0';

		return 1;
	}

	/* Find rightmost path separator */
	name_start = portability_path_basename_offset(path, path_size);

	/* Find rightmost dot */
	rightmost_dot = path_size;

	while (rightmost_dot != name_start && path[rightmost_dot - 1] != '.')
	{
		--rightmost_dot;
	}

	/* No dots found, or name starts with dot and is non-empty, use whole name */
	if (rightmost_dot == name_start || (rightmost_dot == name_start + 1 && rightmost_dot != path_size - 1))
	{
		rightmost_dot = path_size - 1;
	}

	/* Remove all consecutive dots at the end */
	while (rightmost_dot != name_start && path[rightmost_dot - 1] == '.')
	{
		--rightmost_dot;
	}

	length = rightmost_dot - name_start;
	size = length + 1;

	/* Return required size */
	if (name == NULL || size > name_size)
	{
		return size;
	}

	if (length > 0)
	{
		memcpy(name, path + name_start, length);
	}

	name[length] = '\0';

	return size;
}

size_t portability_path_get_name_canonical(const char *const path, const size_t path_size, char *const name, const size_t name_size)
{
	size_t name_start, leftmost_dot, length, size;

	if (path == NULL)
	{
		if (name == NULL || name_size == 0)
		{
			return 0;
		}

		name[0] = '\0';

		return 1;
	}

	/* Find rightmost path separator */
	name_start = portability_path_basename_offset(path, path_size);

	/* Find leftmost dot */
	leftmost_dot = name_start;

	while (leftmost_dot < path_size && path[leftmost_dot] != '.')
	{
		++leftmost_dot;
	}

	/* No dots found, use whole name */
	if (leftmost_dot == path_size)
	{
		--leftmost_dot;
	}

	/* Name starts with dot, use the following dot instead (if it exists) */
	if (leftmost_dot == name_start)
	{
		size_t next_dot = leftmost_dot + 1;

		while (next_dot < path_size && path[next_dot] != '.')
		{
			++next_dot;
		}

		if (next_dot < path_size)
		{
			leftmost_dot = next_dot;
		}
	}

	if (leftmost_dot < name_start || leftmost_dot > path_size)
	{
		leftmost_dot = name_start;
	}

	length = leftmost_dot - name_start;
	size = length + 1;

	/* Return required size */
	if (name == NULL || size > name_size)
	{
		return size;
	}

	if (length > 0)
	{
		memcpy(name, path + name_start, length);
	}

	name[length] = '\0';

	return size;
}

size_t portability_path_get_fullname(const char *path, size_t path_size, char *name, size_t name_size)
{
	if (path == NULL || name == NULL || name_size == 0)
	{
		return 0;
	}

	size_t i, count;

	for (i = 0, count = 0; path[i] != '\0' && i < path_size && count < name_size - 1; ++i)
	{
		name[count++] = path[i];

		if (PORTABILITY_PATH_SEPARATOR(path[i]))
		{
			count = 0;
		}
	}

	name[count] = '\0';

	return count + 1;
}

size_t portability_path_get_extension(const char *path, size_t path_size, char *extension, size_t extension_size)
{
	if (path == NULL)
	{
		return 0;
	}

	size_t i;
	size_t start = SIZE_MAX;

	for (i = 0; path[i] != '\0' && i < path_size; ++i)
	{
		if (PORTABILITY_PATH_SEPARATOR(path[i]))
		{
			start = SIZE_MAX;
		}
		else if (path[i] == '.')
		{
			start = i + 1;
		}
	}

	if (start == SIZE_MAX)
	{
		start = i;
	}

	size_t ext_length = i - start;
	size_t required_size = ext_length + 1;

	if (extension == NULL || extension_size == 0)
	{
		return required_size;
	}

	if (extension_size < required_size)
	{
		return required_size;
	}

	for (i = 0; i < ext_length; ++i)
	{
		extension[i] = path[start + i];
	}

	extension[ext_length] = '\0';

	return required_size;
}

size_t portability_path_get_module_name(const char *path, size_t path_size, const char *extension, size_t extension_size, char *name, size_t name_size)
{
	if (path == NULL || extension == NULL || name == NULL)
	{
		return 0;
	}

	if (path_size < extension_size)
	{
		return portability_path_get_fullname(path, path_size, name, name_size);
	}

	size_t i, j;

	for (i = extension_size - 1, j = path_size - 1; i > 0 && j > 0; --i, --j)
	{
		if (extension[i] != path[j])
		{
			return portability_path_get_fullname(path, path_size, name, name_size);
		}
	}

	return portability_path_get_name(path, path_size, name, name_size);
}

size_t portability_path_get_directory(const char *path, size_t path_size, char *directory, size_t directory_size)
{
	if (path == NULL || directory == NULL || directory_size == 0)
	{
		return 0;
	}

	size_t i, last, size = path_size < directory_size ? path_size : directory_size;

	for (i = 0, last = 0; path[i] != '\0' && i < size; ++i)
	{
		directory[i] = path[i];

		if (PORTABILITY_PATH_SEPARATOR(path[i]))
		{
			last = i + 1;
		}
	}

	if (last >= directory_size)
	{
		last = directory_size - 1;
	}

	directory[last] = '\0';

	return last + 1;
}

size_t portability_path_get_directory_inplace(char *path, size_t size)
{
	if (path == NULL || size == 0)
	{
		return 0;
	}

	size_t i, last;

	for (i = 0, last = 0; i < size && path[i] != '\0'; ++i)
	{
		if (PORTABILITY_PATH_SEPARATOR(path[i]))
		{
			last = i + 1;
		}
	}

	if (last >= size)
	{
		last = size - 1;
	}

	path[last] = '\0';

	return last + 1;
}

size_t portability_path_get_relative(const char *base, size_t base_size, const char *path, size_t path_size, char *relative, size_t relative_size)
{
	if (base == NULL || path == NULL || relative == NULL || relative_size == 0)
	{
		return 0;
	}

	size_t i, length = 0, size = base_size < path_size ? base_size : path_size;

	for (i = 0; i < size && base[i] == path[i] && base[i] != '\0'; ++i)
		;

	if (i < path_size && PORTABILITY_PATH_SEPARATOR(path[i]))
	{
		++i;
	}

	for (; length < relative_size - 1 && i < path_size && path[i] != '\0'; ++i)
	{
		relative[length++] = path[i];
	}

	relative[length] = '\0';

	return length + 1;
}

int portability_path_is_subpath(const char *parent, size_t parent_size, const char *child, size_t child_size)
{
	size_t parent_length;

	if (parent == NULL || child == NULL || parent_size == 0 || child_size == 0)
	{
		return 1;
	}

	if (parent_size > child_size)
	{
		return 1;
	}

	parent_length = parent_size - 1;

	if (strncmp(parent, child, parent_length) != 0)
	{
		return 1;
	}

	if (child_size == parent_size || PORTABILITY_PATH_SEPARATOR(child[parent_length]))
	{
		return 0;
	}

	return 1;
}

int portability_path_is_absolute(const char *path, size_t size)
{
	if (path == NULL)
	{
		return 1;
	}

#if defined(WIN32) || defined(_WIN32)
	if (size < 3)
	{
		return 1;
	}

	return !(((path[0] >= 'A' && path[0] <= 'Z') || (path[0] >= 'a' && path[0] <= 'z')) &&
			 (path[1] == ':') &&
			 (PORTABILITY_PATH_SEPARATOR(path[2])));
#elif defined(unix) || defined(__unix__) || defined(__unix) || \
	defined(linux) || defined(__linux__) || defined(__linux) || defined(__gnu_linux) || \
	defined(__CYGWIN__) || defined(__CYGWIN32__) || \
	(defined(__APPLE__) && defined(__MACH__)) || defined(__MACOSX__) || \
	defined(__HAIKU__) || defined(__BEOS__)

	if (size < 1)
	{
		return 1;
	}

	return !(PORTABILITY_PATH_SEPARATOR(path[0]));
#else
	#error "Unknown loader path separator"
#endif
}

int portability_path_is_relative(const char *path, size_t size)
{
	if (path == NULL)
	{
		return 1;
	}

#if defined(WIN32) || defined(_WIN32)
	if (size < 3)
	{
		return 0;
	}

	return (((path[0] >= 'A' && path[0] <= 'Z') || (path[0] >= 'a' && path[0] <= 'z')) &&
			(path[1] == ':') &&
			(PORTABILITY_PATH_SEPARATOR(path[2])));
#elif defined(unix) || defined(__unix__) || defined(__unix) || \
	defined(linux) || defined(__linux__) || defined(__linux) || defined(__gnu_linux) || \
	defined(__CYGWIN__) || defined(__CYGWIN32__) || \
	(defined(__APPLE__) && defined(__MACH__)) || defined(__MACOSX__) || \
	defined(__HAIKU__) || defined(__BEOS__)

	if (size < 1)
	{
		return 1;
	}

	return PORTABILITY_PATH_SEPARATOR(path[0]);
#else
	#error "Unknown loader path separator"
#endif
}

size_t portability_path_join(const char *left_path, size_t left_path_size, const char *right_path, size_t right_path_size, char *join_path, size_t join_size)
{
	if (left_path == NULL || right_path == NULL || join_path == NULL)
	{
		return 0;
	}

	size_t size = 0;

	if (left_path_size > 1)
	{
		size_t trailing_size = PORTABILITY_PATH_SEPARATOR(left_path[left_path_size - 2]) + PORTABILITY_PATH_SEPARATOR(right_path[0]);

		size += left_path_size - trailing_size;

		if (size > join_size)
		{
			size = join_size;
		}

		memcpy(join_path, left_path, size);

		if (trailing_size == 0)
		{
			join_path[size - 1] = PORTABILITY_PATH_SEPARATOR_C;
		}
	}

	if (right_path_size > 1)
	{
		if (size + right_path_size > join_size)
		{
			right_path_size = join_size - size;
		}

		memcpy(&join_path[size], right_path, right_path_size);

		size += right_path_size;
	}
	else
	{
		if (size + 1 > join_size)
		{
			join_path[size - 1] = '\0';
		}
		else
		{
			join_path[size++] = '\0';
		}
	}

	return size;
}

size_t portability_path_canonical(const char *path, size_t path_size, char *canonical, size_t canonical_size)
{
	if (path == NULL || canonical == NULL || canonical_size == 0)
	{
		return 0;
	}

	size_t iterator, size = 0;
	int separator_found = 1;
	char separator = PORTABILITY_PATH_SEPARATOR_C; /* Use current platform style as default */

	/* Standarize the separators */
	for (iterator = 0; iterator < path_size; ++iterator)
	{
		if (PORTABILITY_PATH_SEPARATOR(path[iterator]))
		{
			separator_found = 0;
			separator = path[iterator];
			break;
		}
	}

	/* Remove first dots */
	for (iterator = 0; iterator < path_size && path[iterator] == '.' && size < canonical_size; ++iterator)
	{
		size_t next_first = iterator + 1;
		size_t next_second = iterator + 2;

		if (next_first < path_size && PORTABILITY_PATH_SEPARATOR(path[next_first]))
		{
			++iterator;
			size = 0;
		}
		else if (next_second < path_size && path[next_first] == '.' && PORTABILITY_PATH_SEPARATOR(path[next_second]))
		{
			iterator += 2;
			size = 0;
		}
		else
		{
			canonical[size++] = path[iterator];
		}
	}

	/* Canonicalize the path */
	for (/* void */; iterator < path_size && size < canonical_size; ++iterator)
	{
		if (path[iterator] == '.' && (iterator == 0 || PORTABILITY_PATH_SEPARATOR(path[iterator - 1])))
		{
			size_t next = iterator + 1;
			size_t after = iterator + 2;

			if (next < path_size && path[next] == '.' &&
				(after >= path_size || PORTABILITY_PATH_SEPARATOR(path[after]) || path[after] == '\0'))
			{
				if (size > 2)
				{
					size -= 2;

					while (size > 0 && !PORTABILITY_PATH_SEPARATOR(canonical[size]))
					{
						--size;
					}
				}
				else
				{
					size = 0;
				}

				if (after < path_size && PORTABILITY_PATH_SEPARATOR(path[after]))
				{
					if ((size > 0 && PORTABILITY_PATH_SEPARATOR(canonical[size])) ||
						(size == 0 && path_size > 0 && PORTABILITY_PATH_SEPARATOR(path[0])))
					{
						canonical[size++] = separator;
					}

					iterator = after;
					continue;
				}

				if (size == 0 && path_size > 0 && PORTABILITY_PATH_SEPARATOR(path[0]))
				{
					canonical[size++] = separator;
				}

				break;
			}
			else if (next < path_size && PORTABILITY_PATH_SEPARATOR(path[next]))
			{
				iterator = next;
				continue;
			}
			else if (next >= path_size || path[next] == '\0')
			{
				if (size > 1)
				{
					--size;
				}

				break;
			}
		}

		/* Store the correct separator */
		canonical[size++] = PORTABILITY_PATH_SEPARATOR(path[iterator]) && separator_found == 0 ? separator : path[iterator];
	}

	/* Guarantee NUL termination */
	if (size == 0)
	{
		canonical[size++] = '\0';
	}
	else if (canonical[size - 1] != '\0')
	{
		if (size < canonical_size)
		{
			canonical[size++] = '\0';
		}
		else
		{
			canonical[canonical_size - 1] = '\0';
		}
	}

	return size;
}

int portability_path_separator_normalize_inplace(char *path, size_t size)
{
	size_t iterator;
	char separator = 0;

	if (path == NULL)
	{
		return 1;
	}

	for (iterator = 0; iterator < size && path[iterator] != '\0'; ++iterator)
	{
		if (PORTABILITY_PATH_SEPARATOR_ALL(path[iterator]))
		{
			if (separator == 0)
			{
				separator = PORTABILITY_PATH_SEPARATOR_C; /* Use current platform style as default */
			}

			path[iterator] = separator;
		}
	}

	return 0;
}

int portability_path_compare(const char *left_path, const char *right_path)
{
	if (left_path == NULL || right_path == NULL)
	{
		return 1;
	}

	size_t left_length = strlen(left_path);
	size_t right_length = strlen(right_path);

	if (left_length == 0 || right_length == 0)
	{
		return 1;
	}

	if (PORTABILITY_PATH_SEPARATOR(left_path[left_length - 1]))
	{
		--left_length;
	}

	if (PORTABILITY_PATH_SEPARATOR(right_path[right_length - 1]))
	{
		--right_length;
	}

	if (left_length != right_length)
	{
		return 1;
	}

	return (strncmp(left_path, right_path, left_length) != 0);
}

int portability_path_is_pattern(const char *path, size_t size)
{
	if (path == NULL || size == 0)
	{
		return 1;
	}

	size_t i;

	for (i = 0; i < size && path[i] != '\0'; ++i)
	{
		if (path[i] == '*' || path[i] == '?')
		{
			return 0;
		}
	}

	return 1;
}

int portability_path_exists(const char *path)
{
	if (path == NULL)
	{
		return 1;
	}

#if defined(WIN32) || defined(_WIN32) || \
	defined(__CYGWIN__) || defined(__CYGWIN32__) || \
	defined(__MINGW32__) || defined(__MINGW64__)

	if (GetFileAttributesA(path) == INVALID_FILE_ATTRIBUTES)
	{
		return 1;
	}

	return 0;
#else
	struct stat buffer;

	if (stat(path, &buffer) != 0)
	{
		return 1;
	}

	return 0;
#endif
}

char *portability_path_resolve(const char *path, char *resolved)
{
	if (path == NULL)
	{
		return NULL;
	}

#if defined(_WIN32)
	return _fullpath(resolved, path, MAX_PATH);
#else
	return realpath(path, resolved);
#endif
}

int portability_path_file_exists(const char *path)
{
	char resolved_path[PORTABILITY_PATH_SIZE];

	if (path == NULL)
	{
		return 1;
	}

	if (portability_path_resolve(path, resolved_path) == NULL)
	{
		return 1;
	}

#if defined(WIN32) || defined(_WIN32) || \
	defined(__CYGWIN__) || defined(__CYGWIN32__) || \
	defined(__MINGW32__) || defined(__MINGW64__)
	{
		DWORD attrs = GetFileAttributesA(resolved_path);

		if (attrs == INVALID_FILE_ATTRIBUTES)
		{
			return 1;
		}

		if (attrs & FILE_ATTRIBUTE_DIRECTORY)
		{
			return 1;
		}

		return 0;
	}
#else
	{
		struct stat buffer;

		if (stat(resolved_path, &buffer) != 0)
		{
			return 1;
		}

		if (!S_ISREG(buffer.st_mode))
		{
			return 1;
		}

		return 0;
	}
#endif
}
