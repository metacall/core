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

class metacall_python_exception_test : public testing::Test
{
public:
};

TEST_F(metacall_python_exception_test, DefaultConstructor)
{
	metacall_print_info();

	ASSERT_EQ((int)0, (int)metacall_initialize());

/* Python */
#if defined(OPTION_BUILD_LOADERS_PY)
	{
		static const char buffer[] =
			"def py_throw_error():\n"
			"	raise TypeError('yeet')\n"
			"\n"
			"def py_return_error():\n"
			"	return BaseException('asdf')\n"
			"\n"
			"live = 0\n"
			"\n"
			"class Obj:\n"
			"	def __init__(self):\n"
			"		global live\n"
			"		live += 1\n"
			"	def __del__(self):\n"
			"		global live\n"
			"		live -= 1\n"
			"\n"
			"def py_leak_check():\n"
			"	obj = Obj()\n"
			"	raise ValueError('leak')\n"
			"\n"
			"def py_live_count():\n"
			"	return live\n"
			"\n";

		ASSERT_EQ((int)0, (int)metacall_load_from_memory("py", buffer, sizeof(buffer), NULL));

		metacall_value_t *ret = metacall("py_throw_error");

		metacall_error_t ex;

		EXPECT_EQ((int)0, (int)metacall_error_from_value(ret, &ex));

		EXPECT_STREQ("yeet", ex.message);

		EXPECT_STREQ("TypeError", ex.label);

		metacall_value_destroy(ret);

		ret = metacall("py_return_error");

		EXPECT_EQ((int)0, (int)metacall_error_from_value(ret, &ex));

		EXPECT_STREQ("asdf", ex.message);

		EXPECT_STREQ("BaseException", ex.label);

		metacall_value_destroy(ret);

		/* A raised exception must not keep alive the locals of the frame that raised it */
		for (int i = 0; i < 100; ++i)
		{
			metacall_value_destroy(metacall("py_leak_check"));
		}

		ret = metacall("py_live_count");

		EXPECT_EQ((long)0, (long)metacall_value_to_long(ret));

		metacall_value_destroy(ret);
	}
#endif /* OPTION_BUILD_LOADERS_PY */

	metacall_destroy();
}
