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

class metacall_rpc_test : public testing::Test
{
public:
};

TEST_F(metacall_rpc_test, DefaultConstructor)
{
	metacall_print_info();

	ASSERT_EQ((int)0, (int)metacall_initialize());

/* RPC */
#if defined(OPTION_BUILD_LOADERS_RPC)
	{
		const char *rpc_scripts[] = {
			"remote.json"
		};

		metacall_handle_t *handle = NULL;

		ASSERT_EQ((int)0, (int)metacall_load_from_file("rpc", rpc_scripts, sizeof(rpc_scripts) / sizeof(rpc_scripts[0]), &handle));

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

		const enum metacall_value_id divide_ids[] = {
			METACALL_FLOAT, METACALL_FLOAT
		};

		metacall_value_t *ret = metacallht_s(handle, "divide", divide_ids, 2, 50.0f, 10.0f);

		EXPECT_NE((void *)NULL, (void *)ret);

		EXPECT_EQ((enum metacall_value_id)METACALL_DOUBLE, (enum metacall_value_id)metacall_value_id(ret));

		EXPECT_EQ((double)metacall_value_to_double(ret), (double)5.0);

		metacall_value_destroy(ret);

		EXPECT_EQ((int)0, (int)metacall_clear(handle));

		static const char buffer[] =
			"{\n"
			"	\"urls\": [\n"
			"		\"http://localhost:6094/viferga/example/v1\"\n"
			"	],\n"
			"	\"timeout\": 1000,\n"
			"	\"retry\": 10\n"
			"}\n";

		metacall_handle_t *memory_handle = NULL;

		ASSERT_EQ((int)0, (int)metacall_load_from_memory("rpc", buffer, sizeof(buffer), &memory_handle));
		ASSERT_NE(memory_handle, nullptr);
	}
#endif /* OPTION_BUILD_LOADERS_RPC */

	metacall_destroy();
}

#include <atomic>
#include <chrono>
#include <thread>
#include <vector>

static std::atomic<int> g_resolved(0);
static std::atomic<int> g_rejected(0);
static std::atomic<int> g_mismatches(0);
static double g_last_result = -1;

struct call_context
{
	int call_id;
	double expected;
};

static bool wait_for_count(std::atomic<int> &counter, int target, int timeout_ms)
{
	int waited = 0;

	while (counter.load() < target && waited < timeout_ms)
	{
		std::this_thread::sleep_for(std::chrono::milliseconds(10));
		waited += 10;
	}

	return counter.load() >= target;
}

static double extract_numeric(metacall_value_t *value)
{
	int type_id = metacall_value_id(value);

	switch (type_id)
	{
		case METACALL_FLOAT:
			return static_cast<double>(metacall_value_to_float(value));
		case METACALL_DOUBLE:
			return metacall_value_to_double(value);
		case METACALL_INT:
			return static_cast<double>(metacall_value_to_int(value));
		case METACALL_LONG:
			return static_cast<double>(metacall_value_to_long(value));
		case METACALL_SHORT:
			return static_cast<double>(metacall_value_to_short(value));
		default:
			std::cout << "    [WARN] Unexpected type_id=" << type_id << std::endl;
			return -1;
	}
}

static metacall_value_t *on_resolve(metacall_value_t *result, void * /*data*/)
{
	if (result != NULL)
	{
		g_last_result = extract_numeric(result);
		std::cout << "    [RESOLVE] result=" << g_last_result << std::endl;
		metacall_value_destroy(result);
	}
	else
	{
		std::cout << "    [RESOLVE] result=NULL" << std::endl;
	}

	g_resolved.fetch_add(1);
	return NULL;
}

static metacall_value_t *on_resolve_verified(metacall_value_t *result, void *data)
{
	call_context *ctx = static_cast<call_context *>(data);

	if (result != NULL)
	{
		double actual = extract_numeric(result);

		if (actual < ctx->expected - 0.01 || actual > ctx->expected + 0.01)
		{
			std::cout << "    [MISMATCH] call_id=" << ctx->call_id
					  << " expected=" << ctx->expected
					  << " got=" << actual << std::endl;
			g_mismatches.fetch_add(1);
		}

		metacall_value_destroy(result);
	}
	else
	{
		std::cout << "    [MISMATCH] call_id=" << ctx->call_id
				  << " result=NULL" << std::endl;
		g_mismatches.fetch_add(1);
	}

	g_resolved.fetch_add(1);
	return NULL;
}

