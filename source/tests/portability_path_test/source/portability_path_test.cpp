/*
 *	Loader Library by Parra Studios
 *	Copyright (C) 2016 - 2026 Vicente Eduardo Ferrer Garcia <vic798@gmail.com>
 *
 *	A library for loading executable code at run-time into a process.
 *
 */

#include <gtest/gtest.h>

#include <portability/portability_path.h>

#include <cstdlib>
#include <cstring>

#define NAME_SIZE ((size_t)PORTABILITY_PATH_SIZE / 2)
#define PATH_SIZE ((size_t)PORTABILITY_PATH_SIZE)

typedef char string_name[NAME_SIZE];
typedef char string_path[PATH_SIZE];

class portability_path_test : public testing::Test
{
public:
};

TEST_F(portability_path_test, portability_path_test_path_get_module_name)
{
	static const char base[] = "/a/b/c/asd.txt";
	static const char result[] = "asd";
	static const char extension[] = "txt";

	string_name name;

	size_t size = portability_path_get_module_name(base, sizeof(base), extension, sizeof(extension), name, NAME_SIZE);

	EXPECT_STREQ(name, result);
	EXPECT_EQ((size_t)size, (size_t)sizeof(result));
	EXPECT_EQ((char)'\0', (char)result[size - 1]);
}

TEST_F(portability_path_test, portability_path_test_path_get_module_name_without_extension)
{
	static const char base[] = "/a/b/c/asd";
	static const char result[] = "asd";
	static const char extension[] = "txt";

	string_name name;

	size_t size = portability_path_get_module_name(base, sizeof(base), extension, sizeof(extension), name, NAME_SIZE);

	EXPECT_STREQ(name, result);
	EXPECT_EQ((size_t)size, (size_t)sizeof(result));
	EXPECT_EQ((char)'\0', (char)result[size - 1]);
}

TEST_F(portability_path_test, portability_path_test_path_get_module_name_with_random_extension)
{
	static const char base[] = "/a/b/c/asd.etc.asd";
	static const char result[] = "asd.etc.asd";
	static const char extension[] = "txt";

	string_name name;

	size_t size = portability_path_get_module_name(base, sizeof(base), extension, sizeof(extension), name, NAME_SIZE);

	EXPECT_STREQ(name, result);
	EXPECT_EQ((size_t)size, (size_t)sizeof(result));
	EXPECT_EQ((char)'\0', (char)result[size - 1]);
}

TEST_F(portability_path_test, portability_path_test_path_get_name_null)
{
	static const char result[] = "";

	string_name name;

	size_t size = portability_path_get_name(NULL, 0, name, NAME_SIZE);

	EXPECT_STREQ(name, result);
	EXPECT_EQ((size_t)size, (size_t)sizeof(result));
	EXPECT_EQ((char)'\0', (char)result[size - 1]);
}

TEST_F(portability_path_test, portability_path_test_path_get_name_empty)
{
	static const char base[] = "";
	static const char result[] = "";

	string_name name;

	size_t size = portability_path_get_name(base, sizeof(base), name, NAME_SIZE);

	EXPECT_STREQ(name, result);
	EXPECT_EQ((size_t)size, (size_t)sizeof(result));
	EXPECT_EQ((char)'\0', (char)result[size - 1]);
}

TEST_F(portability_path_test, portability_path_test_path_get_name)
{
	static const char base[] = "/a/b/c/asd.txt";
	static const char result[] = "asd";

	string_name name;

	size_t size = portability_path_get_name(base, sizeof(base), name, NAME_SIZE);

	EXPECT_STREQ(name, result);
	EXPECT_EQ((size_t)size, (size_t)sizeof(result));
	EXPECT_EQ((char)'\0', (char)result[size - 1]);
}

TEST_F(portability_path_test, portability_path_test_path_get_name_end_dot)
{
	static const char base[] = "/a/b/c/asd.";
	static const char result[] = "asd";

	string_name name;

	size_t size = portability_path_get_name(base, sizeof(base), name, NAME_SIZE);

	EXPECT_STREQ(name, result);
	EXPECT_EQ((size_t)size, (size_t)sizeof(result));
	EXPECT_EQ((char)'\0', (char)result[size - 1]);
}

TEST_F(portability_path_test, portability_path_test_path_get_name_without_dot)
{
	static const char base[] = "/a/b/c/asd";
	static const char result[] = "asd";

	string_name name;

	size_t size = portability_path_get_name(base, sizeof(base), name, NAME_SIZE);

	EXPECT_STREQ(name, result);
	EXPECT_EQ((size_t)size, (size_t)sizeof(result));
	EXPECT_EQ((char)'\0', (char)result[size - 1]);
}

