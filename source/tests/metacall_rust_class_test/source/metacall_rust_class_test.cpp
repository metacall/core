/*
 *	Loader Library by Parra Studios
 *	A plugin for loading rust code at run-time into a process.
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

#include <cstring>

/* Checks that the value is a throwable with the label of the error and a message which contains @message */
static void metacall_rust_class_throwable(metacall_value_t *v, const char *label, const char *message)
{
	ASSERT_NE((void *)NULL, (void *)v);
	ASSERT_EQ((enum metacall_value_id)METACALL_THROWABLE, (enum metacall_value_id)metacall_value_id(v));

	metacall_error_t ex;

	ASSERT_EQ((int)0, (int)metacall_error_from_value(v, &ex));
	EXPECT_STREQ(label, ex.label);
	EXPECT_NE((const char *)NULL, (const char *)strstr(ex.message, message)) << ex.message;

	metacall_value_destroy(v);
}

class metacall_rust_class_test : public testing::Test
{
protected:
};

TEST_F(metacall_rust_class_test, DefaultConstructor)
{
	const char *rs_scripts[] = {
		"class.rs"
	};

	ASSERT_EQ((int)0, (int)metacall_initialize());

	EXPECT_EQ((int)0, (int)metacall_load_from_file("rs", rs_scripts, sizeof(rs_scripts) / sizeof(rs_scripts[0]), NULL));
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
	{
		metacall_class_t *book_class = metacall_class("Book");
		ASSERT_NE((void *)NULL, (void *)book_class);

		metacall_value_t *ret_value = metacallv_class(book_class, "get_number", metacall_null_args, 0);

		ASSERT_EQ((enum metacall_value_id)METACALL_INT, (enum metacall_value_id)metacall_value_id(ret_value));
		ASSERT_EQ((int)123, (int)metacall_value_to_int(ret_value));
		metacall_value_destroy(ret_value);
	}
	{
		metacall_class_t *book_class = metacall_class("Book");
		ASSERT_NE((void *)NULL, (void *)book_class);

		metacall_value_t *constructor_params[] = {
			metacall_value_create_int(111) // param1
		};
		metacall_value_t *new_object_v = metacall_class_new(book_class, "book_one", constructor_params, sizeof(constructor_params) / sizeof(constructor_params[0]));
		metacall_value_destroy(constructor_params[0]);
		metacall_object_t *new_object = metacall_value_to_object(new_object_v);

		metacall_value_t *ret = metacallv_object(new_object, "get_price", metacall_null_args, 0);
		ASSERT_EQ((enum metacall_value_id)METACALL_INT, (enum metacall_value_id)metacall_value_id(ret));
		ASSERT_EQ((int)111, (int)metacall_value_to_int(ret));

		metacall_value_t *param2 = metacall_object_get(new_object, "price");
		ASSERT_EQ((enum metacall_value_id)METACALL_INT, (enum metacall_value_id)metacall_value_id(param2));
		ASSERT_EQ((int)111, (int)metacall_value_to_int(param2));

		metacall_value_destroy(param2);

		metacall_value_t *int_value = metacall_value_create_int(100);
		int retcode = metacall_object_set(new_object, "price", int_value);
		metacall_value_destroy(int_value);
		ASSERT_EQ((int)0, int(retcode));

		param2 = metacall_object_get(new_object, "price");
		ASSERT_EQ((enum metacall_value_id)METACALL_INT, (enum metacall_value_id)metacall_value_id(param2));
		ASSERT_EQ((int)100, (int)metacall_value_to_int(param2));
		metacall_value_destroy(param2);

		/* The receiver must not be part of the signature, otherwise the arguments are casted to the type of the previous parameter */
		metacall_value_t *total_args[] = {
			metacall_value_create_int(2),
			metacall_value_create_double(0.5)
		};
		metacall_value_t *total = metacallv_object(new_object, "total", total_args, sizeof(total_args) / sizeof(total_args[0]));
		metacall_value_destroy(total_args[0]);
		metacall_value_destroy(total_args[1]);
		ASSERT_EQ((enum metacall_value_id)METACALL_DOUBLE, (enum metacall_value_id)metacall_value_id(total));
		EXPECT_EQ((double)199.5, (double)metacall_value_to_double(total));
		metacall_value_destroy(total);

		metacall_value_destroy(new_object_v);
		metacall_value_destroy(ret);
	}

	metacall_destroy();
}

