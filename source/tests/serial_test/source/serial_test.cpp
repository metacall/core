/*
 *	Reflect Library by Parra Studios
 *	A library for provide reflection and metadata representation.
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

#include <climits>

#include <portability/portability_assert.h>

#include <serial/serial.h>

#include <log/log.h>

class serial_test : public testing::Test
{
public:
	void create_serial(const char *name, const char *extension)
	{
		struct plugin_type *s = serial_create(name);

		ASSERT_NE((struct plugin_type *)NULL, (struct plugin_type *)s);

		EXPECT_STREQ(name, serial_name(s));

		EXPECT_STREQ(extension, serial_extension(s));
	}

	const char *rapid_json_name()
	{
		return "rapid_json";
	}
	const char *rapid_json_extension()
	{
		return "json";
	}

	const char *simd_json_name()
	{
		return "simd_json";
	}
	const char *simd_json_extension()
	{
		return "json";
	}

	const char *metacall_name()
	{
		return "metacall";
	}
	const char *metacall_extension()
	{
		return "meta";
	}

	static void check_serialize(struct plugin_type *s, struct memory_allocator_type *allocator, struct value_type *v, const char *expected)
	{
		size_t size = 0;

		char *buffer = serial_serialize(s, v, &size, allocator);

		ASSERT_NE((char *)NULL, (char *)buffer);
		EXPECT_EQ((size_t)strlen(expected) + 1, (size_t)size);
		EXPECT_STREQ(expected, buffer);

		memory_allocator_deallocate(allocator, buffer);

		value_type_destroy(v);
	}

	// MetaCall Serial (proof of concept, no need to fully implement it)
	static void meta_test(const char *name, struct memory_allocator_type *allocator)
	{
		static const char hello_world[] = "hello world";
		static const size_t hello_world_length = sizeof(hello_world) - 1;

		static const char *value_names[] = {
			"true",
			"A",
			"123",
			"56464",
			"251251251",
			"13.545000f",
			"545.345300",
			hello_world,
			"05060708",
			"[244,6.800000,hello world]",
			NULL, /* TODO: Map */
#if defined(_WIN32) && defined(_MSC_VER)
	#if defined(_WIN64)
			"0x00000000000A7EF2",
	#else
			"0x000A7EF2",
	#endif
#elif defined(__MINGW32__)
	#if defined(_WIN64)
		#if defined(_UCRT)
			"00000000000A7EF2",
		#else
			"00000000000a7ef2",
		#endif
	#else
			"000a7ef2",
	#endif
#elif defined(__linux) || defined(__linux__) || \
	defined(__APPLE__) || \
	defined(__FreeBSD__) || defined(__NetBSD__) || defined(__DragonFly__) || \
	defined(__HAIKU__) || defined(__BEOS__)
			"0xa7ef2",
#else
			"<unknown>",
