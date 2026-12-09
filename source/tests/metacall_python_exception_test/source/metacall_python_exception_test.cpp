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
			"def py_identity(x):\n"
			"	return x\n"
			"\n"
			"def py_is_exception(e):\n"
			"\treturn isinstance(e, BaseException) and type(e).__name__ == 'Exception' and str(e) == 'asdf'\n"
			"\n"
			"def py_pair(a, b):\n"
			"\treturn (a, b)\n"
			"\n"
			"class PyErrBox:\n"
			"\tval = 1\n"
			"\tdef __init__(self, x=None):\n"
			"\t\tself.x = x\n"
			"\tdef echo(self, x):\n"
			"\t\treturn x\n"
			"\t@staticmethod\n"
			"\tdef static_echo(x):\n"
			"\t\treturn x\n"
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

		/* 1. Valid TYPE_EXCEPTION passed into Python must succeed (status 0) */
		{
			metacall_value_t *args[] = { ret };
			metacall_value_t *check = metacallv_s("py_is_exception", args, 1);
			ASSERT_NE(nullptr, check);
			EXPECT_EQ(METACALL_BOOL, metacall_value_id(check));
			EXPECT_NE(0, metacall_value_to_bool(check));
			metacall_value_destroy(check);
		}

		metacall_value_destroy(ret);

		/* 2. Unhashable key in TYPE_MAP -> clean TypeError throwable (no SystemError / dirty PyErr) */
		{
			metacall_value_t *key_elems[] = { metacall_value_create_int(1) };
			metacall_value_t *key_arr = metacall_value_create_array(key_elems, 1);
			metacall_value_t *pair_elems[] = { key_arr, metacall_value_create_int(2) };
			metacall_value_t *pair = metacall_value_create_array(pair_elems, 2);
			metacall_value_t *map_tuples[] = { pair };
			metacall_value_t *bad_map = metacall_value_create_map(map_tuples, 1);
			metacall_value_t *args[] = { bad_map };

			ret = metacallv_s("py_identity", args, 1);
			ASSERT_NE(nullptr, ret);
			EXPECT_EQ(METACALL_THROWABLE, metacall_value_id(ret));
			EXPECT_EQ((int)0, (int)metacall_error_from_value(ret, &ex));
			EXPECT_STREQ("TypeError", ex.label);

			metacall_value_destroy(ret);
			metacall_value_destroy(bad_map);
		}

		/* 3. Normal call right after failed conversion -> proves PyErr was not left set */
		{
			metacall_value_t *ok_val = metacall_value_create_int(42);
			metacall_value_t *args[] = { ok_val };

			ret = metacallv_s("py_identity", args, 1);
			ASSERT_NE(nullptr, ret);
			EXPECT_EQ(METACALL_LONG, metacall_value_id(ret));
			EXPECT_EQ(42L, metacall_value_to_long(ret));

			metacall_value_destroy(ret);
			metacall_value_destroy(ok_val);
		}

		/* 4. Invalid UTF-8 TYPE_STRING -> clean UnicodeDecodeError throwable (no NULL tuple hole) */
		{
			const char bad_utf8[] = { (char)0xff, (char)0xfe, '\0' };
			metacall_value_t *bad_str = metacall_value_create_string(bad_utf8, 2);
			metacall_value_t *args[] = { bad_str };

			ret = metacallv_s("py_identity", args, 1);
			ASSERT_NE(nullptr, ret);
			EXPECT_EQ(METACALL_THROWABLE, metacall_value_id(ret));
			EXPECT_EQ((int)0, (int)metacall_error_from_value(ret, &ex));
			EXPECT_STREQ("UnicodeDecodeError", ex.label);

			metacall_value_destroy(ret);
			metacall_value_destroy(bad_str);
		}

		/* 5. Nested invalid UTF-8 in TYPE_ARRAY -> propagates cleanly without leaking prior elements */
		{
			const char bad_utf8[] = { (char)0xff, (char)0xfe, '\0' };
			metacall_value_t *arr_elems[] = {
				metacall_value_create_string("ok", 2),
				metacall_value_create_string(bad_utf8, 2)
			};
			metacall_value_t *bad_arr = metacall_value_create_array(arr_elems, 2);
			metacall_value_t *args[] = { bad_arr };

			ret = metacallv_s("py_identity", args, 1);
			ASSERT_NE(nullptr, ret);
			EXPECT_EQ(METACALL_THROWABLE, metacall_value_id(ret));
			EXPECT_EQ((int)0, (int)metacall_error_from_value(ret, &ex));
			EXPECT_STREQ("UnicodeDecodeError", ex.label);
			ASSERT_NE(nullptr, ex.message);
			EXPECT_NE('\0', ex.message[0]);

			metacall_value_destroy(ret);
			metacall_value_destroy(bad_arr);
		}

		/* 6. Nested invalid UTF-8 in TYPE_MAP value -> frees key & dict cleanly with clean PyErr */
		{
			const char bad_utf8[] = { (char)0xff, (char)0xfe, '\0' };
			metacall_value_t *pair_elems[] = {
				metacall_value_create_string("ok_key", 6),
				metacall_value_create_string(bad_utf8, 2)
			};
			metacall_value_t *pair = metacall_value_create_array(pair_elems, 2);
			metacall_value_t *map_tuples[] = { pair };
			metacall_value_t *bad_val_map = metacall_value_create_map(map_tuples, 1);
			metacall_value_t *args[] = { bad_val_map };

			ret = metacallv_s("py_identity", args, 1);
			ASSERT_NE(nullptr, ret);
			EXPECT_EQ(METACALL_THROWABLE, metacall_value_id(ret));
			EXPECT_EQ((int)0, (int)metacall_error_from_value(ret, &ex));
			EXPECT_STREQ("UnicodeDecodeError", ex.label);

			metacall_value_destroy(ret);
			metacall_value_destroy(bad_val_map);
		}

		/* 7. Multi-arg call where arg 0 succeeds and arg 1 fails -> cleans partial tuple_args */
		{
			const char bad_utf8[] = { (char)0xff, (char)0xfe, '\0' };
			metacall_value_t *ok_str = metacall_value_create_string("first", 5);
			metacall_value_t *bad_str = metacall_value_create_string(bad_utf8, 2);
			metacall_value_t *args[] = { ok_str, bad_str };

			ret = metacallv_s("py_pair", args, 2);
			ASSERT_NE(nullptr, ret);
			EXPECT_EQ(METACALL_THROWABLE, metacall_value_id(ret));
			EXPECT_EQ((int)0, (int)metacall_error_from_value(ret, &ex));
			EXPECT_STREQ("UnicodeDecodeError", ex.label);

			metacall_value_destroy(ret);
			metacall_value_destroy(ok_str);
			metacall_value_destroy(bad_str);
		}

		/* 8. Class static invoke, static set, constructor, and object method invoke with bad arg */
		{
			const char bad_utf8[] = { (char)0xff, (char)0xfe, '\0' };
			metacall_value_t *bad_str = metacall_value_create_string(bad_utf8, 2);
			metacall_value_t *args[] = { bad_str };

			metacall_class_t *cls = metacall_class("PyErrBox");
			ASSERT_NE(nullptr, cls);

			/* Static method invoke -> clean throwable */
			ret = metacallv_class(cls, "static_echo", args, 1);
			ASSERT_NE(nullptr, ret);
			EXPECT_EQ(METACALL_THROWABLE, metacall_value_id(ret));
			EXPECT_EQ((int)0, (int)metacall_error_from_value(ret, &ex));
			EXPECT_STREQ("UnicodeDecodeError", ex.label);
			metacall_value_destroy(ret);

			/* Static attribute set with bad value -> fails without deleting existing attribute */
			EXPECT_NE(0, metacall_class_static_set(cls, "val", bad_str));
			ret = metacall_class_static_get(cls, "val");
			ASSERT_NE(nullptr, ret);
			EXPECT_EQ(METACALL_LONG, metacall_value_id(ret));
			EXPECT_EQ(1L, metacall_value_to_long(ret));
			metacall_value_destroy(ret);

			/* Constructor with bad arg -> returns nullptr cleanly without crashing */
			EXPECT_EQ(nullptr, metacall_class_new(cls, "bad_box", args, 1));

			/* Object method invoke -> clean throwable */
			metacall_value_t *obj_val = metacall_class_new(cls, "err_box", nullptr, 0);
			ASSERT_NE(nullptr, obj_val);

			ret = metacallv_object(metacall_value_to_object(obj_val), "echo", args, 1);
			ASSERT_NE(nullptr, ret);
			EXPECT_EQ(METACALL_THROWABLE, metacall_value_id(ret));
			EXPECT_EQ((int)0, (int)metacall_error_from_value(ret, &ex));
			EXPECT_STREQ("UnicodeDecodeError", ex.label);

			metacall_value_destroy(ret);
			metacall_value_destroy(obj_val);
			metacall_value_destroy(bad_str);
		}
	}
#endif /* OPTION_BUILD_LOADERS_PY */

	metacall_destroy();
}