/* The fields whose type is a struct are child objects of the object, they view the field of the parent */
TEST_F(metacall_rust_class_test, ObjectAttribute)
{
	const char script[] =
		"#[derive(Clone)]\n"
		"pub struct Leaf { pub x: i32 }\n"
		"impl Leaf {\n"
		"    pub fn new(x: i32) -> Self { Leaf { x } }\n"
		"}\n"
		"#[derive(Clone)]\n"
		"pub struct Inner { pub value: i32, pub leaf: Leaf }\n"
		"impl Inner {\n"
		"    pub fn new(value: i32) -> Self { Inner { value, leaf: Leaf { x: value } } }\n"
		"    pub fn double(&self) -> i32 { self.value * 2 }\n"
		"}\n"
		"pub struct Outer { pub id: i32, pub inner: Inner }\n"
		"impl Outer {\n"
		"    pub fn new(id: i32, value: i32) -> Self { Outer { id, inner: Inner::new(value) } }\n"
		"    pub fn inner_value(&self) -> i32 { self.inner.value }\n"
		"    pub fn leaf_x(&self) -> i32 { self.inner.leaf.x }\n"
		"}\n";

	ASSERT_EQ((int)0, (int)metacall_initialize());

	ASSERT_EQ((int)0, (int)metacall_load_from_memory("rs", script, sizeof(script) - 1, NULL));

	metacall_class_t *outer_class = metacall_class("Outer");
	ASSERT_NE((void *)NULL, (void *)outer_class);

	metacall_class_t *inner_class = metacall_class("Inner");
	ASSERT_NE((void *)NULL, (void *)inner_class);

	metacall_value_t *outer_args[] = {
		metacall_value_create_int(1),
		metacall_value_create_int(5)
	};

	metacall_value_t *outer_v = metacall_class_new(outer_class, "outer", outer_args, sizeof(outer_args) / sizeof(outer_args[0]));

	metacall_value_destroy(outer_args[0]);
	metacall_value_destroy(outer_args[1]);

	ASSERT_NE((void *)NULL, (void *)outer_v);
	ASSERT_EQ((enum metacall_value_id)METACALL_OBJECT, (enum metacall_value_id)metacall_value_id(outer_v));

	metacall_object_t *outer = metacall_value_to_object(outer_v);

	/* The field is an object of its class */
	metacall_value_t *inner_v = metacall_object_get(outer, "inner");
	ASSERT_NE((void *)NULL, (void *)inner_v);
	ASSERT_EQ((enum metacall_value_id)METACALL_OBJECT, (enum metacall_value_id)metacall_value_id(inner_v));

	metacall_object_t *inner = metacall_value_to_object(inner_v);

	metacall_value_t *ret = metacall_object_get(inner, "value");
	ASSERT_EQ((enum metacall_value_id)METACALL_INT, (enum metacall_value_id)metacall_value_id(ret));
	EXPECT_EQ((int)5, (int)metacall_value_to_int(ret));
	metacall_value_destroy(ret);

	ret = metacallv_object(inner, "double", metacall_null_args, 0);
	ASSERT_EQ((enum metacall_value_id)METACALL_INT, (enum metacall_value_id)metacall_value_id(ret));
	EXPECT_EQ((int)10, (int)metacall_value_to_int(ret));
	metacall_value_destroy(ret);

	/* The child object is the same each time */
	metacall_value_t *inner_again_v = metacall_object_get(outer, "inner");
	EXPECT_EQ((void *)inner, (void *)metacall_value_to_object(inner_again_v));
	metacall_value_destroy(inner_again_v);

	/* The child object views the field, setting it modifies the parent */
	metacall_value_t *int_value = metacall_value_create_int(7);
	EXPECT_EQ((int)0, (int)metacall_object_set(inner, "value", int_value));
	metacall_value_destroy(int_value);

	ret = metacallv_object(outer, "inner_value", metacall_null_args, 0);
	EXPECT_EQ((int)7, (int)metacall_value_to_int(ret));
	metacall_value_destroy(ret);

	/* Nested child objects (outer.inner.leaf) */
	metacall_value_t *leaf_v = metacall_object_get(inner, "leaf");
	ASSERT_EQ((enum metacall_value_id)METACALL_OBJECT, (enum metacall_value_id)metacall_value_id(leaf_v));

	metacall_object_t *leaf = metacall_value_to_object(leaf_v);

	ret = metacall_object_get(leaf, "x");
	EXPECT_EQ((int)5, (int)metacall_value_to_int(ret));
	metacall_value_destroy(ret);

	int_value = metacall_value_create_int(3);
	EXPECT_EQ((int)0, (int)metacall_object_set(leaf, "x", int_value));
	metacall_value_destroy(int_value);

	ret = metacallv_object(outer, "leaf_x", metacall_null_args, 0);
	EXPECT_EQ((int)3, (int)metacall_value_to_int(ret));
	metacall_value_destroy(ret);

	metacall_value_destroy(leaf_v);

	/* Setting the field with an object clones its value into the field */
	metacall_value_t *new_inner_args[] = {
		metacall_value_create_int(9)
	};

	metacall_value_t *new_inner_v = metacall_class_new(inner_class, "new_inner", new_inner_args, sizeof(new_inner_args) / sizeof(new_inner_args[0]));

	metacall_value_destroy(new_inner_args[0]);

	ASSERT_NE((void *)NULL, (void *)new_inner_v);

	EXPECT_EQ((int)0, (int)metacall_object_set(outer, "inner", new_inner_v));

	ret = metacallv_object(outer, "inner_value", metacall_null_args, 0);
	EXPECT_EQ((int)9, (int)metacall_value_to_int(ret));
	metacall_value_destroy(ret);

	/* The child object shows the new value */
	ret = metacall_object_get(inner, "value");
	EXPECT_EQ((int)9, (int)metacall_value_to_int(ret));
	metacall_value_destroy(ret);

	/* The field has a copy, modifying the object used for setting it does not modify the field */
	int_value = metacall_value_create_int(11);
	EXPECT_EQ((int)0, (int)metacall_object_set(metacall_value_to_object(new_inner_v), "value", int_value));
	metacall_value_destroy(int_value);

	ret = metacallv_object(outer, "inner_value", metacall_null_args, 0);
	EXPECT_EQ((int)9, (int)metacall_value_to_int(ret));
	metacall_value_destroy(ret);

	metacall_value_destroy(new_inner_v);

	/* The field only accepts objects of its class */
	int_value = metacall_value_create_int(1);
	EXPECT_NE((int)0, (int)metacall_object_set(outer, "inner", int_value));
	metacall_value_destroy(int_value);

	/* The field only accepts objects whose value has the type of the field (Outer is not Inner) */
	EXPECT_NE((int)0, (int)metacall_object_set(outer, "inner", outer_v));

	/* The child object keeps the value alive after destroying the parent */
	metacall_value_destroy(outer_v);

	ret = metacall_object_get(inner, "value");
	EXPECT_EQ((int)9, (int)metacall_value_to_int(ret));
	metacall_value_destroy(ret);

	metacall_value_destroy(inner_v);

	metacall_destroy();
}