static metacall_value_t *on_reject(metacall_value_t * /* error */, void * /* data */)
{
	g_rejected.fetch_add(1);
	return NULL;
}

TEST_F(metacall_rpc_test, AsyncSingleCall)
{
	ASSERT_EQ((int)0, (int)metacall_initialize());

#if defined(OPTION_BUILD_LOADERS_RPC)
	{
		metacall_handle_t *handle = NULL;
		const char *rpc_scripts[] = { "remote.json" };
		ASSERT_EQ((int)0, (int)metacall_load_from_file("rpc", rpc_scripts, 1, &handle));

		g_resolved.store(0);
		g_rejected.store(0);
		g_last_result = -1;

		metacall_value_t *args[] = {
			metacall_value_create_float(50.0f),
			metacall_value_create_float(10.0f)
		};

		auto async_divide = metacall_handle_function(handle, "async_divide");

		metacallfv_await_s(async_divide, args, 2, on_resolve, on_reject, NULL);

		metacall_value_destroy(args[0]);
		metacall_value_destroy(args[1]);

		bool reached = wait_for_count(g_resolved, 1, 5000);

		EXPECT_TRUE(reached) << "Callback should fire within 5s";
		EXPECT_EQ(g_resolved.load(), 1) << "Exactly 1 resolve";
		EXPECT_EQ(g_rejected.load(), 0) << "No rejects";
		EXPECT_NEAR(g_last_result, 5.0, 0.01) << "async_divide(50, 10) == 5";
	}
#endif

	metacall_destroy();
}

static const int RAPID_FIRE_COUNT = 20;

TEST_F(metacall_rpc_test, AsyncRapidFire)
{
	ASSERT_EQ((int)0, (int)metacall_initialize());

#if defined(OPTION_BUILD_LOADERS_RPC)
	{
		metacall_handle_t *handle = NULL;
		const char *rpc_scripts[] = { "remote.json" };
		ASSERT_EQ((int)0, (int)metacall_load_from_file("rpc", rpc_scripts, 1, &handle));
		auto async_divide = metacall_handle_function(handle, "async_divide");

		g_resolved.store(0);
		g_rejected.store(0);
		g_mismatches.store(0);

		call_context contexts[RAPID_FIRE_COUNT];

		for (int i = 0; i < RAPID_FIRE_COUNT; i++)
		{
			float a = static_cast<float>(i + 1);
			float b = 1.0f;

			contexts[i].call_id = i;
			contexts[i].expected = static_cast<double>(a / b);

			metacall_value_t *args[] = {
				metacall_value_create_float(a),
				metacall_value_create_float(b)
			};

			metacallfv_await_s(async_divide, args, 2,
				on_resolve_verified, on_reject, &contexts[i]);

			metacall_value_destroy(args[0]);
			metacall_value_destroy(args[1]);
		}

		bool reached = wait_for_count(g_resolved, RAPID_FIRE_COUNT, 10000);

		std::cout << "Resolved: " << g_resolved.load()
				  << "/" << RAPID_FIRE_COUNT
				  << ", Rejected: " << g_rejected.load()
				  << ", Mismatches: " << g_mismatches.load() << std::endl;

		EXPECT_TRUE(reached) << "All callbacks should fire within 10s";
		EXPECT_EQ(g_resolved.load(), RAPID_FIRE_COUNT) << "All calls should resolve";
		EXPECT_EQ(g_rejected.load(), 0) << "No rejects";
		EXPECT_EQ(g_mismatches.load(), 0) << "All results should match expected values";
	}
#endif

	metacall_destroy();
}

static const int NUM_THREADS = 4;
static const int CALLS_PER_THREAD = 10;
static const int TOTAL_CONCURRENT = NUM_THREADS * CALLS_PER_THREAD;