#endif
			NULL, /* TODO: Future */
			NULL, /* TODO: Function */
			"(null)",
			NULL, /* TODO: Class */
			NULL, /* TODO: Object */
			NULL, /* TODO: Exception */
			NULL, /* TODO: Throwable */
			NULL, /* TODO: Type */
			NULL  /* TODO: Template */
		};

		portability_static_assert((int)sizeof(value_names) / sizeof(value_names[0]) == (int)TYPE_SIZE,
			"Value names size does not match type size.");

		static const char char_array[] = {
			0x05, 0x06, 0x07, 0x08
		};

		static struct value_type *const value_list[] = {
			value_create_int(244),
			value_create_double(6.8),
			value_create_string(hello_world, hello_world_length)
		};

		static const size_t value_list_size = sizeof(value_list) / sizeof(value_list[0]);

		/* TODO: Implement map properly */
		/*
		static const char good_bye[] = "good bye";
		static const size_t good_bye_length = sizeof(good_bye) - 1;

		static const value value_map_tupla_a[] =
		{
			value_create_string(hello_world, hello_world_length),
			value_create_int(9874),
		};

		static const value value_map_tupla_b[] =
		{
			value_create_string(good_bye, good_bye_length),
			value_create_int(1111),
		};

		static const value value_map[] =
		{
			value_create_array(value_map_tupla_a, sizeof(value_map_tupla_a) / sizeof(value_map_tupla_a[0])),
			value_create_array(value_map_tupla_b, sizeof(value_map_tupla_b) / sizeof(value_map_tupla_b[0]))
		};

		static const size_t value_map_size = sizeof(value_map) / sizeof(value_map[0]);
		*/

		/* TODO: Implement class properly */
		/* klass cls = class_create(NULL, ACCESSOR_TYPE_STATIC, NULL, NULL); */

		struct value_type *value_array[] = {
			value_create_bool(1),
			value_create_char('A'),
			value_create_short(123),
			value_create_int(56464),
			value_create_long(251251251L),
			value_create_float(13.545f),
			value_create_double(545.3453),
			value_create_string(hello_world, hello_world_length),
			value_create_buffer(char_array, sizeof(char_array)),
			value_create_array(value_list, value_list_size),
			/* TODO: Implement map properly */
			NULL,
			/*
			value_create_map(value_map, value_map_size),
			*/
			value_create_ptr((void *)0x000A7EF2),
			/* TODO: Implement class properly */
			NULL,
			NULL,
			/*
			value_create_future(future_create(NULL, NULL)),
			value_create_function(function_create(NULL, 0, NULL, NULL)),
			*/
			value_create_null(),
			/* TODO: Implement class properly */
			NULL,
			NULL,
			/*
			value_create_class(cls),
			value_create_object(class_new(cls, NULL, NULL, 0)),
			*/
			/* TODO: Implement exception properly */
			NULL,
			NULL,
			/* TODO: Implement type properly */
			NULL,
			/* TODO: Implement template properly */
			NULL
		};

		portability_static_assert((int)sizeof(value_array) / sizeof(value_array[0]) == (int)TYPE_SIZE,
			"Value array size does not match type size.");

		const size_t value_names_size = sizeof(value_names) / sizeof(value_names[0]);

		struct plugin_type *s = serial_create(name);

		for (size_t iterator = 0; iterator < value_names_size; ++iterator)
		{
			/* TODO: Remove this workaround when type map and future/function stringification is implemented */
			if (value_names[iterator] != NULL)
			{
				size_t size;

				char *buffer = serial_serialize(s, value_array[iterator], &size, allocator);

				log_write("metacall", LOG_LEVEL_DEBUG, "(%s == %s)", buffer, value_names[iterator]);

				EXPECT_GT((size_t)size, (size_t)0);

				EXPECT_EQ((int)0, (int)strncmp(buffer, value_names[iterator], size - 1));

				memory_allocator_deallocate(allocator, buffer);

				value_type_destroy(value_array[iterator]);
			}
		}
	}

	static void json_test(const char *name, struct memory_allocator_type *allocator)
	{
		SCOPED_TRACE(name);

		static const char hello_world[] = "hello world";

		struct value_type *const value_list[] = {
			value_create_int(244),
			value_create_double(6.8),
			value_create_string(hello_world, sizeof(hello_world) - 1)
		};

		static const char map_index_a[] = "aaa";
		static const char map_index_b[] = "bbb";

		struct value_type *const value_map_a[] = {
			value_create_string(map_index_a, sizeof(map_index_a) - 1),
			value_create_double(3.333)
		};

		struct value_type *const value_map_b[] = {
			value_create_string(map_index_b, sizeof(map_index_b) - 1),
			value_create_double(4.5)
		};

		struct value_type *const value_map[] = {
			value_create_array(value_map_a, sizeof(value_map_a) / sizeof(value_map_a[0])),
			value_create_array(value_map_b, sizeof(value_map_b) / sizeof(value_map_b[0]))
		};

		static const size_t value_list_size = sizeof(value_list) / sizeof(value_list[0]);
		static const char value_list_str[] = "[244,6.8,\"hello world\"]";
		static const size_t value_map_size = sizeof(value_map) / sizeof(value_map[0]);
		static const char value_map_str[] = "{\"aaa\":3.333,\"bbb\":4.5}";

		static const char json_buffer_array[] = "[\"asdf\",443,3.2]";
		static const size_t json_buffer_array_size = 3;

		static const char json_buffer_map[] = "{\"abc\":9.9,\"cde\":1.5}";
		static const size_t json_buffer_map_size = 2;

		static const char json_true[] = "true";
		static const char json_number[] = "23434";
		static const char json_string[] = "\"Hello World\"";
		static const char json_string_value[] = "Hello World";

		static const char json_empty_array[] = "[]";

		size_t serialize_size = 0;

		struct plugin_type *s = serial_create(name);

		ASSERT_NE((struct plugin_type *)NULL, (struct plugin_type *)s);

		// Create value array from value list
		struct value_type *v = value_create_array(value_list, value_list_size);

		EXPECT_NE((struct value_type *)NULL, (struct value_type *)v);

		// Serialize value array into buffer
		char *buffer = serial_serialize(s, v, &serialize_size, allocator);

		EXPECT_EQ((size_t)sizeof(value_list_str), (size_t)serialize_size);
		EXPECT_NE((char *)NULL, (char *)buffer);
		EXPECT_STREQ(buffer, value_list_str);

		value_destroy(v);

		for (size_t iterator = 0; iterator < value_list_size; ++iterator)
		{
			value_destroy(value_list[iterator]);
		}

		memory_allocator_deallocate(allocator, buffer);

		// Create value map from value list map
		v = value_create_map(value_map, value_map_size);

		EXPECT_NE((struct value_type *)NULL, (struct value_type *)v);

		// Serialize value map into buffer
		buffer = serial_serialize(s, v, &serialize_size, allocator);

		EXPECT_EQ((size_t)sizeof(value_map_str), (size_t)serialize_size);
		EXPECT_NE((struct value_type *)NULL, (struct value_type *)v);
		EXPECT_STREQ(buffer, value_map_str);

		struct value_type **v_map = value_to_map(v);

		for (size_t iterator = 0; iterator < value_map_size; ++iterator)
		{
			struct value_type **tupla = value_to_array(v_map[iterator]);

			value_destroy(tupla[0]);
			value_destroy(tupla[1]);

			value_destroy(v_map[iterator]);
		}

		value_destroy(v);

		memory_allocator_deallocate(allocator, buffer);

		// Create an empty array
		v = value_create_array(NULL, 0);

		EXPECT_NE((struct value_type *)NULL, (struct value_type *)v);

		// Serialize empty array into buffer
		buffer = serial_serialize(s, v, &serialize_size, allocator);

		EXPECT_EQ((size_t)sizeof(json_empty_array), (size_t)serialize_size);
		EXPECT_NE((struct value_type *)NULL, (struct value_type *)v);
		EXPECT_STREQ(buffer, json_empty_array);

		value_destroy(v);

		memory_allocator_deallocate(allocator, buffer);

		// Deserialize json buffer array into value
		v = serial_deserialize(s, json_buffer_array, sizeof(json_buffer_array), allocator);

		EXPECT_EQ((type_id)TYPE_ARRAY, (type_id)value_type_id(v));
		EXPECT_EQ((size_t)json_buffer_array_size, (size_t)value_type_count(v));

		struct value_type **v_array = value_to_array(v);

		EXPECT_NE((struct value_type **)NULL, (struct value_type **)v_array);

		EXPECT_EQ((type_id)TYPE_STRING, (type_id)value_type_id(v_array[0]));
		EXPECT_STREQ(value_to_string(v_array[0]), "asdf");

		EXPECT_EQ((type_id)TYPE_INT, (type_id)value_type_id(v_array[1]));
		EXPECT_EQ((int)443, (int)value_to_int(v_array[1]));

		EXPECT_EQ((type_id)TYPE_DOUBLE, (type_id)value_type_id(v_array[2]));
		EXPECT_EQ((double)3.2, (double)value_to_double(v_array[2]));

		for (size_t iterator = 0; iterator < value_list_size; ++iterator)
		{
			value_destroy(v_array[iterator]);
		}

		value_destroy(v);

		// Deserialize json buffer map into value
		v = serial_deserialize(s, json_buffer_map, sizeof(json_buffer_map), allocator);

		EXPECT_EQ((type_id)TYPE_MAP, (type_id)value_type_id(v));
		EXPECT_EQ((size_t)json_buffer_map_size, (size_t)value_type_count(v));

		v_map = value_to_map(v);

		EXPECT_NE((struct value_type **)NULL, (struct value_type **)v_map);

		EXPECT_EQ((type_id)TYPE_ARRAY, (type_id)value_type_id(v_map[0]));
		EXPECT_EQ((type_id)TYPE_ARRAY, (type_id)value_type_id(v_map[1]));

		struct value_type **tupla = value_to_array(v_map[0]);

		EXPECT_EQ((type_id)TYPE_STRING, (type_id)value_type_id(tupla[0]));
		EXPECT_STREQ(value_to_string(tupla[0]), "abc");

		EXPECT_EQ((type_id)TYPE_DOUBLE, (type_id)value_type_id(tupla[1]));
		EXPECT_EQ((double)9.9, (double)value_to_double(tupla[1]));

		value_destroy(tupla[0]);
		value_destroy(tupla[1]);

		value_destroy(v_map[0]);

		tupla = value_to_array(v_map[1]);

		EXPECT_EQ((type_id)TYPE_STRING, (type_id)value_type_id(tupla[0]));
		EXPECT_STREQ(value_to_string(tupla[0]), "cde");

		EXPECT_EQ((type_id)TYPE_DOUBLE, (type_id)value_type_id(tupla[1]));
		EXPECT_EQ((double)1.5, (double)value_to_double(tupla[1]));

		value_destroy(tupla[0]);
		value_destroy(tupla[1]);

		value_destroy(v_map[1]);

		value_destroy(v);

		// Deserialize json boolean primitive type into value
		v = serial_deserialize(s, json_true, sizeof(json_true), allocator);

		EXPECT_EQ((type_id)TYPE_BOOL, (type_id)value_type_id(v));
		EXPECT_EQ((size_t)sizeof(boolean), (size_t)value_type_size(v));
		EXPECT_EQ((boolean)1L, (boolean)value_to_bool(v));

		value_destroy(v);

		// Deserialize json number primitive type into value
		v = serial_deserialize(s, json_number, sizeof(json_number), allocator);

		EXPECT_EQ((type_id)TYPE_INT, (type_id)value_type_id(v));
		EXPECT_EQ((size_t)sizeof(int), (size_t)value_type_size(v));
		EXPECT_EQ((int)23434, (int)value_to_int(v));

		value_destroy(v);

		// Deserialize json string primitive type into value
		v = serial_deserialize(s, json_string, sizeof(json_string), allocator);

		EXPECT_EQ((type_id)TYPE_STRING, (type_id)value_type_id(v));
		EXPECT_EQ((size_t)sizeof(json_string_value), (size_t)value_type_size(v));
		EXPECT_EQ((int)0, (int)strncmp(value_to_string(v), json_string_value, sizeof(json_string_value) - 1));

		value_destroy(v);

		// Regression: unsigned int > INT_MAX must not silently corrupt to a negative number.
		// 3,000,000,000 fits in uint32 but not int32. Previously the unguarded cast
		// returned -1,294,967,296 with no error. Now it must either round-trip as a long
		// (on platforms where long is wide enough) or return NULL.
		{
			static const char json_uint_overflow[] = "3000000000";

			v = serial_deserialize(s, json_uint_overflow, sizeof(json_uint_overflow), allocator);

#if LONG_MAX >= 3000000000L
			EXPECT_NE((struct value_type *)NULL, (struct value_type *)v);
			EXPECT_EQ((type_id)TYPE_LONG, (type_id)value_type_id(v));
			EXPECT_EQ((long)3000000000L, (long)value_to_long(v));
			value_destroy(v);
#else
			/* On 32-bit platforms long cannot hold this value; expect a throwable error value */
			EXPECT_NE((struct value_type *)NULL, (struct value_type *)v);
			EXPECT_EQ((type_id)TYPE_THROWABLE, (type_id)value_type_id(v));
			value_type_destroy(v);
#endif
		}

		// Regression: uint64 > LONG_MAX must return a throwable, not a silently wrapped value.
		// UINT64_MAX (18446744073709551615) cannot be represented in any MetaCall integer
		// type; returning corrupt data here is worse than a clean exception.
		{
			static const char json_uint64_overflow[] = "18446744073709551615";

			v = serial_deserialize(s, json_uint64_overflow, sizeof(json_uint64_overflow), allocator);

			EXPECT_NE((struct value_type *)NULL, (struct value_type *)v);
			EXPECT_EQ((type_id)TYPE_THROWABLE, (type_id)value_type_id(v));
			value_type_destroy(v);
		}
		// Floating point numbers must be always deserialized as double, without precision loss
		{
			static const char json_doubles[] = "[3.2,6.8,4.5,1e300,-0.1]";
			static const double doubles[] = { 3.2, 6.8, 4.5, 1e300, -0.1 };
			static const size_t doubles_size = sizeof(doubles) / sizeof(doubles[0]);

			v = serial_deserialize(s, json_doubles, sizeof(json_doubles), allocator);

			ASSERT_NE((struct value_type *)NULL, (struct value_type *)v);
			EXPECT_EQ((type_id)TYPE_ARRAY, (type_id)value_type_id(v));
			EXPECT_EQ((size_t)doubles_size, (size_t)value_type_count(v));

			v_array = value_to_array(v);

			for (size_t iterator = 0; iterator < doubles_size; ++iterator)
			{
				EXPECT_EQ((type_id)TYPE_DOUBLE, (type_id)value_type_id(v_array[iterator]));
				EXPECT_EQ((double)doubles[iterator], (double)value_to_double(v_array[iterator]));
			}

			value_type_destroy(v);
		}

		// Integers exceeding 64 bits must be deserialized as double
		{
			static const char json_big_int[] = "18446744073709551616000";

			v = serial_deserialize(s, json_big_int, sizeof(json_big_int), allocator);

			ASSERT_NE((struct value_type *)NULL, (struct value_type *)v);
			EXPECT_EQ((type_id)TYPE_DOUBLE, (type_id)value_type_id(v));
			EXPECT_EQ((double)18446744073709551616000.0, (double)value_to_double(v));

			value_destroy(v);
		}

		// Buffer bytes must be serialized as unsigned values independently of the signedness of char
		{
			static const char buffer_data[] = { 0x01, 0x7F, (char)0x80, (char)0xFF };
			static const char json_buffer[] = "{\"data\":[1,127,128,255],\"length\":4}";

			check_serialize(s, allocator, value_create_buffer(buffer_data, sizeof(buffer_data)), json_buffer);
		}

		// Primitive types serialization
		{
			static const char json_string_escape[] = "\"a\\\"b\\\\c\\nd\\te\"";
			static const char string_escape[] = "a\"b\\c\nd\te";

			check_serialize(s, allocator, value_create_bool(0L), "false");
			check_serialize(s, allocator, value_create_char('A'), "\"A\"");
			check_serialize(s, allocator, value_create_short(-123), "-123");
			check_serialize(s, allocator, value_create_int(INT_MIN), "-2147483648");
			check_serialize(s, allocator, value_create_float(4.5f), "4.5");
			check_serialize(s, allocator, value_create_double(1.0), "1.0");
			check_serialize(s, allocator, value_create_double(-0.1), "-0.1");
			check_serialize(s, allocator, value_create_string(string_escape, sizeof(string_escape) - 1), json_string_escape);
			check_serialize(s, allocator, value_create_null(), "null");
#if LONG_MAX >= 5000000000L
			check_serialize(s, allocator, value_create_long(5000000000L), "5000000000");
#endif
		}

		// Deserialize a document whose end is placed just before a page boundary, and in the middle
		// of a page, in order to test that the input is read properly independently of its position
		{
			static const char json_page[] = "{\"abc\":[1,2,3],\"def\":\"ghi\"}";
			static const size_t page_size = 4096;
			static const size_t offsets[] = { page_size - sizeof(json_page), page_size / 2, page_size - sizeof(json_page) - 1 };

			char *page = static_cast<char *>(malloc(page_size * 3));

			ASSERT_NE((char *)NULL, (char *)page);

			char *aligned_page = reinterpret_cast<char *>((reinterpret_cast<uintptr_t>(page) + page_size - 1) & ~(uintptr_t)(page_size - 1));

			for (size_t iterator = 0; iterator < sizeof(offsets) / sizeof(offsets[0]); ++iterator)
			{
				char *json = aligned_page + offsets[iterator];

				memcpy(json, json_page, sizeof(json_page));

				v = serial_deserialize(s, json, sizeof(json_page), allocator);

				ASSERT_NE((struct value_type *)NULL, (struct value_type *)v);
				EXPECT_EQ((type_id)TYPE_MAP, (type_id)value_type_id(v));
				EXPECT_EQ((size_t)2, (size_t)value_type_count(v));

				value_type_destroy(v);
			}

			free(page);
		}
	}
};

