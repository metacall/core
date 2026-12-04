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

class metacall_node_async_multiple_test : public testing::Test
{
public:
};

TEST_F(metacall_node_async_multiple_test, DefaultConstructor)
{
	const size_t iteration_size = 1000;

	struct async_context
	{
		int value;
	} ctx = {
		234
	};

	metacall_print_info();

	ASSERT_EQ((int)0, (int)metacall_initialize());

/* NodeJS */
#if defined(OPTION_BUILD_LOADERS_NODE)
	{
		const char buffer[] =
			"const util = require('util');\n"
			"const delay = ms => new Promise(resolve => setTimeout(resolve, ms))\n"
			"async function f(x) {\n"
			"\tawait delay(2000);\n"
			"\treturn new Promise(r => console.log(`Promise f executed: ${util.inspect(r)} -> ${x}`) || r(x));\n"
			"}\n"
			"async function g(x) {\n"
			"\tawait delay(2000);\n"
			"\treturn new Promise((_, r) => console.log(`Promise g executed: ${util.inspect(r)} -> ${x}`) || r(x));\n"
			"}\n"
			"async function h() {\n"
			"\tawait delay(2000);\n"
			"\treturn new Promise((resolve) => resolve(34));\n"
			"}\n"
			"module.exports = { f, g, h };\n";

		EXPECT_EQ((int)0, (int)metacall_load_from_memory("node", buffer, sizeof(buffer), NULL));

		for (size_t i = 0; i < iteration_size; ++i)
		{
			metacall_value_t *args[] = {
				metacall_value_create_double(10.0)
			};

			/* Test resolve */
			metacall_value_t *future = metacall_await(
				"f", args, [](metacall_value_t *result, void *data) -> metacall_value_t * {
				EXPECT_NE((void *) NULL, (void *) result);

				EXPECT_EQ((enum metacall_value_id) metacall_value_id(result), (enum metacall_value_id) METACALL_DOUBLE);

				EXPECT_EQ((double) 10.0, (double) metacall_value_to_double(result));

				EXPECT_NE((void *) NULL, (void *) data);

				struct async_context * ctx = static_cast<struct async_context *>(data);

				EXPECT_EQ((int) 234, (int) ctx->value);

				printf("Resolve C Callback\n");

				return metacall_value_create_double(15.0); }, [](metacall_value_t *, void *) -> metacall_value_t * {
				int this_should_never_be_executed = 0;

				EXPECT_EQ((int) 1, (int) this_should_never_be_executed);

				printf("Reject C Callback\n");

				return NULL; }, static_cast<void *>(&ctx));

			EXPECT_NE((void *)NULL, (void *)future);

			EXPECT_EQ((enum metacall_value_id)metacall_value_id(future), (enum metacall_value_id)METACALL_FUTURE);

			metacall_value_destroy(future);

			/* Test reject */
			future = metacall_await(
				"g", args, [](metacall_value_t *, void *) -> metacall_value_t * {
				int this_should_never_be_executed = 0;

				EXPECT_EQ((int) 1, (int) this_should_never_be_executed);

				printf("Resolve C Callback\n");

				return NULL; }, [](metacall_value_t *result, void *data) -> metacall_value_t * {
				EXPECT_NE((void *) NULL, (void *) result);

				EXPECT_EQ((enum metacall_value_id) metacall_value_id(result), (enum metacall_value_id) METACALL_DOUBLE);

				EXPECT_EQ((double) 10.0, (double) metacall_value_to_double(result));

				EXPECT_NE((void *) NULL, (void *) data);

				struct async_context * ctx = static_cast<struct async_context *>(data);

				EXPECT_EQ((int) 234, (int) ctx->value);

				printf("Reject C Callback\n");

				++success_callbacks;

				return metacall_value_create_double(15.0); }, static_cast<void *>(&ctx));

			EXPECT_NE((void *)NULL, (void *)future);

			EXPECT_EQ((enum metacall_value_id)metacall_value_id(future), (enum metacall_value_id)METACALL_FUTURE);

			metacall_value_destroy(future);

			metacall_value_destroy(args[0]);

			/* Test future */
			future = metacall("h");

			EXPECT_NE((void *)NULL, (void *)future);

			EXPECT_EQ((enum metacall_value_id)metacall_value_id(future), (enum metacall_value_id)METACALL_FUTURE);

			metacall_value_t *ret = metacall_await_future(
				metacall_value_to_future(future), [](metacall_value_t *result, void *) -> metacall_value_t * {
				EXPECT_NE((void *) NULL, (void *) result);

				EXPECT_EQ((enum metacall_value_id) metacall_value_id(result), (enum metacall_value_id) METACALL_DOUBLE);

				EXPECT_EQ((double) 34.0, (double) metacall_value_to_double(result));

				++success_callbacks;

				return metacall_value_create_double(155.0); }, [](metacall_value_t *, void *) -> metacall_value_t * {
				int this_should_never_be_executed = 0;

				EXPECT_EQ((int) 1, (int) this_should_never_be_executed);

				return NULL; }, NULL);

			metacall_value_destroy(future);

			EXPECT_NE((void *)NULL, (void *)ret);

			EXPECT_EQ((enum metacall_value_id)metacall_value_id(ret), (enum metacall_value_id)METACALL_FUTURE);

			metacall_value_t *last = metacall_await_future(
				metacall_value_to_future(ret), [](metacall_value_t *result, void *) -> metacall_value_t * {
				EXPECT_NE((void *) NULL, (void *) result);

				EXPECT_EQ((enum metacall_value_id) metacall_value_id(result), (enum metacall_value_id) METACALL_DOUBLE);

				EXPECT_EQ((double) 155.0, (double) metacall_value_to_double(result));

				++success_callbacks;

				return NULL; }, [](metacall_value_t *, void *) -> metacall_value_t * {
				int this_should_never_be_executed = 0;

				EXPECT_EQ((int) 1, (int) this_should_never_be_executed);

				return NULL; }, NULL);

			metacall_value_destroy(last);

			metacall_value_destroy(ret);
		}
	}
#endif /* OPTION_BUILD_LOADERS_NODE */

	metacall_destroy();

/* NodeJS */
#if defined(OPTION_BUILD_LOADERS_NODE)
	{
		/* Total amount of successful callbacks must be 3 */
		EXPECT_EQ((int)success_callbacks, (int)(3 * iteration_size));
	}
#endif /* OPTION_BUILD_LOADERS_NODE */
}
