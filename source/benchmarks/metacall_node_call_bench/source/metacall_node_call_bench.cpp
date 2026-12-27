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

#include <benchmark/benchmark.h>

#include <metacall/metacall.h>
#include <metacall/metacall_loaders.h>

#include <atomic>
#include <thread>
#include <vector>

class metacall_node_call_bench : public benchmark::Fixture
{
public:
};

BENCHMARK_DEFINE_F(metacall_node_call_bench, call_va_args)
(benchmark::State &state)
{
	const int64_t call_count = 100000;
	const int64_t call_size = sizeof(double) * 3; // (double, double) -> double
	const enum metacall_value_id int_mem_type_ids[] = {
		METACALL_DOUBLE, METACALL_DOUBLE
	};

	// Print memory usage
	// metacall_value_destroy(metacall("mem_check"));

	for (auto _ : state)
	{
/* NodeJS */
#if defined(OPTION_BUILD_LOADERS_NODE)
		{
			for (int64_t it = 0; it < call_count; ++it)
			{
				metacall_value_t *ret = metacallt("int_mem_type", int_mem_type_ids, 0.0, 0.0);

				state.PauseTiming();

				if (ret == NULL)
				{
					state.SkipWithError("Null return value from int_mem_type");
				}

				if (metacall_value_to_double(ret) != 0.0)
				{
					state.SkipWithError("Invalid return value from int_mem_type");
				}

				metacall_value_destroy(ret);

				state.ResumeTiming();
			}
		}
#endif /* OPTION_BUILD_LOADERS_NODE */
	}

	state.SetLabel("MetaCall NodeJS Call Benchmark - Variadic Argument Call");
	state.SetBytesProcessed(call_size * call_count);
	state.SetItemsProcessed(call_count);
}

BENCHMARK_REGISTER_F(metacall_node_call_bench, call_va_args)
	->Unit(benchmark::kMillisecond)
	->Iterations(1)
	->Repetitions(3);

BENCHMARK_DEFINE_F(metacall_node_call_bench, call_array_args)
(benchmark::State &state)
{
	const int64_t call_count = 100000;
	const int64_t call_size = sizeof(double) * 3; // (double, double) -> double

	// Print memory usage
	// metacall_value_destroy(metacall("mem_check"));

	for (auto _ : state)
	{
/* NodeJS */
#if defined(OPTION_BUILD_LOADERS_NODE)
		{
			state.PauseTiming();

			metacall_value_t *args[2] = {
				metacall_value_create_double(0.0),
				metacall_value_create_double(0.0)
			};

			state.ResumeTiming();

			for (int64_t it = 0; it < call_count; ++it)
			{
				metacall_value_t *ret = metacallv("int_mem_type", args);

				state.PauseTiming();

				if (ret == NULL)
				{
					state.SkipWithError("Null return value from int_mem_type");
				}

				if (metacall_value_to_double(ret) != 0.0)
				{
					state.SkipWithError("Invalid return value from int_mem_type");
				}

				metacall_value_destroy(ret);

				state.ResumeTiming();
			}

			state.PauseTiming();

			for (auto arg : args)
			{
				metacall_value_destroy(arg);
			}

			state.ResumeTiming();
		}
#endif /* OPTION_BUILD_LOADERS_NODE */
	}

	state.SetLabel("MetaCall NodeJS Call Benchmark - Array Argument Call");
	state.SetBytesProcessed(call_size * call_count);
	state.SetItemsProcessed(call_count);
}

BENCHMARK_REGISTER_F(metacall_node_call_bench, call_array_args)
	->Unit(benchmark::kMillisecond)
	->Iterations(1)
	->Repetitions(3);

