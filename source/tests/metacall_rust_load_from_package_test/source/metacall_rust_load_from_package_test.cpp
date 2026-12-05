/*
 *	Loader Library by Parra Studios
 *	A plugin for loading rust code at run-time into a process.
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

#include <gtest/gtest.h>

#include <metacall/metacall.h>

class metacall_rust_load_from_mem_test : public testing::Test
{
protected:
};

TEST_F(metacall_rust_load_from_mem_test, DefaultConstructor)
{
	const char *rs_script = "libbasic.rlib";

	ASSERT_EQ((int)0, (int)metacall_initialize());

	EXPECT_EQ((int)0, (int)metacall_load_from_package("rs", rs_script, NULL));
	// Test: Load from package

	{
		metacall_value_t *array_args[] = {
			metacall_value_create_array(NULL, 3)
		};

		metacall_value_t **array_value = metacall_value_to_array(array_args[0]);

		array_value[0] = metacall_value_create_int(3);
		array_value[1] = metacall_value_create_int(5);
		array_value[2] = metacall_value_create_int(7);

		metacall_value_t *ret = metacallv_s("add_vec2", array_args, 1);
		EXPECT_EQ((int)15, (int)metacall_value_to_int(ret));
		// metacall_value_t *ret = metacallv_s("add_vec", array_args, 1);
		// EXPECT_EQ((int)15, (int)metacall_value_to_int(ret));
		metacall_value_destroy(array_args[0]);
		metacall_value_destroy(ret);
	}
	{
		metacall_value_t *array_args[] = {
			metacall_value_create_array(NULL, 3)
		};

		metacall_value_t **array_value = metacall_value_to_array(array_args[0]);

		array_value[0] = metacall_value_create_float(3.0);
		array_value[1] = metacall_value_create_float(5.0);
		array_value[2] = metacall_value_create_float(7.0);

		metacall_value_t *ret = metacallv_s("add_float_vec", array_args, 1);
		EXPECT_EQ((float)15.0, (float)metacall_value_to_float(ret));
		metacall_value_destroy(array_args[0]);
		metacall_value_destroy(ret);
	}

	{
		metacall_value_t *ret = metacall("add", 5, 10);
		EXPECT_EQ((int)15, (int)metacall_value_to_int(ret));
		metacall_value_destroy(ret);
	}

	{
		metacall_value_t *ret = metacall("run");
		EXPECT_EQ((void *)NULL, (void *)metacall_value_to_null(ret));
		metacall_value_destroy(ret);
	}

	{
		metacall_value_t *ret = metacall("add_float", 5.0, 10.0);
		EXPECT_EQ((float)15.0, (float)metacall_value_to_float(ret));
		metacall_value_destroy(ret);
	}

	// {
	// 	metacall_value_t *ret = metacall("string_len", "Test String");
	// 	EXPECT_EQ((long)11, (long)metacall_value_to_long(ret));
	// 	ret = metacall("new_string", 123);
	// 	EXPECT_STREQ(metacall_value_to_string(ret), "get number 123");
	// 	metacall_value_destroy(ret);
	// }

	{
		// test if we can return vec
		metacall_value_t *ret_vec = metacall("return_vec");
		metacall_value_t *array_args[] = {
			ret_vec
		};
		metacall_value_t *ret = metacallv_s("add_vec2", array_args, 1);
		EXPECT_EQ((int)15, (int)metacall_value_to_int(ret));
		metacall_value_destroy(ret_vec);
		metacall_value_destroy(ret);
	}

	{
		metacall_value_t *args[] = {
			metacall_value_create_map(NULL, 2)
		};

		metacall_value_t **map_value = metacall_value_to_map(args[0]);

		map_value[0] = metacall_value_create_array(NULL, 2);
		metacall_value_t **tuple0 = metacall_value_to_array(map_value[0]);
		static const int key0 = 3;
		tuple0[0] = metacall_value_create_int(key0);
		tuple0[1] = metacall_value_create_float(5.0);

		map_value[1] = metacall_value_create_array(NULL, 2);
		metacall_value_t **tuple1 = metacall_value_to_array(map_value[1]);
		static const int key1 = 5;
		tuple1[0] = metacall_value_create_int(key1);
		tuple1[1] = metacall_value_create_float(10.0);

		metacall_value_t *ret = metacallv_s("add_map", args, 1);
		EXPECT_EQ((float)15.0, (float)metacall_value_to_float(ret));
		metacall_value_destroy(args[0]);
		metacall_value_destroy(ret);
	}

	{
		// test if we can return map
		metacall_value_t *ret = metacall("return_map");
		metacall_value_t **map_value2 = metacall_value_to_map(ret);
		metacall_value_t **tuple0 = metacall_value_to_array(map_value2[0]);
		EXPECT_EQ((int)metacall_value_to_int(tuple0[0]), (int)metacall_value_to_float(tuple0[1]));
		metacall_value_t **tuple1 = metacall_value_to_array(map_value2[1]);
		EXPECT_EQ((int)metacall_value_to_int(tuple1[0]), (int)metacall_value_to_float(tuple1[1]));
		metacall_value_t **tuple2 = metacall_value_to_array(map_value2[2]);
		EXPECT_EQ((int)metacall_value_to_int(tuple2[0]), (int)metacall_value_to_float(tuple2[1]));
		metacall_value_destroy(ret);
	}

	/* Print inspect information */
	{
		size_t size = 0;

		metacall_allocator_std_t std_ctx = { &std::malloc, &std::realloc, &std::free };

		void *allocator = metacall_allocator_create(METACALL_ALLOCATOR_STD, (void *)&std_ctx);

		char *inspect_str = metacall_inspect(&size, allocator);

		EXPECT_NE((char *)NULL, (char *)inspect_str);

		EXPECT_GT((size_t)size, (size_t)0);

		std::cout << inspect_str << std::endl;

		metacall_allocator_free(allocator, inspect_str);

		metacall_allocator_destroy(allocator);
	}

	metacall_destroy();
}

/* Only the first lib prefix is removed from the name of the package, liblibrary is the crate library */
TEST_F(metacall_rust_load_from_mem_test, LibPrefix)
{
	const char *rs_script = "liblibrary.rlib";

	ASSERT_EQ((int)0, (int)metacall_initialize());

	EXPECT_EQ((int)0, (int)metacall_load_from_package("rs", rs_script, NULL));

	metacall_value_t *ret = metacallv_s("library_value", metacall_null_args, 0);
	ASSERT_NE((metacall_value_t *)NULL, (metacall_value_t *)ret);
	EXPECT_EQ((enum metacall_value_id)METACALL_INT, (enum metacall_value_id)metacall_value_id(ret));
	EXPECT_EQ((int)7, (int)metacall_value_to_int(ret));
	metacall_value_destroy(ret);

	metacall_destroy();
}
