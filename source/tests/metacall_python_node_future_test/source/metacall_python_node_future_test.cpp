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

class metacall_python_node_future_test : public testing::Test
{
public:
};

TEST_F(metacall_python_node_future_test, DefaultConstructor)
{
	metacall_print_info();

	ASSERT_EQ((int)0, (int)metacall_initialize());

/* NodeJS & Python */
#if defined(OPTION_BUILD_LOADERS_NODE) && defined(OPTION_BUILD_LOADERS_PY)
	{
		/* Pass a Python future into NodeJS, it must arrive as a promise that can be awaited */
		static const char buffer[] =
			"import sys\n"
			"sys.path.insert(0, '" METACALL_PYTHON_PORT_PATH "')\n"
			"import asyncio\n"
			"from metacall import metacall_load_from_memory, metacall, metacall_await\n"
			"script = \"\"\"\n"
			"function is_promise(p) {\n"
			"	return p instanceof Promise;\n"
			"}\n"
			"async function plus_one(p) {\n"
			"	return (await p) + 1;\n"
			"}\n"
			"module.exports = { is_promise, plus_one }\n"
			"\"\"\"\n"
			"metacall_load_from_memory('node', script)\n"
			"async def test():\n"
			"	f = asyncio.get_running_loop().create_future()\n"
			"	f.set_result(41)\n"
			"	if metacall('is_promise', f) != True:\n"
			"		sys.exit(1)\n"
			"	result = await metacall_await('plus_one', f)\n"
			"	if result != 42:\n"
			"		sys.exit(2)\n"
			"asyncio.run(test())\n";

		ASSERT_EQ((int)0, (int)metacall_load_from_memory("py", buffer, sizeof(buffer), NULL));
	}
#endif /* OPTION_BUILD_LOADERS_NODE && OPTION_BUILD_LOADERS_PY */

	metacall_destroy();
}