BENCHMARK_DEFINE_F(metacall_node_call_bench, call_async)
(benchmark::State &state)
{
	const int64_t call_count = 100000;
	const int64_t call_size = sizeof(double) * 3; // (double, double) -> double

	struct async_counters
	{
		std::atomic<int64_t> resolved{ 0 };
		std::atomic<int64_t> rejected{ 0 };
		std::atomic<int64_t> invalid{ 0 };
	};

	// Print memory usage
	// metacall_value_destroy(metacall("mem_check"));

	for (auto _ : state)
	{
/* NodeJS */
#if defined(OPTION_BUILD_LOADERS_NODE)
		{
			state.PauseTiming();

			metacall_value_t *args[2] = {
				metacall_value_create_double(0.0),
				metacall_value_create_double(0.0)
			};

			async_counters counters;

			std::vector<metacall_value_t *> futures;

			futures.reserve(call_count);

			state.ResumeTiming();

			/* Submit all the calls without waiting for any of them to be resolved */
			for (int64_t it = 0; it < call_count; ++it)
			{
				futures.push_back(metacall_await(
					"int_mem_async_type", args, [](metacall_value_t *result, void *data) -> metacall_value_t * {
						async_counters *counters = static_cast<async_counters *>(data);

						if (metacall_value_to_double(result) != 0.0)
						{
							counters->invalid.fetch_add(1, std::memory_order_relaxed);
						}

						counters->resolved.fetch_add(1, std::memory_order_release);

						return NULL; },
					[](metacall_value_t *, void *data) -> metacall_value_t * {
						async_counters *counters = static_cast<async_counters *>(data);

						counters->rejected.fetch_add(1, std::memory_order_release);

						return NULL;
					},
					static_cast<void *>(&counters)));
			}

			/* Wait for the whole batch to be resolved */
			while (counters.resolved.load(std::memory_order_acquire) + counters.rejected.load(std::memory_order_acquire) < call_count)
			{
				std::this_thread::yield();
			}

			state.PauseTiming();

			if (counters.rejected.load() != 0)
			{
				state.SkipWithError("Rejected promise from int_mem_async_type");
			}

			if (counters.invalid.load() != 0)
			{
				state.SkipWithError("Invalid return value from int_mem_async_type");
			}

			/* The futures are destroyed out of the measurement, destroying them requires a call to the JavaScript thread */
			for (auto future : futures)
			{
				if (future == NULL)
				{
					state.SkipWithError("Null return value from int_mem_async_type");
				}
				else
				{
					if (metacall_value_id(future) != METACALL_FUTURE)
					{
						state.SkipWithError("Invalid return type from int_mem_async_type");
					}

					metacall_value_destroy(future);
				}
			}

			for (auto arg : args)
			{
				metacall_value_destroy(arg);
			}

			state.ResumeTiming();
		}
#endif /* OPTION_BUILD_LOADERS_NODE */
	}

	state.SetLabel("MetaCall NodeJS Call Benchmark - Async Call");
	state.SetBytesProcessed(call_size * call_count);
	state.SetItemsProcessed(call_count);
	state.counters["time_per_call"] = benchmark::Counter(static_cast<double>(call_count), benchmark::Counter::kIsIterationInvariantRate | benchmark::Counter::kInvert);
}

BENCHMARK_REGISTER_F(metacall_node_call_bench, call_async)
	->Unit(benchmark::kMillisecond)
	->UseRealTime()
	->Iterations(1)
	->Repetitions(3);

/* TODO: NodeJS re-initialization */
/* BENCHMARK_MAIN(); */

int main(int argc, char **argv)
{
	::benchmark::Initialize(&argc, argv);

	if (::benchmark::ReportUnrecognizedArguments(argc, argv))
	{
		return 1;
	}

	/* TODO: MetaCall NodeJS Loader does not work with re-initalization */
	/* Maybe the bug cannot be solved, but if it is eventually solved, */
	/* use SetUp and TearDown in the Fixture instead of this */

	metacall_print_info();

	metacall_log_null();

	if (metacall_initialize() != 0)
	{
		return 1;
	}

/* NodeJS */
#if defined(OPTION_BUILD_LOADERS_NODE)
	{
		static const char tag[] = "node";

		static const char int_mem_type[] =
			"#!/usr/bin/env node\n"
			"function mem_check() {\n"
			"	const formatMemoryUsage = (data) => `${Math.round(data / 1024 / 1024 * 100) / 100} MB`;\n"
			"	const memoryData = process.memoryUsage();\n"
			"	const memoryUsage = {\n"
			"		rss: `${formatMemoryUsage(memoryData.rss)} -> Resident Set Size - total memory allocated for the process execution`,\n"
			"		heapTotal: `${formatMemoryUsage(memoryData.heapTotal)} -> total size of the allocated heap`,\n"
			"		heapUsed: `${formatMemoryUsage(memoryData.heapUsed)} -> actual memory used during the execution`,\n"
			"		external: `${formatMemoryUsage(memoryData.external)} -> V8 external memory`,\n"
			"	};\n"
			"	console.log(memoryUsage);\n"
			"}\n"
			"module.exports = {\n"
			"	mem_check,\n"
			"	int_mem_type: (left, right) => 0,\n"
			"	int_mem_async_type: async (left, right) => 0,\n"
			"};\n";

		if (metacall_load_from_memory(tag, int_mem_type, sizeof(int_mem_type), NULL) != 0)
		{
			metacall_destroy();
			return 1;
		}

		// Print memory usage
		metacall_value_destroy(metacall("mem_check"));
	}
#endif /* OPTION_BUILD_LOADERS_NODE */

	::benchmark::RunSpecifiedBenchmarks();

/* NodeJS */
#if defined(OPTION_BUILD_LOADERS_NODE)
	{
		// Print memory usage
		metacall_value_destroy(metacall("mem_check"));
	}
#endif /* OPTION_BUILD_LOADERS_NODE */

	metacall_destroy();

	return 0;
}
