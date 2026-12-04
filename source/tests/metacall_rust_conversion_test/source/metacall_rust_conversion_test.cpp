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
#include <metacall/metacall_error.h>
#include <metacall/metacall_loaders.h>
#include <metacall/metacall_value.h>

#include <cstdlib>
#include <cstring>
#include <iostream>
#include <memory>

class metacall_rust_conversion_test : public testing::Test
{
public:
};

TEST_F(metacall_rust_conversion_test, DefaultConstructor)
{
	metacall_print_info();

	ASSERT_EQ((int)0, (int)metacall_initialize());

	const char identity_script[] =
		"pub fn identity<T>(x: T) -> T {\n"
		"    x\n"
		"}\n";

	ASSERT_EQ((int)0, (int)metacall_load_from_memory("rs", identity_script, sizeof(identity_script) - 1, NULL));

	metacall_template_t *identity_tpl = metacall_template("identity");

	ASSERT_NE(identity_tpl, nullptr);

	struct metacall_loader_type *types = NULL;
	size_t types_size = 0;

	ASSERT_EQ(0, metacall_loader_types("rs", &types, &types_size));

	/* The array is malloc'd for the caller, name and t are owned by the loader */
	std::unique_ptr<struct metacall_loader_type, void (*)(void *)> types_guard(types, std::free);

	ASSERT_GT(types_size, (size_t)0);

	for (size_t i = 0; i < types_size; ++i)
	{
		SCOPED_TRACE(types[i].name);

		/* The argument is borrowed by the template, which keeps its own copy */
		metacall_value_t *args[] = {
			metacall_value_create_type(types[i].t)
		};

		metacall_value_t *fn_val = metacall_template_instantiate(identity_tpl, args, sizeof(args) / sizeof(args[0]));

		metacall_value_destroy(args[0]);

		if (fn_val == nullptr || metacall_value_id(fn_val) != METACALL_FUNCTION)
		{
			ADD_FAILURE() << "Failed to instantiate identity::<" << types[i].name << ">";
			continue;
		}

		metacall_function_t *f = metacall_value_to_function(fn_val);
		metacall_value_t *call_args[1] = { metacall_value_create(types[i].id) };
		metacall_value_t *ret = metacallfv_s(f, call_args, 1);

		/* metacallfv_s may replace the slot with a cast value, so always release call_args[0] itself */
		metacall_value_destroy(call_args[0]);

		if (ret == nullptr)
		{
			ADD_FAILURE() << "identity::<" << types[i].name << "> returned NULL";
			continue;
		}

		EXPECT_EQ(metacall_value_id(ret), types[i].id);

		std::cout << types[i].name << " (" << metacall_value_id_name(types[i].id) << ") => "
				  << metacall_value_id_name(metacall_value_id(ret)) << std::endl;

		metacall_value_destroy(ret);
	}

	metacall_destroy();
}

/* Calls a function, the arguments are not destroyed */
static metacall_value_t *metacall_rust_conversion_call(const char *name, metacall_value_t *args[], size_t size)
{
	metacall_function_t *f = metacall_function(name);

	EXPECT_NE((void *)NULL, (void *)f);

	if (f == NULL)
	{
		return NULL;
	}

	return metacallfv_s(f, args, size);
}

/* Checks that the value is a throwable with the label and the message of the error */
static void metacall_rust_conversion_throwable(metacall_value_t *v, const char *label, const char *message)
{
	ASSERT_NE((void *)NULL, (void *)v);
	ASSERT_EQ((enum metacall_value_id)METACALL_THROWABLE, (enum metacall_value_id)metacall_value_id(v));

	metacall_error_t ex;

	ASSERT_EQ((int)0, (int)metacall_error_from_value(v, &ex));
	EXPECT_STREQ(label, ex.label);
	EXPECT_STREQ(message, ex.message);

	metacall_value_destroy(v);
}