TEST_F(portability_path_test, portability_path_test_path_get_name_dot_in_path)
{
	static const char base[] = "/a/b.c/d/asd";
	static const char result[] = "asd";

	string_name name;

	size_t size = portability_path_get_name(base, sizeof(base), name, NAME_SIZE);

	EXPECT_STREQ(name, result);
	EXPECT_EQ((size_t)size, (size_t)sizeof(result));
	EXPECT_EQ((char)'\0', (char)result[size - 1]);
}

TEST_F(portability_path_test, portability_path_test_path_get_name_dot_in_path_and_name)
{
	static const char base[] = "/a/b.c/d/asd.txt";
	static const char result[] = "asd";

	string_name name;

	size_t size = portability_path_get_name(base, sizeof(base), name, NAME_SIZE);

	EXPECT_STREQ(name, result);
	EXPECT_EQ((size_t)size, (size_t)sizeof(result));
	EXPECT_EQ((char)'\0', (char)result[size - 1]);
}

TEST_F(portability_path_test, portability_path_test_path_get_name_only_separator_dot)
{
	static const char base[] = "/.";
	static const char result[] = "";

	string_name name;

	size_t size = portability_path_get_name(base, sizeof(base), name, NAME_SIZE);

	EXPECT_STREQ(name, result);
	EXPECT_EQ((size_t)size, (size_t)sizeof(result));
	EXPECT_EQ((char)'\0', (char)result[size - 1]);
}

TEST_F(portability_path_test, portability_path_test_path_get_name_only_dot)
{
	static const char base[] = "/a/b/c/.";
	static const char result[] = "";

	string_name name;

	size_t size = portability_path_get_name(base, sizeof(base), name, NAME_SIZE);

	EXPECT_STREQ(name, result);
	EXPECT_EQ((size_t)size, (size_t)sizeof(result));
	EXPECT_EQ((char)'\0', (char)result[size - 1]);
}

TEST_F(portability_path_test, portability_path_test_path_get_name_two_dots)
{
	static const char base[] = "/a/b/c/..";
	static const char result[] = "";

	string_name name;

	size_t size = portability_path_get_name(base, sizeof(base), name, NAME_SIZE);

	EXPECT_STREQ(name, result);
	EXPECT_EQ((size_t)size, (size_t)sizeof(result));
	EXPECT_EQ((char)'\0', (char)result[size - 1]);
}

TEST_F(portability_path_test, portability_path_test_path_get_name_three_dots)
{
	static const char base[] = "/a/b/c/...";
	static const char result[] = "";

	string_name name;

	size_t size = portability_path_get_name(base, sizeof(base), name, NAME_SIZE);

	EXPECT_STREQ(name, result);
	EXPECT_EQ((size_t)size, (size_t)sizeof(result));
	EXPECT_EQ((char)'\0', (char)result[size - 1]);
}

TEST_F(portability_path_test, portability_path_test_path_get_name_only_extension)
{
	static const char base[] = "/a/b/c/.asd";
	static const char result[] = ".asd";

	string_name name;

	size_t size = portability_path_get_name(base, sizeof(base), name, NAME_SIZE);

	EXPECT_STREQ(name, result);
	EXPECT_EQ((size_t)size, (size_t)sizeof(result));
	EXPECT_EQ((char)'\0', (char)result[size - 1]);
}

TEST_F(portability_path_test, portability_path_test_path_get_name_double_extension)
{
	static const char base[] = "/a/b/c/.asd.yes";
	static const char result[] = ".asd";

	string_name name;

	size_t size = portability_path_get_name(base, sizeof(base), name, NAME_SIZE);

	EXPECT_STREQ(name, result);
	EXPECT_EQ((size_t)size, (size_t)sizeof(result));
	EXPECT_EQ((char)'\0', (char)result[size - 1]);
}

TEST_F(portability_path_test, portability_path_test_path_get_name_triple_extension)
{
	static const char base[] = "/a/b/c/.asd.yes.no";
	static const char result[] = ".asd.yes";

	string_name name;

	size_t size = portability_path_get_name(base, sizeof(base), name, NAME_SIZE);

	EXPECT_STREQ(name, result);
	EXPECT_EQ((size_t)size, (size_t)sizeof(result));
	EXPECT_EQ((char)'\0', (char)result[size - 1]);
}

