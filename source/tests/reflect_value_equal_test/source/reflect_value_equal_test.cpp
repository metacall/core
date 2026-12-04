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

#include <reflect/reflect_type.h>
#include <reflect/reflect_value_type.h>

#include <cstring>
#include <limits>

class reflect_value_equal_test : public testing::Test
{
public:
};

/* Compares two values and destroys them */
static int reflect_value_equal_test_compare(struct value_type *left, struct value_type *right)
{
	int result = value_type_equal(left, right);

	value_type_destroy(left);
	value_type_destroy(right);

	return result;
}

TEST_F(reflect_value_equal_test, SameValueAndNull)
{
	struct value_type *v = value_create_int(3);

	ASSERT_NE((struct value_type *)NULL, v);

	EXPECT_EQ(0, value_type_equal(v, v));
	EXPECT_EQ(0, value_type_equal(NULL, NULL));
	EXPECT_NE(0, value_type_equal(v, NULL));
	EXPECT_NE(0, value_type_equal(NULL, v));

	value_type_destroy(v);
}

TEST_F(reflect_value_equal_test, DifferentTypes)
{
	/* The comparison is strict, values of different types are never equal */
	EXPECT_NE(0, reflect_value_equal_test_compare(value_create_int(3), value_create_long(3L)));
	EXPECT_NE(0, reflect_value_equal_test_compare(value_create_short(3), value_create_int(3)));
	EXPECT_NE(0, reflect_value_equal_test_compare(value_create_float(3.0f), value_create_double(3.0)));
	EXPECT_NE(0, reflect_value_equal_test_compare(value_create_bool(0), value_create_null()));
	EXPECT_NE(0, reflect_value_equal_test_compare(value_create_string("3", 1), value_create_int(3)));
}

TEST_F(reflect_value_equal_test, Scalars)
{
	EXPECT_EQ(0, reflect_value_equal_test_compare(value_create_bool(1), value_create_bool(1)));
	EXPECT_NE(0, reflect_value_equal_test_compare(value_create_bool(1), value_create_bool(0)));

	EXPECT_EQ(0, reflect_value_equal_test_compare(value_create_char('a'), value_create_char('a')));
	EXPECT_NE(0, reflect_value_equal_test_compare(value_create_char('a'), value_create_char('b')));

	EXPECT_EQ(0, reflect_value_equal_test_compare(value_create_short(7), value_create_short(7)));
	EXPECT_NE(0, reflect_value_equal_test_compare(value_create_short(7), value_create_short(-7)));

	EXPECT_EQ(0, reflect_value_equal_test_compare(value_create_int(3), value_create_int(3)));
	EXPECT_NE(0, reflect_value_equal_test_compare(value_create_int(3), value_create_int(4)));

	EXPECT_EQ(0, reflect_value_equal_test_compare(value_create_long(123456789L), value_create_long(123456789L)));
	EXPECT_NE(0, reflect_value_equal_test_compare(value_create_long(123456789L), value_create_long(987654321L)));

	EXPECT_EQ(0, reflect_value_equal_test_compare(value_create_float(1.5f), value_create_float(1.5f)));
	EXPECT_NE(0, reflect_value_equal_test_compare(value_create_float(1.5f), value_create_float(2.5f)));

	EXPECT_EQ(0, reflect_value_equal_test_compare(value_create_double(1.5), value_create_double(1.5)));
	EXPECT_NE(0, reflect_value_equal_test_compare(value_create_double(1.5), value_create_double(2.5)));
}

TEST_F(reflect_value_equal_test, FloatBits)
{
	/* The bits are compared, so a NaN is equal to itself and zero is different from negative zero */
	EXPECT_EQ(0, reflect_value_equal_test_compare(value_create_float(std::numeric_limits<float>::quiet_NaN()), value_create_float(std::numeric_limits<float>::quiet_NaN())));
	EXPECT_EQ(0, reflect_value_equal_test_compare(value_create_double(std::numeric_limits<double>::quiet_NaN()), value_create_double(std::numeric_limits<double>::quiet_NaN())));

	EXPECT_NE(0, reflect_value_equal_test_compare(value_create_float(0.0f), value_create_float(-0.0f)));
	EXPECT_NE(0, reflect_value_equal_test_compare(value_create_double(0.0), value_create_double(-0.0)));
}

