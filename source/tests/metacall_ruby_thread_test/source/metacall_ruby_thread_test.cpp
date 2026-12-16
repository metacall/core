/*
 *	Loader Library by Parra Studios
 *	A plugin for loading ruby code at run-time into a process.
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

#include <log/log.h>

#include <thread>

class metacall_ruby_thread_test : public testing::Test
{
protected:
};

TEST_F(metacall_ruby_thread_test, DefaultConstructor)
{
	const char *ruby_code = "def get_echo(str)\n"
							"  str\n"
							"end\n";

	const size_t ruby_code_size = strlen(ruby_code);

	log_write("metacall", LOG_LEVEL_DEBUG, "Initializing MetaCall on thread %lu", (unsigned long)std::hash<std::thread::id>{}(std::this_thread::get_id()));

	ASSERT_EQ((int)0, (int)metacall_initialize());

	log_write("metacall", LOG_LEVEL_DEBUG, "Loading Ruby script from memory");

	ASSERT_EQ((int)0, (int)metacall_load_from_memory("rb", ruby_code, ruby_code_size, NULL));

	log_write("metacall", LOG_LEVEL_DEBUG, "Spawning worker thread");

	std::thread worker([]() {
		const char request_json[] = "{\"url\":\"/api/thread_crash\"}";

		metacall_value_t *req = metacall_value_create_string(request_json, sizeof(request_json) - 1);
		metacall_value_t *args[1] = { req };

		log_write("metacall", LOG_LEVEL_DEBUG, "Calling get_echo() from worker thread %lu", (unsigned long)std::hash<std::thread::id>{}(std::this_thread::get_id()));

		metacall_value_t *ret = metacallv_s("get_echo", args, 1);

		EXPECT_STREQ(metacall_value_to_string(ret), request_json);

		log_write("metacall", LOG_LEVEL_DEBUG, "get_echo() returned: %s", metacall_value_to_string(ret));

		metacall_value_destroy(ret);
		metacall_value_destroy(req);
	});

	worker.join();

	log_write("metacall", LOG_LEVEL_DEBUG, "Worker finished cleanly (only printed if no crash)");

	metacall_destroy();
}