TEST_F(portability_path_test, portability_path_test_path_get_name_nullchar)
{
	static const char base[] = "/home/yeet/.nvm/versions/node/v18.20.3/bin/node";
	static const char result[] = "node";

	string_name name;

	size_t size = portability_path_get_name(base, sizeof(base), name, NAME_SIZE);

	EXPECT_STREQ(name, result);
	EXPECT_EQ((size_t)size, (size_t)sizeof(result));
	EXPECT_EQ((char)'\0', (char)result[size - 1]);
}

TEST_F(portability_path_test, portability_path_test_get_path_of_path)
{
	static const char base[] = "/a/b/c/";
	static const char result[] = "/a/b/c/";

	string_path path;

	size_t size = portability_path_get_directory(base, sizeof(base), path, PATH_SIZE);

	EXPECT_STREQ(path, result);
	EXPECT_EQ((size_t)size, (size_t)sizeof(result));
	EXPECT_EQ((char)'\0', (char)result[size - 1]);
}

TEST_F(portability_path_test, portability_path_test_get_path_of_filepath)
{
	static const char base[] = "/a/b/c/asd";
	static const char result[] = "/a/b/c/";

	string_path path;

	size_t size = portability_path_get_directory(base, sizeof(base), path, PATH_SIZE);

	EXPECT_STREQ(path, result);
	EXPECT_EQ((size_t)size, (size_t)sizeof(result));
	EXPECT_EQ((char)'\0', (char)result[size - 1]);
}

TEST_F(portability_path_test, portability_path_test_get_fullname_exact_buffer)
{
	static const char base[] = "/usr/lib/libfoo.so";

	char name[16];

	memset(name, 'x', sizeof(name));

	/* 16 bytes filled with 'x', but only 9 are passed as size (libfoo.so is 9 chars):
	*
	*          0  1  2  3  4  5  6  7  8    9  10 ...
	* before:  l  i  b  f  o  o  .  s  o  | \0 x  ...   <- \0 written out of bounds
	* after:   l  i  b  f  o  o  .  s  \0 | x  x  ...   <- truncated, name[9] untouched
	*/
	size_t size = portability_path_get_fullname(base, sizeof(base), name, 9);

	EXPECT_STREQ(name, "libfoo.s");
	EXPECT_EQ((size_t)size, (size_t)9);
	EXPECT_EQ((char)'x', (char)name[9]);
}

TEST_F(portability_path_test, portability_path_test_get_path_of_path_exact_buffer)
{
	static const char base[] = "/usr/lib/";

	char path[16];

	memset(path, 'x', sizeof(path));

	/* 16 bytes filled with 'x', but only 9 are passed as size (/usr/lib/ is 9 chars):
	*
	*          0  1  2  3  4  5  6  7  8    9  10 ...
	* before:  /  u  s  r  /  l  i  b  /  | \0 x  ...   <- \0 written out of bounds
	* after:   /  u  s  r  /  l  i  b  \0 | x  x  ...   <- truncated, path[9] untouched
	*/
	size_t size = portability_path_get_directory(base, sizeof(base), path, 9);

	EXPECT_STREQ(path, "/usr/lib");
	EXPECT_EQ((size_t)size, (size_t)9);
	EXPECT_EQ((char)'x', (char)path[9]);
}

TEST_F(portability_path_test, portability_path_test_get_relative)
{
	static const char base[] = "/a/b/c/";
	static const char path[] = "/a/b/c/abc";
	static const char result[] = "abc";

	string_path relative;

	size_t size = portability_path_get_relative(base, sizeof(base), path, sizeof(path), relative, PATH_SIZE);

	EXPECT_STREQ(relative, result);
	EXPECT_EQ((size_t)size, (size_t)sizeof(result));
	EXPECT_EQ((char)'\0', (char)result[size - 1]);
}

TEST_F(portability_path_test, portability_path_test_get_relative_fail)
{
	static const char base[] = "/this/is/not/shared/with/path";
	static const char path[] = "/a/b/c/abc";
	static const char result[] = "a/b/c/abc";

	string_path relative;

	size_t size = portability_path_get_relative(base, sizeof(base), path, sizeof(path), relative, PATH_SIZE);

	EXPECT_STREQ(relative, result);
	EXPECT_EQ((size_t)size, (size_t)sizeof(result));
	EXPECT_EQ((char)'\0', (char)result[size - 1]);
}

TEST_F(portability_path_test, portability_path_test_get_relative_exact_fit)
{
	static const char base[] = "/one/two/";
	static const char path[] = "/one/two/abc";
	char relative[4];

	size_t size = portability_path_get_relative(base, sizeof(base), path, sizeof(path), relative, sizeof(relative));

	EXPECT_STREQ(relative, "abc");
	EXPECT_EQ((size_t)size, (size_t)4);
}