TEST_F(serial_test, DefaultConstructor)
{
	EXPECT_EQ((int)0, (int)log_configure("metacall",
						  log_policy_format_text(),
						  log_policy_schedule_sync(),
						  log_policy_storage_sequential(),
						  log_policy_stream_stdio(stdout)));

	// Create allocator
	struct memory_allocator_type *allocator = memory_allocator_std(&malloc, &realloc, &free);

	EXPECT_NE((struct memory_allocator_type *)NULL, (struct memory_allocator_type *)allocator);

	// Initialize serial
	EXPECT_EQ((int)0, (int)serial_initialize());

	struct
	{
		const char *name;
		const char *extension;
		void (*run)(const char *, struct memory_allocator_type *);
	} serial_tests[] = {
#if defined(OPTION_BUILD_SERIALS_METACALL)
		{ metacall_name(), metacall_extension(), &serial_test::meta_test },
#endif
#if defined(OPTION_BUILD_SERIALS_RAPID_JSON)
		{ rapid_json_name(), rapid_json_extension(), &serial_test::json_test },
#endif
#if defined(OPTION_BUILD_SERIALS_SIMD_JSON)
		{ simd_json_name(), simd_json_extension(), &serial_test::json_test },
#endif
	};

	// Create serials
	for (const auto &serial_test : serial_tests)
	{
		create_serial(serial_test.name, serial_test.extension);
	}

	// Run tests
	for (const auto &serial_test : serial_tests)
	{
		serial_test.run(serial_test.name, allocator);
	}

	// Clear serials
	for (const auto &serial_test : serial_tests)
	{
		EXPECT_EQ((int)0, (int)serial_clear(serial_create(serial_test.name)));
	}

	// Destroy serial
	serial_destroy();

	// Destroy allocator
	memory_allocator_destroy(allocator);
}