/* The functions and methods which return a struct return an object of its class */
TEST_F(metacall_rust_class_test, ObjectReturn)
{
	const char script[] =
		"#[derive(Clone)]\n"
		"pub struct Inner { pub value: i32 }\n"
		"impl Inner {\n"
		"    pub fn new(value: i32) -> Self { Inner { value } }\n"
		"    pub fn doubled(&self) -> Inner { Inner { value: self.value * 2 } }\n"
		"    pub fn make(value: i32) -> Inner { Inner { value } }\n"
		"}\n"
		"pub struct Outer { pub inner: Inner }\n"
		"impl Outer {\n"
		"    pub fn new(value: i32) -> Self { Outer { inner: Inner::new(value) } }\n"
		"    pub fn get_inner(&self) -> Inner { self.inner.clone() }\n"
		"    pub fn inner_value(&self) -> i32 { self.inner.value }\n"
		"}\n"
		"pub fn make_inner(value: i32) -> Inner { Inner { value } }\n"
		"pub fn make_outer(value: i32) -> Outer { Outer::new(value) }\n";

	ASSERT_EQ((int)0, (int)metacall_initialize());

	ASSERT_EQ((int)0, (int)metacall_load_from_memory("rs", script, sizeof(script) - 1, NULL));

	/* Function returning a struct */
	metacall_value_t *args[] = {
		metacall_value_create_int(3)
	};

	metacall_value_t *inner_v = metacallv_s("make_inner", args, 1);

	ASSERT_NE((void *)NULL, (void *)inner_v);
	ASSERT_EQ((enum metacall_value_id)METACALL_OBJECT, (enum metacall_value_id)metacall_value_id(inner_v));

	metacall_object_t *inner = metacall_value_to_object(inner_v);

	metacall_value_t *ret = metacall_object_get(inner, "value");
	EXPECT_EQ((int)3, (int)metacall_value_to_int(ret));
	metacall_value_destroy(ret);

	/* Method returning a struct */
	metacall_value_t *doubled_v = metacallv_object(inner, "doubled", metacall_null_args, 0);
	ASSERT_NE((void *)NULL, (void *)doubled_v);
	ASSERT_EQ((enum metacall_value_id)METACALL_OBJECT, (enum metacall_value_id)metacall_value_id(doubled_v));

	ret = metacall_object_get(metacall_value_to_object(doubled_v), "value");
	EXPECT_EQ((int)6, (int)metacall_value_to_int(ret));
	metacall_value_destroy(ret);

	/* The returned object is a new value, the receiver is not modified */
	ret = metacall_object_get(inner, "value");
	EXPECT_EQ((int)3, (int)metacall_value_to_int(ret));
	metacall_value_destroy(ret);

	metacall_value_destroy(doubled_v);
	metacall_value_destroy(inner_v);

	/* Static method returning a struct */
	metacall_class_t *inner_class = metacall_class("Inner");
	ASSERT_NE((void *)NULL, (void *)inner_class);

	metacall_value_t *made_v = metacallv_class(inner_class, "make", args, 1);
	ASSERT_NE((void *)NULL, (void *)made_v);
	ASSERT_EQ((enum metacall_value_id)METACALL_OBJECT, (enum metacall_value_id)metacall_value_id(made_v));

	ret = metacallv_object(metacall_value_to_object(made_v), "doubled", metacall_null_args, 0);
	ASSERT_EQ((enum metacall_value_id)METACALL_OBJECT, (enum metacall_value_id)metacall_value_id(ret));
	metacall_value_t *value = metacall_object_get(metacall_value_to_object(ret), "value");
	EXPECT_EQ((int)6, (int)metacall_value_to_int(value));
	metacall_value_destroy(value);
	metacall_value_destroy(ret);

	metacall_value_destroy(made_v);

	/* The returned object has the child objects of its fields */
	metacall_value_t *outer_v = metacallv_s("make_outer", args, 1);
	ASSERT_NE((void *)NULL, (void *)outer_v);
	ASSERT_EQ((enum metacall_value_id)METACALL_OBJECT, (enum metacall_value_id)metacall_value_id(outer_v));

	metacall_object_t *outer = metacall_value_to_object(outer_v);

	metacall_value_t *child_v = metacall_object_get(outer, "inner");
	ASSERT_EQ((enum metacall_value_id)METACALL_OBJECT, (enum metacall_value_id)metacall_value_id(child_v));

	metacall_value_t *int_value = metacall_value_create_int(5);
	EXPECT_EQ((int)0, (int)metacall_object_set(metacall_value_to_object(child_v), "value", int_value));
	metacall_value_destroy(int_value);

	ret = metacallv_object(outer, "inner_value", metacall_null_args, 0);
	EXPECT_EQ((int)5, (int)metacall_value_to_int(ret));
	metacall_value_destroy(ret);

	/* A method returning a field returns a copy of it, not the child object */
	metacall_value_t *copy_v = metacallv_object(outer, "get_inner", metacall_null_args, 0);
	ASSERT_EQ((enum metacall_value_id)METACALL_OBJECT, (enum metacall_value_id)metacall_value_id(copy_v));
	EXPECT_NE((void *)metacall_value_to_object(child_v), (void *)metacall_value_to_object(copy_v));

	int_value = metacall_value_create_int(8);
	EXPECT_EQ((int)0, (int)metacall_object_set(metacall_value_to_object(copy_v), "value", int_value));
	metacall_value_destroy(int_value);

	ret = metacallv_object(outer, "inner_value", metacall_null_args, 0);
	EXPECT_EQ((int)5, (int)metacall_value_to_int(ret));
	metacall_value_destroy(ret);

	metacall_value_destroy(copy_v);
	metacall_value_destroy(child_v);
	metacall_value_destroy(outer_v);

	metacall_value_destroy(args[0]);

	metacall_destroy();
}