TEST_F(portability_path_test, portability_path_test_join_none_slash)
{
	static const char left[] = "/a/b/c";
	static const char right[] = "e/f/g/";
	static const char result[] = "/a/b/c/e/f/g/";

	string_path join;

	size_t size = portability_path_join(left, sizeof(left), right, sizeof(right), join, PATH_SIZE);

	EXPECT_STREQ(join, result);
	EXPECT_EQ((size_t)size, (size_t)sizeof(result));
	EXPECT_EQ((char)'\0', (char)result[size - 1]);
}

TEST_F(portability_path_test, portability_path_test_join_left_slash)
{
	static const char left[] = "/a/b/c/";
	static const char right[] = "e/f/g/";
	static const char result[] = "/a/b/c/e/f/g/";

	string_path join;

	size_t size = portability_path_join(left, sizeof(left), right, sizeof(right), join, PATH_SIZE);

	EXPECT_STREQ(join, result);
	EXPECT_EQ((size_t)size, (size_t)sizeof(result));
	EXPECT_EQ((char)'\0', (char)result[size - 1]);
}

TEST_F(portability_path_test, portability_path_test_join_right_slash)
{
	static const char left[] = "/a/b/c";
	static const char right[] = "/e/f/g/";
	static const char result[] = "/a/b/c/e/f/g/";

	string_path join;

	size_t size = portability_path_join(left, sizeof(left), right, sizeof(right), join, PATH_SIZE);

	EXPECT_STREQ(join, result);
	EXPECT_EQ((size_t)size, (size_t)sizeof(result));
	EXPECT_EQ((char)'\0', (char)result[size - 1]);
}

TEST_F(portability_path_test, portability_path_test_join_both_slash)
{
	static const char left[] = "/a/b/c/";
	static const char right[] = "/e/f/g/";
	static const char result[] = "/a/b/c/e/f/g/";

	string_path join;

	size_t size = portability_path_join(left, sizeof(left), right, sizeof(right), join, PATH_SIZE);

	EXPECT_STREQ(join, result);
	EXPECT_EQ((size_t)size, (size_t)sizeof(result));
	EXPECT_EQ((char)'\0', (char)result[size - 1]);
}

TEST_F(portability_path_test, portability_path_test_join_left_empty)
{
	static const char left[] = "";
	static const char right[] = "/e/f/g/";
	static const char result[] = "/e/f/g/";

	string_path join;

	size_t size = portability_path_join(left, sizeof(left), right, sizeof(right), join, PATH_SIZE);

	EXPECT_STREQ(join, result);
	EXPECT_EQ((size_t)size, (size_t)sizeof(result));
	EXPECT_EQ((char)'\0', (char)result[size - 1]);
}

TEST_F(portability_path_test, portability_path_test_join_right_empty)
{
	static const char left[] = "/a/b/c/";
	static const char right[] = "";
	static const char result[] = "/a/b/c/";

	string_path join;

	size_t size = portability_path_join(left, sizeof(left), right, sizeof(right), join, PATH_SIZE);

	EXPECT_STREQ(join, result);
	EXPECT_EQ((size_t)size, (size_t)sizeof(result));
	EXPECT_EQ((char)'\0', (char)result[size - 1]);
}

TEST_F(portability_path_test, portability_path_test_join_right_empty_non_slash)
{
	static const char left[] = "/a/b/c";
	static const char right[] = "";
	static const char result[] = "/a/b/c/";

	string_path join;

	size_t size = portability_path_join(left, sizeof(left), right, sizeof(right), join, PATH_SIZE);

	EXPECT_STREQ(join, result);
	EXPECT_EQ((size_t)size, (size_t)sizeof(result));
	EXPECT_EQ((char)'\0', (char)result[size - 1]);
}

TEST_F(portability_path_test, portability_path_test_join_both_empty)
{
	static const char left[] = "";
	static const char right[] = "";
	static const char result[] = "";

	string_path join;

	size_t size = portability_path_join(left, sizeof(left), right, sizeof(right), join, PATH_SIZE);

	EXPECT_STREQ(join, result);
	EXPECT_EQ((size_t)size, (size_t)sizeof(result));
	EXPECT_EQ((char)'\0', (char)result[size - 1]);
}