/* The integers which do not fit in the type of the argument return a throwable instead of aborting */
TEST_F(metacall_rust_conversion_test, IntegerOutOfRange)
{
	const char script[] =
		"pub fn byte(x: u8) -> u32 { x as u32 }\n"
		"pub fn word(x: u32) -> u32 { x }\n";

	ASSERT_EQ((int)0, (int)metacall_initialize());

	ASSERT_EQ((int)0, (int)metacall_load_from_memory("rs", script, sizeof(script) - 1, NULL));

	metacall_value_t *args[] = { metacall_value_create_long(200) };
	metacall_value_t *ret = metacall_rust_conversion_call("byte", args, 1);
	metacall_value_destroy(args[0]);
	ASSERT_NE((void *)NULL, (void *)ret);
	EXPECT_EQ((long)200, (long)metacall_value_to_long(ret));
	metacall_value_destroy(ret);

	args[0] = metacall_value_create_long(300);
	metacall_rust_conversion_throwable(metacall_rust_conversion_call("byte", args, 1), "TypeError", "argument 0: 300 does not fit in u8");
	metacall_value_destroy(args[0]);

	args[0] = metacall_value_create_long(-1);
	metacall_rust_conversion_throwable(metacall_rust_conversion_call("word", args, 1), "TypeError", "argument 0: -1 does not fit in u32");
	metacall_value_destroy(args[0]);

	metacall_destroy();
}

/* The code points which are not a valid char return a throwable instead of aborting */
TEST_F(metacall_rust_conversion_test, InvalidChar)
{
	const char script[] =
		"pub fn code(c: char) -> u32 { c as u32 }\n";

	ASSERT_EQ((int)0, (int)metacall_initialize());

	ASSERT_EQ((int)0, (int)metacall_load_from_memory("rs", script, sizeof(script) - 1, NULL));

	metacall_value_t *args[] = { metacall_value_create_int('a') };
	metacall_value_t *ret = metacall_rust_conversion_call("code", args, 1);
	metacall_value_destroy(args[0]);
	ASSERT_NE((void *)NULL, (void *)ret);
	EXPECT_EQ((long)'a', (long)metacall_value_to_long(ret));
	metacall_value_destroy(ret);

	args[0] = metacall_value_create_int(0xD800);
	metacall_rust_conversion_throwable(metacall_rust_conversion_call("code", args, 1), "TypeError", "argument 0: 55296 is not a valid char");
	metacall_value_destroy(args[0]);

	args[0] = metacall_value_create_int(-1);
	metacall_rust_conversion_throwable(metacall_rust_conversion_call("code", args, 1), "TypeError", "argument 0: -1 is not a valid char");
	metacall_value_destroy(args[0]);

	metacall_destroy();
}

/* The returned values which do not fit in a long return a throwable instead of aborting, also inside containers */
TEST_F(metacall_rust_conversion_test, ReturnOutOfRange)
{
	const char script[] =
		"use std::collections::HashMap;\n"
		"pub fn big() -> u64 { u64::MAX }\n"
		"pub fn bigs() -> Vec<u64> { vec![1, u64::MAX] }\n"
		"pub fn big_map() -> HashMap<String, u64> { let mut m = HashMap::new(); m.insert(String::from(\"a\"), u64::MAX); m }\n"
		"pub fn smalls() -> Vec<u64> { vec![1, 2] }\n";

	ASSERT_EQ((int)0, (int)metacall_initialize());

	ASSERT_EQ((int)0, (int)metacall_load_from_memory("rs", script, sizeof(script) - 1, NULL));

	metacall_value_t *ret = metacall_rust_conversion_call("smalls", metacall_null_args, 0);
	ASSERT_NE((void *)NULL, (void *)ret);
	ASSERT_EQ((enum metacall_value_id)METACALL_ARRAY, (enum metacall_value_id)metacall_value_id(ret));
	EXPECT_EQ((size_t)2, (size_t)metacall_value_count(ret));
	metacall_value_destroy(ret);

	const char *names[] = { "big", "bigs", "big_map" };

	for (const char *name : names)
	{
		metacall_rust_conversion_throwable(metacall_rust_conversion_call(name, metacall_null_args, 0), "TypeError", "18446744073709551615 does not fit in a long");
	}

	metacall_destroy();
}

