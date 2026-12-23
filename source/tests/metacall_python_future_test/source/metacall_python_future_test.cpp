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

class metacall_python_future_test : public testing::Test
{
public:
};

TEST_F(metacall_python_future_test, DefaultConstructor)
{
	metacall_print_info();

	ASSERT_EQ((int)0, (int)metacall_initialize());

/* Python */
#if defined(OPTION_BUILD_LOADERS_PY)
	{
		const char buffer[] =
			"async def answer():\n"
			"\treturn 41\n";

		EXPECT_EQ((int)0, (int)metacall_load_from_memory("py", buffer, sizeof(buffer), NULL));

		/* The future returned by the await is a python future, resolved with the value returned by the coroutine */
		metacall_value_t *future = metacall_await(
			"answer",
			metacall_null_args,
			[](metacall_value_t *result, void *) -> metacall_value_t * {
				EXPECT_NE((void *)NULL, (void *)result);

				EXPECT_EQ((enum metacall_value_id)metacall_value_id(result), (enum metacall_value_id)METACALL_LONG);

				EXPECT_EQ((long)41L, (long)metacall_value_to_long(result));

				++success_callbacks;

				return NULL;
			},
			[](metacall_value_t *, void *) -> metacall_value_t * {
				int this_should_never_be_executed = 0;

				EXPECT_EQ((int)1, (int)this_should_never_be_executed);

				return NULL;
			},
			NULL);

		ASSERT_NE((void *)NULL, (void *)future);

		ASSERT_EQ((enum metacall_value_id)metacall_value_id(future), (enum metacall_value_id)METACALL_FUTURE);

		/* Await the python future from C */
		metacall_value_t *ret = metacall_await_future(
			metacall_value_to_future(future),
			[](metacall_value_t *result, void *) -> metacall_value_t * {
				EXPECT_NE((void *)NULL, (void *)result);

				EXPECT_EQ((enum metacall_value_id)metacall_value_id(result), (enum metacall_value_id)METACALL_LONG);

				EXPECT_EQ((long)41L, (long)metacall_value_to_long(result));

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
#endif /* OPTION_BUILD_LOADERS_PY */

	metacall_destroy();

/* Python */
#if defined(OPTION_BUILD_LOADERS_PY)
	{
		/* Both the await of the function and the await of the future must be resolved */
		EXPECT_EQ((int)success_callbacks, (int)2);
	}
#endif /* OPTION_BUILD_LOADERS_PY */
}