TEST_F(portability_path_test, portability_path_test_canonical_begin_dot)
{
	static const char path[] = "./a/b/c";
	static const char result[] = "a/b/c";

	string_path canonical;

	size_t size = portability_path_canonical(path, sizeof(path), canonical, PATH_SIZE);

	EXPECT_STREQ(canonical, result);
	EXPECT_EQ((size_t)size, (size_t)sizeof(result));
	EXPECT_EQ((char)'\0', (char)result[size - 1]);
}

TEST_F(portability_path_test, portability_path_test_canonical_begin_double_dot)
{
	static const char path[] = "../a/b/c";
	static const char result[] = "a/b/c";

	string_path canonical;

	size_t size = portability_path_canonical(path, sizeof(path), canonical, PATH_SIZE);

	EXPECT_STREQ(canonical, result);
	EXPECT_EQ((size_t)size, (size_t)sizeof(result));
	EXPECT_EQ((char)'\0', (char)result[size - 1]);
}

TEST_F(portability_path_test, portability_path_test_canonical_begin_many_dot)
{
	static const char path[] = "./././././a/b/c";
	static const char result[] = "a/b/c";

	string_path canonical;

	size_t size = portability_path_canonical(path, sizeof(path), canonical, PATH_SIZE);

	EXPECT_STREQ(canonical, result);
	EXPECT_EQ((size_t)size, (size_t)sizeof(result));
	EXPECT_EQ((char)'\0', (char)result[size - 1]);
}

TEST_F(portability_path_test, portability_path_test_canonical_begin_many_double_dot)
{
	static const char path[] = "../../../../../a/b/c";
	static const char result[] = "a/b/c";

	string_path canonical;

	size_t size = portability_path_canonical(path, sizeof(path), canonical, PATH_SIZE);

	EXPECT_STREQ(canonical, result);
	EXPECT_EQ((size_t)size, (size_t)sizeof(result));
	EXPECT_EQ((char)'\0', (char)result[size - 1]);
}

TEST_F(portability_path_test, portability_path_test_canonical_begin_dot_non_slash)
{
	static const char path[] = ".a/b/c";
	static const char result[] = ".a/b/c";

	string_path canonical;

	size_t size = portability_path_canonical(path, sizeof(path), canonical, PATH_SIZE);

	EXPECT_STREQ(canonical, result);
	EXPECT_EQ((size_t)size, (size_t)sizeof(result));
	EXPECT_EQ((char)'\0', (char)result[size - 1]);
}

TEST_F(portability_path_test, portability_path_test_canonical_begin_many_dot_non_slash)
{
	static const char path[] = "..a/b/c";
	static const char result[] = "..a/b/c";

	string_path canonical;

	size_t size = portability_path_canonical(path, sizeof(path), canonical, PATH_SIZE);

	EXPECT_STREQ(canonical, result);
	EXPECT_EQ((size_t)size, (size_t)sizeof(result));
	EXPECT_EQ((char)'\0', (char)result[size - 1]);
}

TEST_F(portability_path_test, portability_path_test_canonical_begin_invalid)
{
	static const char path[] = "..././.../...../a/b/c";
	static const char result[] = "a/b/c";

	string_path canonical;

	size_t size = portability_path_canonical(path, sizeof(path), canonical, PATH_SIZE);

	EXPECT_STREQ(canonical, result);
	EXPECT_EQ((size_t)size, (size_t)sizeof(result));
	EXPECT_EQ((char)'\0', (char)result[size - 1]);
}

TEST_F(portability_path_test, portability_path_test_canonical_middle_double_dot)
{
	static const char path[] = "../a/b/../c";
	static const char result[] = "a/c";

	string_path canonical;

	size_t size = portability_path_canonical(path, sizeof(path), canonical, PATH_SIZE);

	EXPECT_STREQ(canonical, result);
	EXPECT_EQ((size_t)size, (size_t)sizeof(result));
	EXPECT_EQ((char)'\0', (char)result[size - 1]);
}

TEST_F(portability_path_test, portability_path_test_canonical_middle_double_dot_all)
{
	static const char path[] = "../a/b/../../c";
	static const char result[] = "c";

	string_path canonical;

	size_t size = portability_path_canonical(path, sizeof(path), canonical, PATH_SIZE);

	EXPECT_STREQ(canonical, result);
	EXPECT_EQ((size_t)size, (size_t)sizeof(result));
	EXPECT_EQ((char)'\0', (char)result[size - 1]);
}