/* The elements of the containers which cannot be converted return a throwable instead of aborting */
TEST_F(metacall_rust_conversion_test, ContainerArgumentInvalid)
{
	const char script[] =
		"use std::collections::HashMap;\n"
		"pub fn total(v: Vec<u8>) -> u32 { v.iter().map(|x| *x as u32).sum() }\n"
		"pub fn total_map(m: HashMap<String, u8>) -> u32 { m.values().map(|x| *x as u32).sum() }\n";

	ASSERT_EQ((int)0, (int)metacall_initialize());

	ASSERT_EQ((int)0, (int)metacall_load_from_memory("rs", script, sizeof(script) - 1, NULL));

	{
		metacall_value_t *values[] = { metacall_value_create_long(1), metacall_value_create_long(2) };
		metacall_value_t *args[] = { metacall_value_create_array(values, 2) };
		metacall_value_t *ret = metacall_rust_conversion_call("total", args, 1);
		metacall_value_destroy(args[0]);
		ASSERT_NE((void *)NULL, (void *)ret);
		EXPECT_EQ((long)3, (long)metacall_value_to_long(ret));
		metacall_value_destroy(ret);
	}

	{
		metacall_value_t *values[] = { metacall_value_create_long(1), metacall_value_create_long(300) };
		metacall_value_t *args[] = { metacall_value_create_array(values, 2) };
		metacall_rust_conversion_throwable(metacall_rust_conversion_call("total", args, 1), "TypeError", "argument 0: 300 does not fit in u8");
		metacall_value_destroy(args[0]);
	}

	{
		metacall_value_t *pair[] = { metacall_value_create_string("a", 1), metacall_value_create_long(300) };
		metacall_value_t *tuples[] = { metacall_value_create_array(pair, 2) };
		metacall_value_t *args[] = { metacall_value_create_map(tuples, 1) };
		metacall_rust_conversion_throwable(metacall_rust_conversion_call("total_map", args, 1), "TypeError", "argument 0: 300 does not fit in u8");
		metacall_value_destroy(args[0]);
	}

	metacall_destroy();
}

/* A String is only converted from a string, the attributes are set without casting the value */
TEST_F(metacall_rust_conversion_test, StringFromNonString)
{
	const char script[] =
		"pub struct Named { pub name: String }\n"
		"impl Named {\n"
		"    pub fn new() -> Self { Named { name: String::from(\"abc\") } }\n"
		"}\n";

	ASSERT_EQ((int)0, (int)metacall_initialize());

	ASSERT_EQ((int)0, (int)metacall_load_from_memory("rs", script, sizeof(script) - 1, NULL));

	metacall_class_t *named_class = metacall_class("Named");
	ASSERT_NE((void *)NULL, (void *)named_class);

	metacall_value_t *named_v = metacall_class_new(named_class, "named", metacall_null_args, 0);
	ASSERT_NE((void *)NULL, (void *)named_v);

	metacall_object_t *named = metacall_value_to_object(named_v);

	metacall_value_t *value = metacall_value_create_long(12345);
	EXPECT_NE((int)0, (int)metacall_object_set(named, "name", value));
	metacall_value_destroy(value);

	metacall_value_t *name = metacall_object_get(named, "name");
	ASSERT_NE((void *)NULL, (void *)name);
	EXPECT_STREQ("abc", metacall_value_to_string(name));
	metacall_value_destroy(name);

	metacall_value_destroy(named_v);

	metacall_destroy();
}