/* The arguments whose type is a struct take the value of an object of its class: by value it is cloned, by reference it is borrowed */
TEST_F(metacall_rust_class_test, ObjectArgument)
{
	const char script[] =
		"#[derive(Clone)]\n"
		"pub struct Inner { pub value: i32 }\n"
		"impl Inner {\n"
		"    pub fn new(value: i32) -> Self { Inner { value } }\n"
		"    pub fn sum(a: &Inner, b: &Inner) -> i32 { a.value + b.value }\n"
		"}\n"
		"pub struct Outer { pub inner: Inner }\n"
		"impl Outer {\n"
		"    pub fn new(inner: Inner) -> Self { Outer { inner } }\n"
		"    pub fn add_to(&self, other: &Inner) -> i32 { self.inner.value + other.value }\n"
		"    pub fn touch(&self, other: &mut Inner) -> i32 { other.value += 1; other.value }\n"
		"    pub fn inner_value(&self) -> i32 { self.inner.value }\n"
		"}\n"
		"pub fn bump(mut inner: Inner) -> i32 { inner.value += 1; inner.value }\n"
		"pub fn read(inner: &Inner) -> i32 { inner.value }\n"
		"pub fn increment(inner: &mut Inner, amount: i32) -> i32 { inner.value += amount; inner.value }\n"
		"pub fn assign(dst: &mut Inner, src: &Inner) -> i32 { dst.value = src.value; dst.value }\n"
		"pub fn assign_from(src: &Inner, dst: &mut Inner) -> i32 { dst.value = src.value; dst.value }\n";

	ASSERT_EQ((int)0, (int)metacall_initialize());

	ASSERT_EQ((int)0, (int)metacall_load_from_memory("rs", script, sizeof(script) - 1, NULL));

	metacall_class_t *inner_class = metacall_class("Inner");
	ASSERT_NE((void *)NULL, (void *)inner_class);

	metacall_class_t *outer_class = metacall_class("Outer");
	ASSERT_NE((void *)NULL, (void *)outer_class);

	metacall_value_t *inner_args[] = {
		metacall_value_create_int(3)
	};

	metacall_value_t *inner_v = metacall_class_new(inner_class, "inner", inner_args, 1);
	metacall_value_destroy(inner_args[0]);
	ASSERT_NE((void *)NULL, (void *)inner_v);

	metacall_object_t *inner = metacall_value_to_object(inner_v);

	/* By value the value is cloned, the object of the caller is not modified */
	metacall_value_t *args[] = { inner_v };
	metacall_value_t *ret = metacallv_s("bump", args, 1);
	ASSERT_NE((void *)NULL, (void *)ret);
	EXPECT_EQ((int)4, (int)metacall_value_to_int(ret));
	metacall_value_destroy(ret);

	metacall_value_t *value = metacall_object_get(inner, "value");
	EXPECT_EQ((int)3, (int)metacall_value_to_int(value));
	metacall_value_destroy(value);

	/* By reference the value is borrowed */
	ret = metacallv_s("read", args, 1);
	ASSERT_NE((void *)NULL, (void *)ret);
	EXPECT_EQ((int)3, (int)metacall_value_to_int(ret));
	metacall_value_destroy(ret);

	/* By mutable reference the object of the caller is modified */
	metacall_value_t *increment_args[] = { inner_v, metacall_value_create_int(5) };
	ret = metacallv_s("increment", increment_args, 2);
	ASSERT_NE((void *)NULL, (void *)ret);
	EXPECT_EQ((int)8, (int)metacall_value_to_int(ret));
	metacall_value_destroy(ret);
	metacall_value_destroy(increment_args[1]);

	value = metacall_object_get(inner, "value");
	EXPECT_EQ((int)8, (int)metacall_value_to_int(value));
	metacall_value_destroy(value);

	/* Static method with two references to the same object */
	metacall_value_t *sum_args[] = { inner_v, inner_v };
	ret = metacallv_class(inner_class, "sum", sum_args, 2);
	ASSERT_NE((void *)NULL, (void *)ret);
	EXPECT_EQ((int)16, (int)metacall_value_to_int(ret));
	metacall_value_destroy(ret);

	/* The same object borrowed mutably and immutably in the same call is a borrow conflict, in both
	 * orders of the arguments, it returns a throwable without modifying it */
	metacall_value_t *alias_args[] = { inner_v, inner_v };
	metacall_rust_class_throwable(metacallv_s("assign", alias_args, 2), "BorrowError", "argument 1: the object is already borrowed mutably");
	metacall_rust_class_throwable(metacallv_s("assign_from", alias_args, 2), "BorrowError", "argument 1: the object is already borrowed");

	value = metacall_object_get(inner, "value");
	EXPECT_EQ((int)8, (int)metacall_value_to_int(value));
	metacall_value_destroy(value);

	/* With different objects the borrows do not conflict */
	metacall_value_t *source_args[] = {
		metacall_value_create_int(20)
	};

	metacall_value_t *source_v = metacall_class_new(inner_class, "source", source_args, 1);
	metacall_value_destroy(source_args[0]);
	ASSERT_NE((void *)NULL, (void *)source_v);

	metacall_value_t *assign_args[] = { source_v, inner_v };
	ret = metacallv_s("assign", assign_args, 2);
	ASSERT_NE((void *)NULL, (void *)ret);
	EXPECT_EQ((int)8, (int)metacall_value_to_int(ret));
	metacall_value_destroy(ret);

	value = metacall_object_get(metacall_value_to_object(source_v), "value");
	EXPECT_EQ((int)8, (int)metacall_value_to_int(value));
	metacall_value_destroy(value);
	metacall_value_destroy(source_v);

	/* Constructor taking a struct by value, the field has a copy */
	metacall_value_t *outer_v = metacall_class_new(outer_class, "outer", args, 1);
	ASSERT_NE((void *)NULL, (void *)outer_v);

	metacall_object_t *outer = metacall_value_to_object(outer_v);

	increment_args[1] = metacall_value_create_int(1);
	ret = metacallv_s("increment", increment_args, 2);
	EXPECT_EQ((int)9, (int)metacall_value_to_int(ret));
	metacall_value_destroy(ret);
	metacall_value_destroy(increment_args[1]);

	ret = metacallv_object(outer, "inner_value", metacall_null_args, 0);
	EXPECT_EQ((int)8, (int)metacall_value_to_int(ret));
	metacall_value_destroy(ret);

	/* Method taking a reference */
	ret = metacallv_object(outer, "add_to", args, 1);
	ASSERT_NE((void *)NULL, (void *)ret);
	EXPECT_EQ((int)17, (int)metacall_value_to_int(ret));
	metacall_value_destroy(ret);

	/* A child object passed by mutable reference modifies its parent */
	metacall_value_t *child_v = metacall_object_get(outer, "inner");
	ASSERT_EQ((enum metacall_value_id)METACALL_OBJECT, (enum metacall_value_id)metacall_value_id(child_v));

	metacall_value_t *child_args[] = { child_v, metacall_value_create_int(2) };
	ret = metacallv_s("increment", child_args, 2);
	EXPECT_EQ((int)10, (int)metacall_value_to_int(ret));
	metacall_value_destroy(ret);
	metacall_value_destroy(child_args[1]);

	ret = metacallv_object(outer, "inner_value", metacall_null_args, 0);
	EXPECT_EQ((int)10, (int)metacall_value_to_int(ret));
	metacall_value_destroy(ret);

	/* A method borrowing its own child mutably is a borrow conflict (the receiver is borrowed), it returns a throwable without modifying it */
	metacall_value_t *touch_args[] = { child_v };
	metacall_rust_class_throwable(metacallv_object(outer, "touch", touch_args, 1), "BorrowError", "argument 0: the object is already borrowed");

	ret = metacallv_object(outer, "inner_value", metacall_null_args, 0);
	EXPECT_EQ((int)10, (int)metacall_value_to_int(ret));
	metacall_value_destroy(ret);

	metacall_value_destroy(child_v);

	/* An object of another class or a value which is not an object returns a throwable */
	metacall_value_t *wrong_args[] = { outer_v };
	metacall_rust_class_throwable(metacallv_s("read", wrong_args, 1), "TypeError", "argument 0: expected an object of type");

	wrong_args[0] = metacall_value_create_int(1);
	metacall_rust_class_throwable(metacallv_s("read", wrong_args, 1), "TypeError", "argument 0: expected an object of type");
	metacall_value_destroy(wrong_args[0]);

	metacall_value_destroy(outer_v);
	metacall_value_destroy(inner_v);

	metacall_destroy();
}