TEST_F(metacall_rpc_test, SyncConcurrentProducers)
{
	ASSERT_EQ((int)0, (int)metacall_initialize());

#if defined(OPTION_BUILD_LOADERS_RPC)
	{
		metacall_handle_t *handle = NULL;
		const char *rpc_scripts[] = { "remote.json" };
		ASSERT_EQ((int)0, (int)metacall_load_from_file("rpc", rpc_scripts, 1, &handle));

		ASSERT_NE((void *)NULL, (void *)handle);

		std::atomic<int> sync_failures(0);
		std::atomic<int> sync_mismatches(0);
		std::vector<std::thread> threads;

		for (int t = 0; t < NUM_THREADS; t++)
		{
			threads.emplace_back([t, handle, &sync_failures, &sync_mismatches]() {
				for (int i = 0; i < CALLS_PER_THREAD; i++)
				{
					float a = static_cast<float>(t * 100 + i + 1);
					float b = 1.0f;
					float expected = a / b;

					const enum metacall_value_id divide_ids[] = {
						METACALL_FLOAT, METACALL_FLOAT
					};

					metacall_value_t *ret = metacallht_s(handle, "divide", divide_ids, 2, a, b);

					if (ret == NULL)
					{
						std::cout << "    [SYNC FAIL] thread=" << t
								  << " call=" << i
								  << " ret=NULL" << std::endl;
						sync_failures.fetch_add(1);
						continue;
					}

					double actual = extract_numeric(ret);

					if (actual < expected - 0.01 || actual > expected + 0.01)
					{
						std::cout << "    [SYNC MISMATCH] thread=" << t
								  << " call=" << i
								  << " expected=" << expected
								  << " got=" << actual << std::endl;
						sync_mismatches.fetch_add(1);
					}

					metacall_value_destroy(ret);
				}

				printf("Thread %d: dispatched %d calls\n", t, CALLS_PER_THREAD);
			});
		}

		for (auto &th : threads)
		{
			th.join();
		}

		int total_calls = NUM_THREADS * CALLS_PER_THREAD;

		std::cout << "SyncConcurrentProducers: total=" << total_calls
				  << ", failures=" << sync_failures.load()
				  << ", mismatches=" << sync_mismatches.load() << std::endl;

		EXPECT_EQ(sync_failures.load(), 0) << "All sync calls should succeed";
		EXPECT_EQ(sync_mismatches.load(), 0) << "All sync results should match expected values";

		EXPECT_EQ((int)0, (int)metacall_clear(handle));
	}
#endif

	metacall_destroy();
}

TEST_F(metacall_rpc_test, AsyncConcurrentProducers)
{
	ASSERT_EQ((int)0, (int)metacall_initialize());

#if defined(OPTION_BUILD_LOADERS_RPC)
	{
		metacall_handle_t *handle = NULL;
		const char *rpc_scripts[] = { "remote.json" };
		ASSERT_EQ((int)0, (int)metacall_load_from_file("rpc", rpc_scripts, 1, &handle));
		auto async_divide = metacall_handle_function(handle, "async_divide");

		g_resolved.store(0);
		g_rejected.store(0);
		g_mismatches.store(0);

		call_context all_contexts[TOTAL_CONCURRENT];
		std::vector<std::thread> threads;

		for (int t = 0; t < NUM_THREADS; t++)
		{
			threads.emplace_back([t, &all_contexts, &async_divide]() {
				for (int i = 0; i < CALLS_PER_THREAD; i++)
				{
					int idx = t * CALLS_PER_THREAD + i;
					float a = static_cast<float>(t * 100 + i + 1);
					float b = 1.0f;

					all_contexts[idx].call_id = idx;
					all_contexts[idx].expected = static_cast<double>(a / b);

					metacall_value_t *args[] = {
						metacall_value_create_float(a),
						metacall_value_create_float(b)
					};

					metacallfv_await_s(async_divide, args, 2,
						on_resolve_verified, on_reject, &all_contexts[idx]);

					metacall_value_destroy(args[0]);
					metacall_value_destroy(args[1]);
				}

				printf("Thread %d: dispatched %d calls\n", t, CALLS_PER_THREAD);
			});
		}

		for (auto &th : threads)
		{
			th.join();
		}

		bool reached = wait_for_count(g_resolved, TOTAL_CONCURRENT, 15000);

		std::cout << "Resolved: " << g_resolved.load()
				  << "/" << TOTAL_CONCURRENT
				  << ", Rejected: " << g_rejected.load()
				  << ", Mismatches: " << g_mismatches.load() << std::endl;

		EXPECT_TRUE(reached) << "All callbacks should fire within 15s";
		EXPECT_EQ(g_resolved.load(), TOTAL_CONCURRENT) << "All concurrent calls should resolve";
		EXPECT_EQ(g_rejected.load(), 0) << "No rejects";
		EXPECT_EQ(g_mismatches.load(), 0) << "All results should match expected values";
	}
#endif

	metacall_destroy();
}