TEST_F(reflect_value_equal_test, StringAndBuffer)
{
	static const char abc[] = { 'a', 'b', 'c' };
	static const char abd[] = { 'a', 'b', 'd' };

	EXPECT_EQ(0, reflect_value_equal_test_compare(value_create_string("abc", 3), value_create_string("abc", 3)));
	EXPECT_NE(0, reflect_value_equal_test_compare(value_create_string("abc", 3), value_create_string("abd", 3)));
	EXPECT_NE(0, reflect_value_equal_test_compare(value_create_string("ab", 2), value_create_string("abc", 3)));
	EXPECT_EQ(0, reflect_value_equal_test_compare(value_create_string("", 0), value_create_string("", 0)));

	EXPECT_EQ(0, reflect_value_equal_test_compare(value_create_buffer(abc, sizeof(abc)), value_create_buffer(abc, sizeof(abc))));
	EXPECT_NE(0, reflect_value_equal_test_compare(value_create_buffer(abc, sizeof(abc)), value_create_buffer(abd, sizeof(abd))));
	EXPECT_NE(0, reflect_value_equal_test_compare(value_create_buffer(abc, sizeof(abc)), value_create_buffer(abc, sizeof(abc) - 1)));

	/* A string and a buffer with the same bytes have different types */
	EXPECT_NE(0, reflect_value_equal_test_compare(value_create_string("abc", 3), value_create_buffer("abc", 4)));
}

TEST_F(reflect_value_equal_test, Null)
{
	EXPECT_EQ(0, reflect_value_equal_test_compare(value_create_null(), value_create_null()));
}

TEST_F(reflect_value_equal_test, Array)
{
	/* The arrays own their elements, so they are destroyed with them */
	struct value_type *left_list[] = { value_create_int(1), value_create_string("a", 1) };
	struct value_type *right_list[] = { value_create_int(1), value_create_string("a", 1) };

	EXPECT_EQ(0, reflect_value_equal_test_compare(value_create_array(left_list, 2), value_create_array(right_list, 2)));

	struct value_type *different_left[] = { value_create_int(1), value_create_string("a", 1) };
	struct value_type *different_right[] = { value_create_int(1), value_create_string("b", 1) };

	EXPECT_NE(0, reflect_value_equal_test_compare(value_create_array(different_left, 2), value_create_array(different_right, 2)));

	struct value_type *size_left[] = { value_create_int(1), value_create_int(2) };
	struct value_type *size_right[] = { value_create_int(1) };

	EXPECT_NE(0, reflect_value_equal_test_compare(value_create_array(size_left, 2), value_create_array(size_right, 1)));

	/* Nested arrays are compared recursively */
	struct value_type *inner_left[] = { value_create_double(2.5) };
	struct value_type *inner_right[] = { value_create_double(2.5) };
	struct value_type *outer_left[] = { value_create_int(1), value_create_array(inner_left, 1) };
	struct value_type *outer_right[] = { value_create_int(1), value_create_array(inner_right, 1) };

	EXPECT_EQ(0, reflect_value_equal_test_compare(value_create_array(outer_left, 2), value_create_array(outer_right, 2)));

	struct value_type *empty_left = value_create_array(NULL, 0);
	struct value_type *empty_right = value_create_array(NULL, 0);

	EXPECT_EQ(0, reflect_value_equal_test_compare(empty_left, empty_right));
}

static struct value_type *reflect_value_equal_test_pair(const char *key, int value)
{
	struct value_type *pair[] = { value_create_string(key, strlen(key)), value_create_int(value) };

	return value_create_array(pair, 2);
}