/* A struct which does not implement Clone cannot be passed by value, the value of the object would have to be moved out of it */
TEST_F(metacall_rust_class_test, ObjectArgumentNotClone)
{
	const char script[] =
		"pub struct Handle { pub fd: i32 }\n"
		"impl Handle {\n"
		"    pub fn new(fd: i32) -> Self { Handle { fd } }\n"
		"}\n"
		"pub struct Socket { pub handle: Handle }\n"
		"impl Socket {\n"
		"    pub fn new(fd: i32) -> Self { Socket { handle: Handle::new(fd) } }\n"
		"}\n"
		"pub fn close(h: Handle) -> i32 { h.fd }\n"
		"pub fn read_fd(h: &Handle) -> i32 { h.fd }\n";

	ASSERT_EQ((int)0, (int)metacall_initialize());

	/* The script is loaded, only the functions which take Handle by value are not registered */
	ASSERT_EQ((int)0, (int)metacall_load_from_memory("rs", script, sizeof(script) - 1, NULL));

	/* TODO: close should be registered and fail when it is called, with an error explaining
	 * that Handle does not implement Clone, once the errors are MetaCall exceptions (throwables) */
	EXPECT_EQ((void *)NULL, (void *)metacall_function("close"));

	metacall_class_t *handle_class = metacall_class("Handle");
	ASSERT_NE((void *)NULL, (void *)handle_class);

	metacall_value_t *handle_args[] = {
		metacall_value_create_int(7)
	};

	metacall_value_t *handle_v = metacall_class_new(handle_class, "handle", handle_args, 1);
	metacall_value_destroy(handle_args[0]);
	ASSERT_NE((void *)NULL, (void *)handle_v);

	/* By reference it does not need Clone */
	metacall_value_t *args[] = { handle_v };
	metacall_value_t *ret = metacallv_s("read_fd", args, 1);
	ASSERT_NE((void *)NULL, (void *)ret);
	EXPECT_EQ((int)7, (int)metacall_value_to_int(ret));
	metacall_value_destroy(ret);

	/* A field which does not implement Clone can be used but it cannot be set */
	metacall_class_t *socket_class = metacall_class("Socket");
	ASSERT_NE((void *)NULL, (void *)socket_class);

	metacall_value_t *socket_args[] = {
		metacall_value_create_int(9)
	};

	metacall_value_t *socket_v = metacall_class_new(socket_class, "socket", socket_args, 1);
	metacall_value_destroy(socket_args[0]);
	ASSERT_NE((void *)NULL, (void *)socket_v);

	metacall_object_t *socket = metacall_value_to_object(socket_v);

	metacall_value_t *child_v = metacall_object_get(socket, "handle");
	ASSERT_EQ((enum metacall_value_id)METACALL_OBJECT, (enum metacall_value_id)metacall_value_id(child_v));

	metacall_value_t *child_args[] = { child_v };
	ret = metacallv_s("read_fd", child_args, 1);
	ASSERT_NE((void *)NULL, (void *)ret);
	EXPECT_EQ((int)9, (int)metacall_value_to_int(ret));
	metacall_value_destroy(ret);

	EXPECT_NE((int)0, (int)metacall_object_set(socket, "handle", handle_v));

	metacall_value_destroy(child_v);
	metacall_value_destroy(socket_v);
	metacall_value_destroy(handle_v);

	metacall_destroy();
}

