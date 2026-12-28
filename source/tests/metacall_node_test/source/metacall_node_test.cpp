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

#include <gtest/gtest.h>

#include <cstring>

#include <metacall/metacall.h>
#include <metacall/metacall_loaders.h>
#include <metacall/metacall_value.h>

class metacall_node_test : public testing::Test
{
public:
};

TEST_F(metacall_node_test, DefaultConstructor)
{
	metacall_print_info();

	ASSERT_EQ((int)0, (int)metacall_initialize());

/* NodeJS */
#if defined(OPTION_BUILD_LOADERS_NODE)
	{
		const char *node_scripts[] = {
			"nod.js"
		};

		const enum metacall_value_id hello_boy_double_ids[] = {
			METACALL_DOUBLE, METACALL_DOUBLE
		};

		metacall_value_t *ret = NULL;

		EXPECT_EQ((int)0, (int)metacall_load_from_file("node", node_scripts, sizeof(node_scripts) / sizeof(node_scripts[0]), NULL));

		ret = metacallt("hello_boy", hello_boy_double_ids, 3.0, 4.0);

		EXPECT_NE((void *)NULL, (void *)ret);

		EXPECT_EQ((double)metacall_value_to_double(ret), (double)7.0);

		metacall_value_destroy(ret);

		// Test execution path
		EXPECT_EQ((int)0, (int)metacall_execution_path("node", METACALL_NODE_TEST_EXECUTION_PATH));

		const char *node_execution_path_scripts[] = {
			"inline.js"
		};

		EXPECT_EQ((int)0, (int)metacall_load_from_file("node", node_execution_path_scripts, sizeof(node_execution_path_scripts) / sizeof(node_execution_path_scripts[0]), NULL));

		EXPECT_NE((void *)NULL, (void *)metacall_function("inline"));

		// Test load from memory + map type
		const char buffer[] = {
			"module.exports = { test_map: (m) => m.a + m.b };"
		};

		EXPECT_EQ((int)0, (int)metacall_load_from_memory("node", buffer, sizeof(buffer), NULL));

		EXPECT_NE((void *)NULL, (void *)metacall_function("test_map"));

		metacall_value_t *args[] = {
			metacall_value_create_map(NULL, 2)
		};

		metacall_value_t **map_value = metacall_value_to_map(args[0]);

		map_value[0] = metacall_value_create_array(NULL, 2);

		metacall_value_t **tupla0 = metacall_value_to_array(map_value[0]);

		static const char key0[] = "a";

		tupla0[0] = metacall_value_create_string(key0, sizeof(key0) - 1);
		tupla0[1] = metacall_value_create_double(5.0);

		map_value[1] = metacall_value_create_array(NULL, 2);

		metacall_value_t **tupla1 = metacall_value_to_array(map_value[1]);

		static const char key1[] = "b";

		tupla1[0] = metacall_value_create_string(key1, sizeof(key1) - 1);
		tupla1[1] = metacall_value_create_double(7.0);

		ret = metacallv_s("test_map", args, 1);

		EXPECT_NE((void *)NULL, (void *)ret);
		EXPECT_EQ((double)12.0, (double)metacall_value_to_double(ret));

		metacall_value_destroy(ret);
		metacall_value_destroy(args[0]);

		// Test load from memory + destructured map type
		const char buffer_destructured[] = {
			"module.exports = { test_destructured: ({ a, b }) => a + b };"
		};

		EXPECT_EQ((int)0, (int)metacall_load_from_memory("node", buffer_destructured, sizeof(buffer_destructured), NULL));

		metacall_function_t *test_destructured_func = metacall_function("test_destructured");

		EXPECT_NE((void *)NULL, test_destructured_func);

		enum metacall_value_id param_id = METACALL_INVALID;

		EXPECT_EQ((int)0, (int)metacall_function_parameter_type(test_destructured_func, 0, &param_id));
		EXPECT_EQ((enum metacall_value_id)METACALL_MAP, param_id);

		metacall_value_t *destructured_args[] = {
			metacall_value_create_map(NULL, 2)
		};

		metacall_value_t **destructured_map_value = metacall_value_to_map(destructured_args[0]);

		destructured_map_value[0] = metacall_value_create_array(NULL, 2);
		destructured_map_value[1] = metacall_value_create_array(NULL, 2);

		metacall_value_t **destructured_pair_a = metacall_value_to_array(destructured_map_value[0]);
		metacall_value_t **destructured_pair_b = metacall_value_to_array(destructured_map_value[1]);

		destructured_pair_a[0] = metacall_value_create_string("a", 1);
		destructured_pair_a[1] = metacall_value_create_double(4.0);

		destructured_pair_b[0] = metacall_value_create_string("b", 1);
		destructured_pair_b[1] = metacall_value_create_double(6.0);

		ret = metacallv("test_destructured", destructured_args);

		EXPECT_NE((void *)NULL, (void *)ret);

		EXPECT_EQ((double)10.0, (double)metacall_value_to_double(ret));

		metacall_value_destroy(ret);
		metacall_value_destroy(destructured_args[0]);

		// Test load from memory + destructured array type
		const char buffer_destructured_array[] = {
			"module.exports = { test_destructured_array: ([ a, b ]) => a + b };"
		};

		EXPECT_EQ((int)0, (int)metacall_load_from_memory("node", buffer_destructured_array, sizeof(buffer_destructured_array), NULL));

		metacall_function_t *test_destructured_array_func = metacall_function("test_destructured_array");

		EXPECT_NE((void *)NULL, test_destructured_array_func);

		enum metacall_value_id param_array_id = METACALL_INVALID;

		EXPECT_EQ((int)0, (int)metacall_function_parameter_type(test_destructured_array_func, 0, &param_array_id));
		EXPECT_EQ((enum metacall_value_id)METACALL_ARRAY, param_array_id);

		metacall_value_t *destructured_array_args[] = {
			metacall_value_create_array(NULL, 2)
		};

		metacall_value_t **destructured_array_value = metacall_value_to_array(destructured_array_args[0]);

		destructured_array_value[0] = metacall_value_create_double(3.0);
		destructured_array_value[1] = metacall_value_create_double(4.0);

		ret = metacallv("test_destructured_array", destructured_array_args);

		EXPECT_NE((void *)NULL, (void *)ret);

		EXPECT_EQ((double)7.0, (double)metacall_value_to_double(ret));

		metacall_value_destroy(ret);
		metacall_value_destroy(destructured_array_args[0]);

		const char *node_module_scripts[] = {
			"path"
		};

		metacall_handle_t *handle = NULL;

		EXPECT_EQ((int)0, (int)metacall_load_from_file("node", node_module_scripts, sizeof(node_module_scripts) / sizeof(node_module_scripts[0]), &handle));

		EXPECT_NE((void *)NULL, (void *)handle);

		static const char identity_script[] = "module.exports = { identity: x => x }";
		metacall_handle_t *identity_handle = NULL;
		ASSERT_EQ((int)0, (int)metacall_load_from_memory("node", identity_script, sizeof(identity_script), &identity_handle));

		const unsigned char bytes[] = { 0x41, 0x00, 0x80, 0xFF };
		for (size_t size : { sizeof(bytes), size_t(0) })
		{
			metacall_value_t *buffer_args[] = { metacall_value_create_buffer(bytes, size) };
			ASSERT_NE((void *)NULL, (void *)buffer_args[0]);

			metacall_value_t *buffer_ret = metacallhv(identity_handle, "identity", buffer_args);
			metacall_value_destroy(buffer_args[0]);

			ASSERT_NE((void *)NULL, (void *)buffer_ret);
			EXPECT_EQ((enum metacall_value_id)METACALL_BUFFER, (enum metacall_value_id)metacall_value_id(buffer_ret));
			EXPECT_EQ(size, metacall_value_size(buffer_ret));
			if (size != 0)
			{
				EXPECT_EQ((int)0, (int)std::memcmp(bytes, metacall_value_to_buffer(buffer_ret), size));
			}

			metacall_value_destroy(buffer_ret);
		}
	}
#endif /* OPTION_BUILD_LOADERS_NODE */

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