TEST_F(portability_path_test, portability_path_test_canonical_middle_double_dot_break)
{
	static const char path[] = "../a/b/../../../c";
	static const char result[] = "c";

	string_path canonical;

	size_t size = portability_path_canonical(path, sizeof(path), canonical, PATH_SIZE);

	EXPECT_STREQ(canonical, result);
	EXPECT_EQ((size_t)size, (size_t)sizeof(result));
	EXPECT_EQ((char)'\0', (char)result[size - 1]);
}

TEST_F(portability_path_test, portability_path_test_canonical_middle_dot)
{
	static const char path[] = "../a/./././b/./././c";
	static const char result[] = "a/b/c";

	string_path canonical;

	size_t size = portability_path_canonical(path, sizeof(path), canonical, PATH_SIZE);

	EXPECT_STREQ(canonical, result);
	EXPECT_EQ((size_t)size, (size_t)sizeof(result));
	EXPECT_EQ((char)'\0', (char)result[size - 1]);
}

TEST_F(portability_path_test, portability_path_test_canonical_middle_mixed_dot)
{
	static const char path[] = "../a/./././../b/././.././../c";
	static const char result[] = "c";

	string_path canonical;

	size_t size = portability_path_canonical(path, sizeof(path), canonical, PATH_SIZE);

	EXPECT_STREQ(canonical, result);
	EXPECT_EQ((size_t)size, (size_t)sizeof(result));
	EXPECT_EQ((char)'\0', (char)result[size - 1]);
}

TEST_F(portability_path_test, portability_path_test_canonical_end_dot)
{
	static const char path[] = "../a/./././../b/././.././../c/.";
	static const char result[] = "c";

	string_path canonical;

	size_t size = portability_path_canonical(path, sizeof(path), canonical, PATH_SIZE);

	EXPECT_STREQ(canonical, result);
	EXPECT_EQ((size_t)size, (size_t)sizeof(result));
	EXPECT_EQ((char)'\0', (char)result[size - 1]);
}

TEST_F(portability_path_test, portability_path_test_canonical_end_double_dot)
{
	static const char path[] = "../a/./././b/././../c/..";
	static const char result[] = "a";

	string_path canonical;

	size_t size = portability_path_canonical(path, sizeof(path), canonical, PATH_SIZE);

	EXPECT_STREQ(canonical, result);
	EXPECT_EQ((size_t)size, (size_t)sizeof(result));
	EXPECT_EQ((char)'\0', (char)result[size - 1]);
}

TEST_F(portability_path_test, portability_path_test_canonical_end_mixed_dot)
{
	static const char path[] = "../a/b/c/.././../.";
	static const char result[] = "a";

	string_path canonical;

	size_t size = portability_path_canonical(path, sizeof(path), canonical, PATH_SIZE);

	EXPECT_STREQ(canonical, result);
	EXPECT_EQ((size_t)size, (size_t)sizeof(result));
	EXPECT_EQ((char)'\0', (char)result[size - 1]);
}

TEST_F(portability_path_test, portability_path_test_canonical_absolute_end_mixed_dot)
{
	static const char path[] = "/a/b/c/../../../.";
	static const char result[] = "/";

	string_path canonical;

	size_t size = portability_path_canonical(path, sizeof(path), canonical, PATH_SIZE);

	EXPECT_STREQ(canonical, result);
	EXPECT_EQ((size_t)size, (size_t)sizeof(result));
	EXPECT_EQ((char)'\0', (char)result[size - 1]);
}

TEST_F(portability_path_test, portability_path_test_canonical_absolute_end_dot)
{
	static const char path[] = "/.";
	static const char result[] = "/";

	string_path canonical;

	size_t size = portability_path_canonical(path, sizeof(path), canonical, PATH_SIZE);

	EXPECT_STREQ(canonical, result);
	EXPECT_EQ((size_t)size, (size_t)sizeof(result));
	EXPECT_EQ((char)'\0', (char)result[size - 1]);
}

TEST_F(portability_path_test, portability_path_test_canonical_relative_begin_end_dot)
{
	static const char path[] = "./.";
	static const char result[] = ".";

	string_path canonical;

	size_t size = portability_path_canonical(path, sizeof(path), canonical, PATH_SIZE);

	EXPECT_STREQ(canonical, result);
	EXPECT_EQ((size_t)size, (size_t)sizeof(result));
	EXPECT_EQ((char)'\0', (char)result[size - 1]);
}

TEST_F(portability_path_test, portability_path_test_canonical_absolute_end_many_dot)
{
	static const char path[] = "/./././";
	static const char result[] = "/";

	string_path canonical;

	size_t size = portability_path_canonical(path, sizeof(path), canonical, PATH_SIZE);

	EXPECT_STREQ(canonical, result);
	EXPECT_EQ((size_t)size, (size_t)sizeof(result));
	EXPECT_EQ((char)'\0', (char)result[size - 1]);
}