/* A struct inside a container (Option, Vec, HashMap) is not supported yet */
TEST_F(metacall_rust_class_test, ObjectInContainer)
{
	const char script[] =
		"#[derive(Clone)]\n"
		"pub struct Item { pub id: i32 }\n"
		"impl Item {\n"
		"    pub fn new(id: i32) -> Self { Item { id } }\n"
		"}\n"
		"pub struct Bag { pub items: Vec<Item>, pub count: i32 }\n"
		"impl Bag {\n"
		"    pub fn new() -> Self { Bag { items: vec![], count: 0 } }\n"
		"    pub fn first(&self) -> Option<Item> { self.items.first().cloned() }\n"
		"}\n"
		"pub fn count(items: Vec<Item>) -> usize { items.len() }\n"
		"pub fn item_id(item: &Item) -> i32 { item.id }\n";

	ASSERT_EQ((int)0, (int)metacall_initialize());

	/* The script is loaded, only the functions, methods and attributes which use Item inside a container are not registered */
	ASSERT_EQ((int)0, (int)metacall_load_from_memory("rs", script, sizeof(script) - 1, NULL));

	/* TODO: Convert the classes inside containers (i.e: None or an object, an array of objects),
	 * then count, Bag::first and Bag::items should be registered */
	EXPECT_EQ((void *)NULL, (void *)metacall_function("count"));
	EXPECT_NE((void *)NULL, (void *)metacall_function("item_id"));

	metacall_class_t *bag_class = metacall_class("Bag");
	ASSERT_NE((void *)NULL, (void *)bag_class);

	metacall_value_t *bag_v = metacall_class_new(bag_class, "bag", metacall_null_args, 0);
	ASSERT_NE((void *)NULL, (void *)bag_v);

	metacall_object_t *bag = metacall_value_to_object(bag_v);

	metacall_value_t *count = metacall_object_get(bag, "count");
	ASSERT_NE((void *)NULL, (void *)count);
	EXPECT_EQ((int)0, (int)metacall_value_to_int(count));
	metacall_value_destroy(count);

	EXPECT_EQ((void *)NULL, (void *)metacall_object_get(bag, "items"));
	EXPECT_EQ((void *)NULL, (void *)metacallv_object(bag, "first", metacall_null_args, 0));

	metacall_value_destroy(bag_v);

	metacall_destroy();
}

