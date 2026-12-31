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

#include <metacall/metacall.h>
#include <metacall/metacall_loaders.h>
#include <metacall/metacall_value.h>

#include <atomic>

std::atomic<int> success_callbacks{};

class metacall_node_future_test : public testing::Test
{
public:
};

TEST_F(metacall_node_future_test, DefaultConstructor)
{
	metacall_print_info();

	ASSERT_EQ((int)0, (int)metacall_initialize());

/* NodeJS */
#if defined(OPTION_BUILD_LOADERS_NODE)
	{
		const char buffer[] =
			"async function future() {\n"
			"\treturn 41;\n"
			"}\n"
			"function is_promise(p) {\n"
			"\treturn p instanceof Promise;\n"
			"}\n"
			"async function plus_one(p) {\n"
			"\treturn (await p) + 1;\n"
			"}\n"
			"module.exports = { future, is_promise, plus_one };\n";

		EXPECT_EQ((int)0, (int)metacall_load_from_memory("node", buffer, sizeof(buffer), NULL));

		/* Get a future from NodeJS and pass it back as an argument, it must be converted into a promise */
		metacall_value_t *future = metacall("future");

		EXPECT_NE((void *)NULL, (void *)future);

		EXPECT_EQ((enum metacall_value_id)metacall_value_id(future), (enum metacall_value_id)METACALL_FUTURE);

		metacall_value_t *args[] = {
			future
		};

		metacall_value_t *ret = metacallv("is_promise", args);

		EXPECT_NE((void *)NULL, (void *)ret);

		ASSERT_EQ((enum metacall_value_id)metacall_value_id(ret), (enum metacall_value_id)METACALL_BOOL);

		EXPECT_EQ((int)1, (int)metacall_value_to_bool(ret));

		metacall_value_destroy(ret);

		/* Await the promise inside NodeJS */
		ret = metacall_await(
			"plus_one",
			args,
			[](metacall_value_t *result, void *) -> metacall_value_t * {
				EXPECT_NE((void *)NULL, (void *)result);

				EXPECT_EQ((enum metacall_value_id)metacall_value_id(result), (enum metacall_value_id)METACALL_DOUBLE);

				EXPECT_EQ((double)42.0, (double)metacall_value_to_double(result));

				++success_callbacks;

				return NULL;
			},
			[](metacall_value_t *, void *) -> metacall_value_t * {
				int this_should_never_be_executed = 0;

				EXPECT_EQ((int)1, (int)this_should_never_be_executed);

				return NULL;
			},
			NULL);

		EXPECT_NE((void *)NULL, (void *)ret);

		EXPECT_EQ((enum metacall_value_id)metacall_value_id(ret), (enum metacall_value_id)METACALL_FUTURE);

		metacall_value_destroy(ret);

		metacall_value_destroy(future);
	}
#endif /* OPTION_BUILD_LOADERS_NODE */

	metacall_destroy();

/* NodeJS */
#if defined(OPTION_BUILD_LOADERS_NODE)
	{
		/* The promise must be resolved once */
		EXPECT_EQ((int)success_callbacks, (int)1);
	}
#endif /* OPTION_BUILD_LOADERS_NODE */
}