TEST_F(portability_path_test, portability_path_test_canonical_double_dot_in_filename)
{
	static const char path[] = "/dir/file..py";
	static const char result[] = "/dir/file..py";

	string_path canonical;

	size_t size = portability_path_canonical(path, sizeof(path), canonical, PATH_SIZE);

	EXPECT_STREQ(canonical, result);
	EXPECT_EQ((size_t)size, (size_t)sizeof(result));
	ASSERT_GT((size_t)size, (size_t)0);
	ASSERT_LE((size_t)size, PATH_SIZE);
	EXPECT_EQ((char)'\0', (char)canonical[size - 1]);
}

TEST_F(portability_path_test, portability_path_test_canonical_relative_end_double_dot)
{
	static const char src[] = "a/..";
	static const char result[] = "";
	char *path = (char *)malloc(sizeof(src));
	ASSERT_NE(path, nullptr);
	memcpy(path, src, sizeof(src));

	string_path canonical;

	memset(canonical, 'X', sizeof(canonical));

	size_t size = portability_path_canonical(path, sizeof(src), canonical, PATH_SIZE);

	free(path);

	EXPECT_STREQ(canonical, result);
	EXPECT_EQ((size_t)size, (size_t)sizeof(result));
	ASSERT_GT((size_t)size, (size_t)0);
	ASSERT_LE((size_t)size, PATH_SIZE);
	EXPECT_EQ((char)'\0', (char)canonical[size - 1]);
}

TEST_F(portability_path_test, portability_path_test_compare_root_equal)
{
	static const char left[] = "/";
	static const char right[] = "/";

	EXPECT_EQ((int)0, (int)portability_path_compare(left, right));
}

TEST_F(portability_path_test, portability_path_test_compare_equal)
{
	static const char left[] = "/a/b/c";
	static const char right[] = "/a/b/c";

	EXPECT_EQ((int)0, (int)portability_path_compare(left, right));
}

TEST_F(portability_path_test, portability_path_test_compare_equal_trailing_slash_inverted)
{
	static const char left[] = "/a/b/c/";
	static const char right[] = "/a/b/c";

	EXPECT_EQ((int)0, (int)portability_path_compare(left, right));
}

TEST_F(portability_path_test, portability_path_test_compare_equal_trailing_slash)
{
	static const char left[] = "/a/b/c";
	static const char right[] = "/a/b/c/";

	EXPECT_EQ((int)0, (int)portability_path_compare(left, right));
}

TEST_F(portability_path_test, portability_path_test_compare_root_empty)
{
	static const char left[] = "/";
	static const char right[] = "";

	EXPECT_EQ((int)1, (int)portability_path_compare(left, right));
}

TEST_F(portability_path_test, portability_path_test_compare_root_file)
{
	static const char left[] = "/a";
	static const char right[] = "/";

	EXPECT_EQ((int)1, (int)portability_path_compare(left, right));
}

TEST_F(portability_path_test, portability_path_test_fullname)
{
	static const char exe_path[] = "/usr/bin/qemu-riscv64";
	char exe_name[PORTABILITY_PATH_SIZE];
	size_t exe_name_size = portability_path_get_fullname(exe_path, sizeof(exe_path), exe_name, PORTABILITY_PATH_SIZE);

	EXPECT_NE((int)0, (int)exe_name_size);

	EXPECT_STREQ(exe_name, "qemu-riscv64");
}

TEST_F(portability_path_test, portability_path_test_is_subpath_exact)
{
	static const char parent[] = "/a/b";
	static const char child[] = "/a/b";
	EXPECT_EQ(0, portability_path_is_subpath(parent, sizeof(parent), child, sizeof(child)));
}

TEST_F(portability_path_test, portability_path_test_is_subpath_child_longer)
{
	static const char parent[] = "/a/b";
	static const char child[] = "/a/b/c";

	// Verify that a valid child path is correctly identified as a subpath of the parent
	EXPECT_EQ(0, portability_path_is_subpath(parent, sizeof(parent), child, sizeof(child)));
}

TEST_F(portability_path_test, portability_path_test_is_subpath_parent_longer)
{
	static const char parent[] = "/a/b/c";
	static const char child[] = "/a/b";

	// Ensure that a parent path is not incorrectly identified as a subpath of a shorter child
	EXPECT_EQ(1, portability_path_is_subpath(parent, sizeof(parent), child, sizeof(child)));
}