TEST_F(metacall_rust_class_test, MutableReceiver)
{
	const char script[] =
		"#[derive(Clone)]\n"
		"pub struct Counter { pub count: i64 }\n"
		"impl Counter {\n"
		"    pub fn new(count: i64) -> Self { Counter { count } }\n"
		"    pub fn get(&self) -> i64 { self.count }\n"
		"    pub fn increment(&mut self) { self.count += 1; }\n"
		"    pub fn add(&mut self, value: i64) -> i64 { self.count += value; self.count }\n"
		"    pub fn absorb(&mut self, other: &Counter) { self.count += other.count; }\n"
		"    pub fn split(&mut self) -> Counter { let half = self.count / 2; self.count -= half; Counter { count: half } }\n"
		"    pub fn into_count(self) -> i64 { self.count }\n"
		"}\n"
		"pub struct Holder { pub counter: Counter }\n"
		"impl Holder {\n"
		"    pub fn new(count: i64) -> Self { Holder { counter: Counter::new(count) } }\n"
		"    pub fn count(&self) -> i64 { self.counter.count }\n"
		"}\n";

	ASSERT_EQ((int)0, (int)metacall_initialize());

	/* The methods which take self by value are not registered, the rest of the class is loaded */
	ASSERT_EQ((int)0, (int)metacall_load_from_memory("rs", script, sizeof(script) - 1, NULL));

	metacall_class_t *counter_class = metacall_class("Counter");
	ASSERT_NE((void *)NULL, (void *)counter_class);

	metacall_value_t *counter_args[] = {
		metacall_value_create_long(0)
	};

	metacall_value_t *counter_v = metacall_class_new(counter_class, "counter", counter_args, 1);
	ASSERT_NE((void *)NULL, (void *)counter_v);

	metacall_object_t *counter = metacall_value_to_object(counter_v);

	/* The object of the caller is modified by the methods with a mutable receiver */
	metacall_value_t *ret = metacallv_object(counter, "increment", metacall_null_args, 0);
	ASSERT_NE((void *)NULL, (void *)ret);
	metacall_value_destroy(ret);

	ret = metacallv_object(counter, "increment", metacall_null_args, 0);
	ASSERT_NE((void *)NULL, (void *)ret);
	metacall_value_destroy(ret);

	ret = metacallv_object(counter, "get", metacall_null_args, 0);
	ASSERT_NE((void *)NULL, (void *)ret);
	EXPECT_EQ((long)2, (long)metacall_value_to_long(ret));
	metacall_value_destroy(ret);

	{
		metacall_value_t *args[] = {
			metacall_value_create_long(8)
		};

		ret = metacallv_object(counter, "add", args, 1);
		metacall_value_destroy(args[0]);
		ASSERT_NE((void *)NULL, (void *)ret);
		EXPECT_EQ((long)10, (long)metacall_value_to_long(ret));
		metacall_value_destroy(ret);
	}

	/* A mutable receiver which returns a value of a class, it is returned as a new object */
	{
		metacall_value_t *half_v = metacallv_object(counter, "split", metacall_null_args, 0);
		ASSERT_NE((void *)NULL, (void *)half_v);
		ASSERT_EQ((enum metacall_value_id)METACALL_OBJECT, (enum metacall_value_id)metacall_value_id(half_v));

		ret = metacallv_object(metacall_value_to_object(half_v), "get", metacall_null_args, 0);
		ASSERT_NE((void *)NULL, (void *)ret);
		EXPECT_EQ((long)5, (long)metacall_value_to_long(ret));
		metacall_value_destroy(ret);

		ret = metacallv_object(counter, "get", metacall_null_args, 0);
		ASSERT_NE((void *)NULL, (void *)ret);
		EXPECT_EQ((long)5, (long)metacall_value_to_long(ret));
		metacall_value_destroy(ret);

		/* Another object can be borrowed while the receiver is borrowed mutably */
		metacall_value_t *args[] = { half_v };

		ret = metacallv_object(counter, "absorb", args, 1);
		ASSERT_NE((void *)NULL, (void *)ret);
		metacall_value_destroy(ret);

		ret = metacallv_object(counter, "get", metacall_null_args, 0);
		ASSERT_NE((void *)NULL, (void *)ret);
		EXPECT_EQ((long)10, (long)metacall_value_to_long(ret));
		metacall_value_destroy(ret);

		metacall_value_destroy(half_v);
	}

	/* The receiver cannot be an argument of the same call, the call returns a throwable instead of aborting */
	{
		metacall_value_t *args[] = { counter_v };

		metacall_rust_class_throwable(metacallv_object(counter, "absorb", args, 1), "BorrowError", "argument 0: the object is already borrowed mutably");

		ret = metacallv_object(counter, "get", metacall_null_args, 0);
		ASSERT_NE((void *)NULL, (void *)ret);
		EXPECT_EQ((long)10, (long)metacall_value_to_long(ret));
		metacall_value_destroy(ret);
	}

	/* The method which takes self by value is not registered */
	EXPECT_EQ((void *)NULL, (void *)metacallv_object(counter, "into_count", metacall_null_args, 0));

	metacall_value_destroy(counter_args[0]);
	metacall_value_destroy(counter_v);

	/* The child object views the field, so a mutable receiver modifies the field of the parent */
	{
		metacall_class_t *holder_class = metacall_class("Holder");
		ASSERT_NE((void *)NULL, (void *)holder_class);

		metacall_value_t *holder_args[] = {
			metacall_value_create_long(3)
		};

		metacall_value_t *holder_v = metacall_class_new(holder_class, "holder", holder_args, 1);
		metacall_value_destroy(holder_args[0]);
		ASSERT_NE((void *)NULL, (void *)holder_v);

		metacall_object_t *holder = metacall_value_to_object(holder_v);

		metacall_value_t *child_v = metacall_object_get(holder, "counter");
		ASSERT_NE((void *)NULL, (void *)child_v);
		ASSERT_EQ((enum metacall_value_id)METACALL_OBJECT, (enum metacall_value_id)metacall_value_id(child_v));

		ret = metacallv_object(metacall_value_to_object(child_v), "increment", metacall_null_args, 0);
		ASSERT_NE((void *)NULL, (void *)ret);
		metacall_value_destroy(ret);

		ret = metacallv_object(holder, "count", metacall_null_args, 0);
		ASSERT_NE((void *)NULL, (void *)ret);
		EXPECT_EQ((long)4, (long)metacall_value_to_long(ret));
		metacall_value_destroy(ret);

		metacall_value_destroy(child_v);
		metacall_value_destroy(holder_v);
	}

	metacall_destroy();
}