TEST_F(metacall_rpc_test, AsyncMixedSyncAsync)
{
	ASSERT_EQ((int)0, (int)metacall_initialize());

#if defined(OPTION_BUILD_LOADERS_RPC)
	{
		metacall_handle_t *handle = NULL;
		const char *rpc_scripts[] = { "remote.json" };
		ASSERT_EQ((int)0, (int)metacall_load_from_file("rpc", rpc_scripts, 1, &handle));
		auto async_divide = metacall_handle_function(handle, "async_divide");

		g_resolved.store(0);
		g_rejected.store(0);
		g_last_result = -1;

		metacall_value_t *async_args[] = {
			metacall_value_create_float(100.0f),
			metacall_value_create_float(4.0f)
		};

		metacallfv_await_s(async_divide, async_args, 2, on_resolve, on_reject, NULL);

		metacall_value_destroy(async_args[0]);
		metacall_value_destroy(async_args[1]);

		const enum metacall_value_id divide_ids[] = { METACALL_DOUBLE, METACALL_DOUBLE };
		metacall_value_t *sync_ret = metacallht_s(handle, "divide", divide_ids, 2, 50.0, 10.0);

		EXPECT_NE((void *)NULL, (void *)sync_ret);
		EXPECT_NEAR(extract_numeric(sync_ret), 5.0, 0.01) << "Sync divide(50, 10) == 5";
		metacall_value_destroy(sync_ret);

		bool reached = wait_for_count(g_resolved, 1, 5000);

		EXPECT_TRUE(reached) << "Async callback should fire";
		EXPECT_NEAR(g_last_result, 25.0, 0.01) << "async_divide(100, 4) == 25";
	}
#endif

	metacall_destroy();
}

TEST_F(metacall_rpc_test, ShutdownMidTransfer)
{
	ASSERT_EQ((int)0, (int)metacall_initialize());

#if defined(OPTION_BUILD_LOADERS_RPC)
	{
		metacall_handle_t *handle = NULL;
		const char *rpc_scripts[] = { "remote.json" };
		ASSERT_EQ((int)0, (int)metacall_load_from_file("rpc", rpc_scripts, 1, &handle));
		auto async_divide = metacall_handle_function(handle, "async_divide");

		/* Fire several async calls, don't wait for any of them */
		for (int i = 0; i < 10; i++)
		{
			metacall_value_t *args[] = {
				metacall_value_create_float(static_cast<float>(i + 1)),
				metacall_value_create_float(1.0f)
			};

			metacallfv_await_s(async_divide, args, 2, on_resolve, on_reject, NULL);

			metacall_value_destroy(args[0]);
			metacall_value_destroy(args[1]);
		}
	}
#endif

	/* The real test is that this returns without crashing */
	metacall_destroy();
}

TEST_F(metacall_rpc_test, EmptyShutdown)
{
	ASSERT_EQ((int)0, (int)metacall_initialize());

#if defined(OPTION_BUILD_LOADERS_RPC)
	{
		metacall_handle_t *handle = NULL;
		const char *rpc_scripts[] = { "remote.json" };
		ASSERT_EQ((int)0, (int)metacall_load_from_file("rpc", rpc_scripts, 1, &handle));

		/* Do nothing, no calls, no awaits */
	}
#endif

	/* Should return cleanly with no crash or hang */
	metacall_destroy();
}

TEST_F(metacall_rpc_test, TimeoutFail)
{
	ASSERT_EQ((int)0, (int)metacall_initialize());

#if defined(OPTION_BUILD_LOADERS_RPC)
	{
		static const char buffer[] =
			"{\n"
			"	\"urls\": [\n"
			"		\"http://localhost:6094/timeoutfail/example/v1\"\n"
			"	],\n"
			"	\"timeout\": 500,\n"
			"	\"retry\": 5\n"
			"}\n";

		metacall_handle_t *memory_handle = NULL;

		ASSERT_NE((int)0, (int)metacall_load_from_memory("rpc", buffer, sizeof(buffer), &memory_handle));
		ASSERT_EQ(memory_handle, nullptr);
	}
#endif

	metacall_destroy();
}

TEST_F(metacall_rpc_test, TimeoutFailSome)
{
	ASSERT_EQ((int)0, (int)metacall_initialize());

#if defined(OPTION_BUILD_LOADERS_RPC)
	{
		static const char buffer[] =
			"{\n"
			"	\"urls\": [\n"
			"		\"http://localhost:6094/timeoutfailsome/example/v1\"\n"
			"	],\n"
			"	\"timeout\": 2000,\n"
			"	\"retry\": 10\n"
			"}\n";

		metacall_handle_t *memory_handle = NULL;

		ASSERT_EQ((int)0, (int)metacall_load_from_memory("rpc", buffer, sizeof(buffer), &memory_handle));
		ASSERT_NE(memory_handle, nullptr);
	}
#endif

	metacall_destroy();
}