TEST_F(portability_path_test, portability_path_test_is_subpath_out_of_bounds_read)
{
	static const char parent[] = "/a/b/c";
	char child[4] = { '/', 'a', '/', 'b' };

	// Test that subpath checking handles non-null-terminated buffers safely without reading out of bounds
	EXPECT_EQ(1, portability_path_is_subpath(parent, sizeof(parent), child, sizeof(child)));
}

TEST_F(portability_path_test, portability_path_test_is_subpath_different)
{
	static const char parent[] = "/a/b";
	static const char child[] = "/x/y";
	EXPECT_EQ(1, portability_path_is_subpath(parent, sizeof(parent), child, sizeof(child)));
}

TEST_F(portability_path_test, portability_path_test_is_subpath_null)
{
	static const char path[] = "/a/b";

	EXPECT_EQ(1, portability_path_is_subpath(NULL, 0, NULL, 0));
	EXPECT_EQ(1, portability_path_is_subpath(path, sizeof(path), NULL, 0));
	EXPECT_EQ(1, portability_path_is_subpath(NULL, 0, path, sizeof(path)));
}

TEST_F(portability_path_test, portability_path_test_is_subpath_partial_name)
{
	static const char parent[] = "/a/bc";
	static const char child[] = "/a/b";

	EXPECT_EQ(1, portability_path_is_subpath(parent, 5, child, 4));
}

TEST_F(portability_path_test, portability_path_test_is_subpath_strncmp_fires)
{
	static const char parent[] = "/a/a";
	static const char child[] = "/a/b";

	EXPECT_EQ(1, portability_path_is_subpath(parent, sizeof(parent), child, sizeof(child)));
}

TEST_F(portability_path_test, portability_path_test_is_subpath_separator_boundary)
{
	static const char parent[] = "/a/b";
	static const char child[] = "/a/b/c";

	EXPECT_EQ(0, portability_path_is_subpath(parent, sizeof(parent), child, sizeof(child)));
}

TEST_F(portability_path_test, portability_path_test_is_subpath_partial_name_fallthrough)
{
	static const char parent[] = "/a/b";
	static const char child[] = "/a/bc";

	EXPECT_EQ(1, portability_path_is_subpath(parent, sizeof(parent), child, sizeof(child)));
}

TEST_F(portability_path_test, portability_path_test_is_subpath_partial_name_parent_fallthrough)
{
	static const char parent[] = "/a/bc";
	static const char child[] = "/a/b";

	EXPECT_EQ(1, portability_path_is_subpath(parent, sizeof(parent), child, sizeof(child)));
}

TEST_F(portability_path_test, portability_path_test_get_directory_inplace_null)
{
	size_t size = portability_path_get_directory_inplace(NULL, NAME_SIZE);

	EXPECT_EQ((size_t)size, (size_t)0);
}

TEST_F(portability_path_test, portability_path_test_get_directory_inplace_zero_size)
{
	char path[1] = { 'a' };

	size_t size = portability_path_get_directory_inplace(path, 0);

	// The function should return 0 when size is 0 and leave buffer untouched
	EXPECT_EQ((size_t)size, (size_t)0);
	EXPECT_EQ((char)'a', path[0]);
}

TEST_F(portability_path_test, portability_path_test_get_directory_inplace_undersized)
{
	char path[3] = { '/', 'a', '/' };

	size_t size = portability_path_get_directory_inplace(path, sizeof(path));

	// Verify the null terminator is safely capped within bounds
	EXPECT_EQ((size_t)size, (size_t)3);
	EXPECT_EQ((char)'\0', path[2]);
}

TEST_F(portability_path_test, portability_path_test_separator_normalize_inplace_basic)
{
	char path[] = "C:\\a\\b";
	static const char expected[] = "C:/a/b";

	EXPECT_EQ(0, portability_path_separator_normalize_inplace(path, sizeof(path)));
	EXPECT_STREQ(expected, path);
}

TEST_F(portability_path_test, portability_path_test_separator_normalize_inplace_mixed)
{
	char path[] = "\\a/b\\c/";
	static const char expected[] = "/a/b/c/";

	EXPECT_EQ(0, portability_path_separator_normalize_inplace(path, sizeof(path)));
	EXPECT_STREQ(expected, path);
}

TEST_F(portability_path_test, portability_path_test_separator_normalize_inplace_null)
{
	EXPECT_EQ(1, portability_path_separator_normalize_inplace(NULL, 10));
}