TEST_F(metacall_rust_class_test, NonCopyAttribute)
{
	const char script[] =
		"pub struct Profile { pub name: String, pub scores: Vec<i64>, pub age: i64, pub lock: std::sync::Mutex<i64> }\n"
		"impl Profile {\n"
		"    pub fn new(name: String, age: i64) -> Self { Profile { name, scores: vec![1, 2, 3], age, lock: std::sync::Mutex::new(0) } }\n"
		"    pub fn describe(&self) -> String { format!(\"{} {} {}\", self.name, self.age, self.scores.len()) }\n"
		"}\n";

	ASSERT_EQ((int)0, (int)metacall_initialize());

	/* The fields which are not Copy (String, Vec) are cloned when they are read, the fields which
	 * are not Clone (Mutex) are not registered, the rest of the class is loaded */
	ASSERT_EQ((int)0, (int)metacall_load_from_memory("rs", script, sizeof(script) - 1, NULL));

	metacall_class_t *profile_class = metacall_class("Profile");
	ASSERT_NE((void *)NULL, (void *)profile_class);

	metacall_value_t *profile_args[] = {
		metacall_value_create_string("ana", sizeof("ana") - 1),
		metacall_value_create_long(30)
	};

	metacall_value_t *profile_v = metacall_class_new(profile_class, "profile", profile_args, sizeof(profile_args) / sizeof(profile_args[0]));
	metacall_value_destroy(profile_args[0]);
	metacall_value_destroy(profile_args[1]);
	ASSERT_NE((void *)NULL, (void *)profile_v);

	metacall_object_t *profile = metacall_value_to_object(profile_v);

	/* String field */
	metacall_value_t *name = metacall_object_get(profile, "name");
	ASSERT_NE((void *)NULL, (void *)name);
	ASSERT_EQ((enum metacall_value_id)METACALL_STRING, (enum metacall_value_id)metacall_value_id(name));
	EXPECT_STREQ("ana", metacall_value_to_string(name));
	metacall_value_destroy(name);

	name = metacall_value_create_string("eva", sizeof("eva") - 1);
	EXPECT_EQ((int)0, (int)metacall_object_set(profile, "name", name));
	metacall_value_destroy(name);

	/* Vec field */
	metacall_value_t *scores = metacall_object_get(profile, "scores");
	ASSERT_NE((void *)NULL, (void *)scores);
	ASSERT_EQ((enum metacall_value_id)METACALL_ARRAY, (enum metacall_value_id)metacall_value_id(scores));
	ASSERT_EQ((size_t)3, (size_t)metacall_value_count(scores));

	metacall_value_t **scores_values = metacall_value_to_array(scores);

	for (size_t iterator = 0; iterator < 3; ++iterator)
	{
		EXPECT_EQ((long)(iterator + 1), (long)metacall_value_to_long(scores_values[iterator]));
	}

	metacall_value_destroy(scores);

	metacall_value_t *new_scores[] = {
		metacall_value_create_long(7),
		metacall_value_create_long(8)
	};

	scores = metacall_value_create_array(new_scores, sizeof(new_scores) / sizeof(new_scores[0]));
	EXPECT_EQ((int)0, (int)metacall_object_set(profile, "scores", scores));
	metacall_value_destroy(scores);

	/* The method sees the new values of the fields */
	metacall_value_t *ret = metacallv_object(profile, "describe", metacall_null_args, 0);
	ASSERT_NE((void *)NULL, (void *)ret);
	EXPECT_STREQ("eva 30 2", metacall_value_to_string(ret));
	metacall_value_destroy(ret);

	/* The field which is not Clone is not registered */
	EXPECT_EQ((void *)NULL, (void *)metacall_object_get(profile, "lock"));

	metacall_value_destroy(profile_v);

	metacall_destroy();
}

TEST_F(metacall_rust_class_test, AttributeSetWrongType)
{
	const char script[] =
		"pub struct Point { pub x: i64 }\n"
		"impl Point {\n"
		"    pub fn new(x: i64) -> Self { Point { x } }\n"
		"}\n";

	ASSERT_EQ((int)0, (int)metacall_initialize());

	ASSERT_EQ((int)0, (int)metacall_load_from_memory("rs", script, sizeof(script) - 1, NULL));

	metacall_class_t *point_class = metacall_class("Point");
	ASSERT_NE((void *)NULL, (void *)point_class);

	metacall_value_t *point_args[] = {
		metacall_value_create_long(3)
	};

	metacall_value_t *point_v = metacall_class_new(point_class, "point", point_args, 1);
	metacall_value_destroy(point_args[0]);
	ASSERT_NE((void *)NULL, (void *)point_v);

	metacall_object_t *point = metacall_value_to_object(point_v);

	/* Setting a field with a value of another type fails instead of aborting, the field is not modified */
	metacall_value_t *value = metacall_value_create_string("text", sizeof("text") - 1);
	EXPECT_NE((int)0, (int)metacall_object_set(point, "x", value));
	metacall_value_destroy(value);

	metacall_value_t *x = metacall_object_get(point, "x");
	ASSERT_NE((void *)NULL, (void *)x);
	EXPECT_EQ((long)3, (long)metacall_value_to_long(x));
	metacall_value_destroy(x);

	metacall_value_destroy(point_v);

	metacall_destroy();
}

TEST_F(metacall_rust_class_test, NoConstructor)
{
	const char script[] =
		"pub struct Empty { pub x: i64 }\n"
		"impl Empty {\n"
		"    pub fn zero() -> i64 { 0 }\n"
		"}\n";

	ASSERT_EQ((int)0, (int)metacall_initialize());

	ASSERT_EQ((int)0, (int)metacall_load_from_memory("rs", script, sizeof(script) - 1, NULL));

	metacall_class_t *empty_class = metacall_class("Empty");
	ASSERT_NE((void *)NULL, (void *)empty_class);

	/* The class has no constructor (new), creating an object fails instead of aborting */
	EXPECT_EQ((void *)NULL, (void *)metacall_class_new(empty_class, "empty", metacall_null_args, 0));

	/* The static methods still work */
	metacall_value_t *ret = metacallv_class(empty_class, "zero", metacall_null_args, 0);
	ASSERT_NE((void *)NULL, (void *)ret);
	EXPECT_EQ((long)0, (long)metacall_value_to_long(ret));
	metacall_value_destroy(ret);

	metacall_destroy();
}