/* The strings with a NUL byte inside are kept, the size of the MetaCall string is the length plus the terminator */
TEST_F(metacall_rust_conversion_test, StringWithNul)
{
	const char script[] =
		"pub fn nul() -> String { String::from(\"a\\0b\") }\n"
		"pub fn nul_str() -> &'static str { \"a\\0b\" }\n"
		"pub fn text() -> String { String::from(\"ab\") }\n"
		"pub fn length(s: String) -> usize { s.len() }\n";

	ASSERT_EQ((int)0, (int)metacall_initialize());

	ASSERT_EQ((int)0, (int)metacall_load_from_memory("rs", script, sizeof(script) - 1, NULL));

	metacall_value_t *ret = metacall_rust_conversion_call("text", metacall_null_args, 0);
	ASSERT_NE((void *)NULL, (void *)ret);
	EXPECT_STREQ("ab", metacall_value_to_string(ret));
	EXPECT_EQ((size_t)3, (size_t)metacall_value_size(ret));
	metacall_value_destroy(ret);

	const char *names[] = { "nul", "nul_str" };

	for (const char *name : names)
	{
		ret = metacall_rust_conversion_call(name, metacall_null_args, 0);
		ASSERT_NE((void *)NULL, (void *)ret);
		ASSERT_EQ((enum metacall_value_id)METACALL_STRING, (enum metacall_value_id)metacall_value_id(ret));
		ASSERT_EQ((size_t)4, (size_t)metacall_value_size(ret));
		EXPECT_EQ((int)0, (int)memcmp("a\0b\0", metacall_value_to_string(ret), 4));
		metacall_value_destroy(ret);
	}

	/* The string is read with its size, the NUL byte inside is passed to the function */
	metacall_value_t *args[] = { metacall_value_create_string("a\0b", 3) };
	ret = metacall_rust_conversion_call("length", args, 1);
	metacall_value_destroy(args[0]);
	ASSERT_NE((void *)NULL, (void *)ret);
	EXPECT_EQ((long)3, (long)metacall_value_to_long(ret));
	metacall_value_destroy(ret);

	metacall_destroy();
}

/* A call with less arguments than the signature returns a throwable instead of aborting, the constructor returns null */
TEST_F(metacall_rust_conversion_test, ArgumentCount)
{
	const char script[] =
		"pub fn add(a: i64, b: i64) -> i64 { a + b }\n"
		"pub struct Pair { pub a: i64, pub b: i64 }\n"
		"impl Pair {\n"
		"    pub fn new(a: i64, b: i64) -> Self { Pair { a, b } }\n"
		"}\n";

	ASSERT_EQ((int)0, (int)metacall_initialize());

	ASSERT_EQ((int)0, (int)metacall_load_from_memory("rs", script, sizeof(script) - 1, NULL));

	metacall_value_t *args[] = { metacall_value_create_long(1), metacall_value_create_long(2) };

	metacall_value_t *ret = metacall_rust_conversion_call("add", args, 2);
	ASSERT_NE((void *)NULL, (void *)ret);
	EXPECT_EQ((long)3, (long)metacall_value_to_long(ret));
	metacall_value_destroy(ret);

	metacall_rust_conversion_throwable(metacall_rust_conversion_call("add", args, 1), "TypeError", "expected at least 2 arguments, got 1");

	metacall_class_t *pair_class = metacall_class("Pair");
	ASSERT_NE((void *)NULL, (void *)pair_class);

	EXPECT_EQ((void *)NULL, (void *)metacall_class_new(pair_class, "pair", args, 1));

	metacall_value_destroy(args[0]);
	metacall_value_destroy(args[1]);

	metacall_destroy();
}

/* A panic inside a function is returned as a throwable instead of aborting */
TEST_F(metacall_rust_conversion_test, PanicThrowable)
{
	const char script[] =
		"pub fn boom(x: i64) -> i64 { if x > 0 { panic!(\"boom {}\", x) } x }\n";

	ASSERT_EQ((int)0, (int)metacall_initialize());

	ASSERT_EQ((int)0, (int)metacall_load_from_memory("rs", script, sizeof(script) - 1, NULL));

	metacall_value_t *args[] = { metacall_value_create_long(3) };
	metacall_rust_conversion_throwable(metacall_rust_conversion_call("boom", args, 1), "Panic", "boom 3");
	metacall_value_destroy(args[0]);

	/* The loader keeps working after the panic */
	args[0] = metacall_value_create_long(0);
	metacall_value_t *ret = metacall_rust_conversion_call("boom", args, 1);
	metacall_value_destroy(args[0]);
	ASSERT_NE((void *)NULL, (void *)ret);
	EXPECT_EQ((long)0, (long)metacall_value_to_long(ret));
	metacall_value_destroy(ret);

	metacall_destroy();
}