TEST_F(serial_test, MetaCallDeserializeBoundedTokens)
{
#if defined(OPTION_BUILD_SERIALS_METACALL)
	EXPECT_EQ((int)0, (int)log_configure("metacall",
						  log_policy_format_text(),
						  log_policy_schedule_sync(),
						  log_policy_storage_sequential(),
						  log_policy_stream_stdio(stdout)));

	struct memory_allocator_type *allocator = memory_allocator_std(&malloc, &realloc, &free);

	ASSERT_NE((struct memory_allocator_type *)NULL, (struct memory_allocator_type *)allocator);

	EXPECT_EQ((int)0, (int)serial_initialize());

	struct plugin_type *s = serial_create(metacall_name());

	ASSERT_NE((struct plugin_type *)NULL, (struct plugin_type *)s);

	// A long literal that does not fit the internal buffer must be rejected, not copied over it
	{
		static const char overlong[] = "123456789012345678901234567890L";

		struct value_type *v = serial_deserialize(s, overlong, sizeof(overlong) - 1, allocator);

		if (v != NULL)
		{
			EXPECT_NE((type_id)TYPE_LONG, value_type_id(v));

			value_type_destroy(v);
		}
	}

	// Tokens are parsed from the length, so a buffer without a terminator is safe
	{
		char *buffer = (char *)malloc(2);

		ASSERT_NE((char *)NULL, buffer);

		buffer[0] = '4';
		buffer[1] = '2';

		struct value_type *v = serial_deserialize(s, buffer, 2, allocator);

		ASSERT_NE((struct value_type *)NULL, v);

		EXPECT_EQ((type_id)TYPE_INT, value_type_id(v));
		EXPECT_EQ(42, value_to_int(v));

		value_type_destroy(v);
		free(buffer);
	}

	// A long that fits still deserializes as a long
	{
		static const char literal[] = "42L";

		struct value_type *v = serial_deserialize(s, literal, sizeof(literal) - 1, allocator);

		ASSERT_NE((struct value_type *)NULL, v);

		EXPECT_EQ((type_id)TYPE_LONG, value_type_id(v));
		EXPECT_EQ(42L, value_to_long(v));

		value_type_destroy(v);
	}

	serial_destroy();

	memory_allocator_destroy(allocator);
#else
	GTEST_SKIP() << "MetaCall serial is not built";
#endif
}