TEST_F(reflect_value_equal_test, Map)
{
	struct value_type *left_pairs[] = { reflect_value_equal_test_pair("a", 1), reflect_value_equal_test_pair("b", 2) };
	struct value_type *right_pairs[] = { reflect_value_equal_test_pair("a", 1), reflect_value_equal_test_pair("b", 2) };

	EXPECT_EQ(0, reflect_value_equal_test_compare(value_create_map(left_pairs, 2), value_create_map(right_pairs, 2)));

	struct value_type *value_left[] = { reflect_value_equal_test_pair("a", 1) };
	struct value_type *value_right[] = { reflect_value_equal_test_pair("a", 2) };

	EXPECT_NE(0, reflect_value_equal_test_compare(value_create_map(value_left, 1), value_create_map(value_right, 1)));

	/* The comparison is sensitive to the order of the pairs */
	struct value_type *order_left[] = { reflect_value_equal_test_pair("a", 1), reflect_value_equal_test_pair("b", 2) };
	struct value_type *order_right[] = { reflect_value_equal_test_pair("b", 2), reflect_value_equal_test_pair("a", 1) };

	EXPECT_NE(0, reflect_value_equal_test_compare(value_create_map(order_left, 2), value_create_map(order_right, 2)));

	/* A map and an array with the same pairs have different types */
	struct value_type *map_pairs[] = { reflect_value_equal_test_pair("a", 1) };
	struct value_type *array_pairs[] = { reflect_value_equal_test_pair("a", 1) };

	EXPECT_NE(0, reflect_value_equal_test_compare(value_create_map(map_pairs, 1), value_create_array(array_pairs, 1)));
}

TEST_F(reflect_value_equal_test, Pointer)
{
	int a = 0, b = 0;

	EXPECT_EQ(0, reflect_value_equal_test_compare(value_create_ptr(&a), value_create_ptr(&a)));
	EXPECT_NE(0, reflect_value_equal_test_compare(value_create_ptr(&a), value_create_ptr(&b)));
}

/* The rest of types are compared by the instance they point to, a copy points to the same instance */
TEST_F(reflect_value_equal_test, Class)
{
	struct value_type *point = value_create_class(class_create("Point", ACCESSOR_TYPE_STATIC, NULL, NULL));
	struct value_type *other_point = value_create_class(class_create("Point", ACCESSOR_TYPE_STATIC, NULL, NULL));

	ASSERT_NE((struct value_type *)NULL, point);
	ASSERT_NE((struct value_type *)NULL, other_point);

	EXPECT_EQ(0, reflect_value_equal_test_compare(value_type_copy(point), value_type_copy(point)));

	/* Two classes with the same name are different classes */
	EXPECT_NE(0, value_type_equal(point, other_point));

	value_type_destroy(point);
	value_type_destroy(other_point);
}

TEST_F(reflect_value_equal_test, Type)
{
	struct value_type *int_type = value_create_type(type_create(TYPE_INT, "int", NULL, NULL));
	struct value_type *other_int_type = value_create_type(type_create(TYPE_INT, "int", NULL, NULL));

	ASSERT_NE((struct value_type *)NULL, int_type);
	ASSERT_NE((struct value_type *)NULL, other_int_type);

	EXPECT_EQ(0, reflect_value_equal_test_compare(value_type_copy(int_type), value_type_copy(int_type)));

	/* Two types with the same id and name (i.e: from different loaders) are different types */
	EXPECT_NE(0, value_type_equal(int_type, other_int_type));

	value_type_destroy(int_type);
	value_type_destroy(other_int_type);
}

TEST_F(reflect_value_equal_test, Template)
{
	struct value_type *tpl = value_create_template(template_create("identity", TYPE_FUNCTION, NULL, NULL));
	struct value_type *other_tpl = value_create_template(template_create("identity", TYPE_FUNCTION, NULL, NULL));

	ASSERT_NE((struct value_type *)NULL, tpl);
	ASSERT_NE((struct value_type *)NULL, other_tpl);

	EXPECT_EQ(0, reflect_value_equal_test_compare(value_type_copy(tpl), value_type_copy(tpl)));
	EXPECT_NE(0, value_type_equal(tpl, other_tpl));

	value_type_destroy(tpl);
	value_type_destroy(other_tpl);
}

TEST_F(reflect_value_equal_test, Exception)
{
	struct value_type *ex = value_create_exception(exception_create_const("message", "label", 1, "stacktrace"));
	struct value_type *other_ex = value_create_exception(exception_create_const("message", "label", 1, "stacktrace"));

	ASSERT_NE((struct value_type *)NULL, ex);
	ASSERT_NE((struct value_type *)NULL, other_ex);

	EXPECT_EQ(0, reflect_value_equal_test_compare(value_type_copy(ex), value_type_copy(ex)));

	/* Two exceptions with the same content are different exceptions */
	EXPECT_NE(0, value_type_equal(ex, other_ex));

	value_type_destroy(ex);
	value_type_destroy(other_ex);
}
