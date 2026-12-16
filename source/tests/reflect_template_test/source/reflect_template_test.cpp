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

#include <reflect/reflect_template.h>
#include <reflect/reflect_value_type.h>


#include <atomic>
#include <thread>

#include <metacall/metacall.h>


#include <string>

class reflect_template_test : public testing::Test
{
public:
};

/* Mock of the interface implemented by a loader */
struct template_test_impl_type
{
	int create;
	int destroy;
	int instantiate;
	int instance_destroy;
};

static std::string template_test_instance_name(struct template_type *tpl, struct template_argument_type args[], size_t size)
{
	std::string name(template_name(tpl));

	name += "<";

	for (size_t iterator = 0; iterator < size; ++iterator)
	{
		if (iterator > 0)
		{
			name += ", ";
		}

		struct value_type *v = args[iterator].v;
		type_id id = value_type_id(v);

		if (id == TYPE_TYPE)
		{
			name += type_name(value_to_type(v));
		}
		else if (id == TYPE_CLASS)
		{
			name += class_name(value_to_class(v));
		}
		else if (id == TYPE_TEMPLATE)
		{
			name += template_name(value_to_template(v));
		}
		else if (id == TYPE_INT)
		{
			name += std::to_string(value_to_int(v));
		}
		else if (id == TYPE_STRING)
		{
			name += "\"";
			name += value_to_string(v);
			name += "\"";
		}
		else
		{
			name += type_id_name(id);
		}
	}

	name += ">";

	return name;
}

/* The type is owned by the value, the template keeps its own copy of the value */
static struct value_type *template_test_type(type_id id, const char *name)
{
	return value_create_type(type_create(id, name, NULL, NULL));
}

/* Mock of the interface of a type, it counts the destroyed types */
void template_test_type_interface_destroy(struct type_type *t, type_impl impl)
{
	(void)t;

	if (impl != NULL)
	{
		++*static_cast<int *>(impl);
	}
}

struct type_interface_type *template_test_type_singleton()
{
	static struct type_interface_type test_interface = {
		NULL,
		&template_test_type_interface_destroy
	};

	return &test_interface;
}

/* Mock of the interface of the instances, it counts the destroyed instances */
void template_test_function_interface_destroy(struct function_type *func, function_impl impl)
{
	(void)func;

	if (impl != NULL)
	{
		++static_cast<struct template_test_impl_type *>(impl)->instance_destroy;
	}
}

struct function_interface_type *template_test_function_singleton()
{
	static struct function_interface_type test_interface = {
		NULL,
		NULL,
		NULL,
		&template_test_function_interface_destroy
	};

	return &test_interface;
}

void template_test_class_interface_destroy(struct class_type *cls, class_impl impl)
{
	(void)cls;

	if (impl != NULL)
	{
		++static_cast<struct template_test_impl_type *>(impl)->instance_destroy;
	}
}

struct class_interface_type *template_test_class_singleton()
{
	static struct class_interface_type test_interface = {
		NULL,
		NULL,
		NULL,
		NULL,
		NULL,
		NULL,
		&template_test_class_interface_destroy
	};

	return &test_interface;
}

int template_test_interface_create(struct template_type *tpl, template_impl impl)
{
	(void)tpl;

	if (impl != NULL)
	{
		++static_cast<struct template_test_impl_type *>(impl)->create;
	}

	return 0;
}

struct value_type *template_test_interface_instantiate(struct template_type *tpl, template_impl impl, struct template_argument_type args[], size_t size)
{
	std::string name = template_test_instance_name(tpl, args, size);

	if (impl != NULL)
	{
		++static_cast<struct template_test_impl_type *>(impl)->instantiate;
	}

	/* The name is copied by function_create and class_create, the value holds the reference to the instance */
	if (template_type(tpl) == TYPE_FUNCTION)
	{
		return value_create_function(function_create(name.c_str(), size, impl, &template_test_function_singleton));
	}

	return value_create_class(class_create(name.c_str(), ACCESSOR_TYPE_STATIC, impl, &template_test_class_singleton));
}

void template_test_interface_destroy(struct template_type *tpl, template_impl impl)
{
	(void)tpl;

	if (impl != NULL)
	{
		++static_cast<struct template_test_impl_type *>(impl)->destroy;
	}
}

struct template_interface_type *template_test_singleton()
{
	static struct template_interface_type test_interface = {
		&template_test_interface_create,
		&template_test_interface_instantiate,
		&template_test_interface_destroy
	};

	return &test_interface;
}

/* Unwrap the value returned by template_instantiate, checking that it has the type of the template */
static struct function_type *template_test_function(struct value_type *v)
{
	if (v == NULL)
	{
		return NULL;
	}

	EXPECT_EQ((type_id)TYPE_FUNCTION, value_type_id(v));

	return value_to_function(v);
}

static struct class_type *template_test_class(struct value_type *v)
{
	if (v == NULL)
	{
		return NULL;
	}

	EXPECT_EQ((type_id)TYPE_CLASS, value_type_id(v));

	return value_to_class(v);
}

/* Mock of an interface which returns a value of the wrong type (a class for a function template) */
struct value_type *template_test_wrong_interface_instantiate(struct template_type *tpl, template_impl impl, struct template_argument_type args[], size_t size)
{
	std::string name = template_test_instance_name(tpl, args, size);

	if (impl != NULL)
	{
		++static_cast<struct template_test_impl_type *>(impl)->instantiate;
	}

	return value_create_class(class_create(name.c_str(), ACCESSOR_TYPE_STATIC, impl, &template_test_class_singleton));
}

struct template_interface_type *template_test_wrong_singleton()
{
	static struct template_interface_type test_interface = {
		&template_test_interface_create,
		&template_test_wrong_interface_instantiate,
		&template_test_interface_destroy
	};

	return &test_interface;
}

TEST_F(reflect_template_test, DefaultConstructor)
{
	struct template_test_impl_type impl = { 0, 0, 0, 0 };

	struct template_type *tpl = template_create("identity", TYPE_FUNCTION, &impl, &template_test_singleton);

	ASSERT_NE((struct template_type *)NULL, tpl);

	/* The creator holds a reference, released by template_destroy */
	EXPECT_EQ(0, template_increment_reference(tpl));

	EXPECT_EQ(1, impl.create);

	EXPECT_EQ(0, template_add_parameter(tpl, "T"));

	EXPECT_EQ((size_t)1, template_parameter_count(tpl));

	EXPECT_STREQ("T", template_parameter(tpl, 0));

	EXPECT_STREQ("identity", template_name(tpl));

	EXPECT_EQ(TYPE_FUNCTION, template_type(tpl));

	struct value_type *int_type = template_test_type(TYPE_INT, "int");

	ASSERT_NE((struct value_type *)NULL, int_type);

	struct template_argument_type args[] = {
		{ "T", int_type }
	};

	/* The function is owned by the template */
	struct function_type *f = template_test_function(template_instantiate(tpl, args, sizeof(args) / sizeof(args[0])));

	ASSERT_NE((struct function_type *)NULL, f);

	EXPECT_EQ(1, impl.instantiate);

	EXPECT_STREQ("identity<int>", function_name(f));

	template_destroy(tpl);

	EXPECT_EQ(1, impl.instance_destroy);
	EXPECT_EQ(1, impl.destroy);

	value_type_destroy(int_type);
}

TEST_F(reflect_template_test, MultipleParameters)
{
	struct template_type *tpl = template_create("pair", TYPE_FUNCTION, NULL, &template_test_singleton);

	ASSERT_NE((struct template_type *)NULL, tpl);

	/* The creator holds a reference, released by template_destroy */
	EXPECT_EQ(0, template_increment_reference(tpl));

	EXPECT_EQ(0, template_add_parameter(tpl, "T"));
	EXPECT_EQ(0, template_add_parameter(tpl, "U"));

	EXPECT_EQ((size_t)2, template_parameter_count(tpl));

	EXPECT_STREQ("T", template_parameter(tpl, 0));
	EXPECT_STREQ("U", template_parameter(tpl, 1));

	struct value_type *int_type = template_test_type(TYPE_INT, "int");

	struct value_type *float_type = template_test_type(TYPE_FLOAT, "float");

	ASSERT_NE((struct value_type *)NULL, int_type);
	ASSERT_NE((struct value_type *)NULL, float_type);

	struct template_argument_type args[] = {
		{ "T", int_type },
		{ "U", float_type }
	};

	struct function_type *f = template_test_function(template_instantiate(tpl, args, sizeof(args) / sizeof(args[0])));

	ASSERT_NE((struct function_type *)NULL, f);

	EXPECT_STREQ("pair<int, float>", function_name(f));

	template_destroy(tpl);

	value_type_destroy(int_type);
	value_type_destroy(float_type);
}

TEST_F(reflect_template_test, DuplicatedParameter)
{
	struct template_type *tpl = template_create("pair", TYPE_FUNCTION, NULL, &template_test_singleton);

	ASSERT_NE((struct template_type *)NULL, tpl);

	/* The creator holds a reference, released by template_destroy */
	EXPECT_EQ(0, template_increment_reference(tpl));

	EXPECT_EQ(0, template_add_parameter(tpl, "T"));
	EXPECT_EQ(1, template_add_parameter(tpl, "T"));
	EXPECT_EQ(0, template_add_parameter(tpl, "U"));
	EXPECT_EQ(1, template_add_parameter(tpl, "U"));

	EXPECT_EQ((size_t)2, template_parameter_count(tpl));

	EXPECT_STREQ("T", template_parameter(tpl, 0));
	EXPECT_STREQ("U", template_parameter(tpl, 1));

	template_destroy(tpl);
}

TEST_F(reflect_template_test, InvalidArguments)
{
	struct template_test_impl_type impl = { 0, 0, 0, 0 };

	struct template_type *tpl = template_create("pair", TYPE_FUNCTION, &impl, &template_test_singleton);

	ASSERT_NE((struct template_type *)NULL, tpl);

	/* The creator holds a reference, released by template_destroy */
	EXPECT_EQ(0, template_increment_reference(tpl));

	EXPECT_EQ(0, template_add_parameter(tpl, "T"));
	EXPECT_EQ(0, template_add_parameter(tpl, "U"));

	struct value_type *int_type = template_test_type(TYPE_INT, "int");

	ASSERT_NE((struct value_type *)NULL, int_type);

	struct template_argument_type args[] = {
		{ "T", int_type },
		{ "V", int_type }
	};

	/* Wrong number of arguments */
	EXPECT_EQ((struct value_type *)NULL, template_instantiate(tpl, args, 1));

	/* Wrong parameter name */
	EXPECT_EQ((struct value_type *)NULL, template_instantiate(tpl, args, sizeof(args) / sizeof(args[0])));

	/* NULL value */
	args[1].name = "U";
	args[1].v = NULL;

	EXPECT_EQ((struct value_type *)NULL, template_instantiate(tpl, args, sizeof(args) / sizeof(args[0])));

	/* Invalid template type */
	EXPECT_EQ((struct template_type *)NULL, template_create("invalid", TYPE_INVALID, NULL, &template_test_singleton));

	/* The loader is not called with invalid arguments */
	EXPECT_EQ(0, impl.instantiate);

	value_type_destroy(int_type);

	template_destroy(tpl);
}

TEST_F(reflect_template_test, ClassTemplate)
{
	struct template_test_impl_type impl = { 0, 0, 0, 0 };

	struct template_type *tpl = template_create("box", TYPE_CLASS, &impl, &template_test_singleton);

	ASSERT_NE((struct template_type *)NULL, tpl);

	/* The creator holds a reference, released by template_destroy */
	EXPECT_EQ(0, template_increment_reference(tpl));

	EXPECT_EQ(TYPE_CLASS, template_type(tpl));

	EXPECT_EQ(0, template_add_parameter(tpl, "T"));

	struct value_type *int_type = template_test_type(TYPE_INT, "int");

	ASSERT_NE((struct value_type *)NULL, int_type);

	struct template_argument_type args[] = {
		{ "T", int_type }
	};

	/* The class is owned by the template */
	struct class_type *cls = template_test_class(template_instantiate(tpl, args, sizeof(args) / sizeof(args[0])));

	ASSERT_NE((struct class_type *)NULL, cls);

	EXPECT_STREQ("box<int>", class_name(cls));

	/* Same arguments, same class */
	EXPECT_EQ(cls, template_test_class(template_instantiate(tpl, args, sizeof(args) / sizeof(args[0]))));

	EXPECT_EQ(1, impl.instantiate);

	template_destroy(tpl);

	EXPECT_EQ(1, impl.instance_destroy);
	EXPECT_EQ(1, impl.destroy);

	value_type_destroy(int_type);
}

TEST_F(reflect_template_test, InstanceCache)
{
	struct template_test_impl_type impl = { 0, 0, 0, 0 };

	struct template_type *tpl = template_create("identity", TYPE_FUNCTION, &impl, &template_test_singleton);

	ASSERT_NE((struct template_type *)NULL, tpl);

	/* The creator holds a reference, released by template_destroy */
	EXPECT_EQ(0, template_increment_reference(tpl));

	EXPECT_EQ(0, template_add_parameter(tpl, "T"));

	struct value_type *int_type = template_test_type(TYPE_INT, "int");

	struct value_type *float_type = template_test_type(TYPE_FLOAT, "float");

	ASSERT_NE((struct value_type *)NULL, int_type);
	ASSERT_NE((struct value_type *)NULL, float_type);

	struct template_argument_type int_args[] = {
		{ "T", int_type }
	};

	struct template_argument_type float_args[] = {
		{ "T", float_type }
	};

	struct function_type *int_f = template_test_function(template_instantiate(tpl, int_args, sizeof(int_args) / sizeof(int_args[0])));

	ASSERT_NE((struct function_type *)NULL, int_f);

	EXPECT_EQ(1, impl.instantiate);

	/* Same arguments, the loader is not called again */
	EXPECT_EQ(int_f, template_test_function(template_instantiate(tpl, int_args, sizeof(int_args) / sizeof(int_args[0]))));

	EXPECT_EQ(1, impl.instantiate);

	/* Different arguments, new instance */
	struct function_type *float_f = template_test_function(template_instantiate(tpl, float_args, sizeof(float_args) / sizeof(float_args[0])));

	ASSERT_NE((struct function_type *)NULL, float_f);

	EXPECT_NE(int_f, float_f);

	EXPECT_EQ(2, impl.instantiate);

	EXPECT_STREQ("identity<float>", function_name(float_f));

	/* A class is a different argument */
	struct value_type *cls = value_create_class(class_create("Point", ACCESSOR_TYPE_STATIC, NULL, NULL));

	ASSERT_NE((struct value_type *)NULL, cls);

	struct template_argument_type class_args[] = {
		{ "T", cls }
	};

	struct function_type *class_f = template_test_function(template_instantiate(tpl, class_args, sizeof(class_args) / sizeof(class_args[0])));

	ASSERT_NE((struct function_type *)NULL, class_f);

	EXPECT_EQ(3, impl.instantiate);

	EXPECT_EQ(class_f, template_test_function(template_instantiate(tpl, class_args, sizeof(class_args) / sizeof(class_args[0]))));

	EXPECT_EQ(3, impl.instantiate);

	/* All the instances are released with the template */
	template_destroy(tpl);

	EXPECT_EQ(3, impl.instance_destroy);
	EXPECT_EQ(1, impl.destroy);
	value_type_destroy(cls);
	value_type_destroy(int_type);
	value_type_destroy(float_type);
}

TEST_F(reflect_template_test, InstanceOutlivesTemplate)
{
	struct template_test_impl_type impl = { 0, 0, 0, 0 };

	struct template_type *tpl = template_create("identity", TYPE_FUNCTION, &impl, &template_test_singleton);

	ASSERT_NE((struct template_type *)NULL, tpl);

	/* The creator holds a reference, released by template_destroy */
	EXPECT_EQ(0, template_increment_reference(tpl));

	EXPECT_EQ(0, template_add_parameter(tpl, "T"));

	struct value_type *int_type = template_test_type(TYPE_INT, "int");

	ASSERT_NE((struct value_type *)NULL, int_type);

	struct template_argument_type args[] = {
		{ "T", int_type }
	};

	struct function_type *f = template_test_function(template_instantiate(tpl, args, sizeof(args) / sizeof(args[0])));

	ASSERT_NE((struct function_type *)NULL, f);

	/* The caller holds its own reference, released by function_destroy */
	EXPECT_EQ(0, function_increment_reference(f));

	/* The template releases its reference, the function survives */
	template_destroy(tpl);

	EXPECT_EQ(1, impl.destroy);
	EXPECT_EQ(0, impl.instance_destroy);

	EXPECT_STREQ("identity<int>", function_name(f));

	/* The last reference is released by the caller */
	function_destroy(f);

	EXPECT_EQ(1, impl.instance_destroy);

	value_type_destroy(int_type);
}

TEST_F(reflect_template_test, ValueTemplate)
{
	struct template_test_impl_type impl = { 0, 0, 0, 0 };

	struct template_type *tpl = template_create("identity", TYPE_FUNCTION, &impl, &template_test_singleton);

	ASSERT_NE((struct template_type *)NULL, tpl);

	/* The value holds the reference instead of the creator */
	struct value_type *v = value_create_template(tpl);

	ASSERT_NE((struct value_type *)NULL, v);

	EXPECT_EQ((type_id)TYPE_TEMPLATE, value_type_id(v));

	EXPECT_EQ(tpl, value_to_template(v));

	struct value_type *cpy = value_type_copy(v);

	ASSERT_NE((struct value_type *)NULL, cpy);

	EXPECT_EQ(tpl, value_to_template(cpy));

	value_type_destroy(v);

	EXPECT_EQ(0, impl.destroy);

	/* The last reference is released when the copy is destroyed */
	value_type_destroy(cpy);

	EXPECT_EQ(1, impl.destroy);
}

TEST_F(reflect_template_test, NestedTemplate)
{
	/* For pair<T, U> */
	struct template_type *pair_tpl = template_create("pair", TYPE_FUNCTION, NULL, &template_test_singleton);

	ASSERT_NE((struct template_type *)NULL, pair_tpl);

	/* The creator holds a reference, released by template_destroy */
	EXPECT_EQ(0, template_increment_reference(pair_tpl));

	EXPECT_EQ(0, template_add_parameter(pair_tpl, "T"));
	EXPECT_EQ(0, template_add_parameter(pair_tpl, "U"));

	/* For vector<T> */
	struct template_type *vector_tpl = template_create("vector", TYPE_FUNCTION, NULL, &template_test_singleton);

	ASSERT_NE((struct template_type *)NULL, vector_tpl);

	/* The creator holds a reference, released by template_destroy */
	EXPECT_EQ(0, template_increment_reference(vector_tpl));

	EXPECT_EQ(0, template_add_parameter(vector_tpl, "T"));

	struct value_type *int_type = template_test_type(TYPE_INT, "int");

	struct value_type *float_type = template_test_type(TYPE_FLOAT, "float");

	ASSERT_NE((struct value_type *)NULL, int_type);
	ASSERT_NE((struct value_type *)NULL, float_type);

	struct template_argument_type pair_args[] = {
		{ "T", int_type },
		{ "U", float_type }
	};

	struct function_type *pair = template_test_function(template_instantiate(pair_tpl, pair_args, sizeof(pair_args) / sizeof(pair_args[0])));

	ASSERT_NE((struct function_type *)NULL, pair);

	EXPECT_STREQ("pair<int, float>", function_name(pair));

	struct value_type *pair_value = value_create_template(pair_tpl);

	ASSERT_NE((struct value_type *)NULL, pair_value);

	struct template_argument_type vector_args[] = {
		{ "T", pair_value }
	};

	struct function_type *vector = template_test_function(template_instantiate(vector_tpl, vector_args, sizeof(vector_args) / sizeof(vector_args[0])));

	ASSERT_NE((struct function_type *)NULL, vector);

	/* A template argument only carries the template, not its instantiation, so the arguments of pair are not available */
	EXPECT_STREQ("vector<pair>", function_name(vector));

	value_type_destroy(pair_value);

	template_destroy(vector_tpl);
	template_destroy(pair_tpl);

	value_type_destroy(int_type);
	value_type_destroy(float_type);
}

TEST_F(reflect_template_test, ClassArgument)
{
	struct template_type *tpl = template_create("pair", TYPE_FUNCTION, NULL, &template_test_singleton);

	ASSERT_NE((struct template_type *)NULL, tpl);

	/* The creator holds a reference, released by template_destroy */
	EXPECT_EQ(0, template_increment_reference(tpl));

	EXPECT_EQ(0, template_add_parameter(tpl, "T"));
	EXPECT_EQ(0, template_add_parameter(tpl, "U"));

	struct value_type *int_type = template_test_type(TYPE_INT, "int");

	ASSERT_NE((struct value_type *)NULL, int_type);

	struct value_type *point_cls = value_create_class(class_create("Point", ACCESSOR_TYPE_STATIC, NULL, NULL));

	ASSERT_NE((struct value_type *)NULL, point_cls);

	/* A class and a type mixed */
	struct template_argument_type args[] = {
		{ "T", point_cls },
		{ "U", int_type }
	};

	struct function_type *mixed = template_test_function(template_instantiate(tpl, args, sizeof(args) / sizeof(args[0])));

	ASSERT_NE((struct function_type *)NULL, mixed);

	EXPECT_STREQ("pair<Point, int>", function_name(mixed));

	/* Only classes */
	args[1].v = point_cls;

	struct function_type *classes = template_test_function(template_instantiate(tpl, args, sizeof(args) / sizeof(args[0])));

	ASSERT_NE((struct function_type *)NULL, classes);

	EXPECT_STREQ("pair<Point, Point>", function_name(classes));

	template_destroy(tpl);

	value_type_destroy(point_cls);

	value_type_destroy(int_type);
}

TEST_F(reflect_template_test, WrongInstanceType)
{
	struct template_test_impl_type impl = { 0, 0, 0, 0 };

	struct template_type *tpl = template_create("identity", TYPE_FUNCTION, &impl, &template_test_wrong_singleton);

	ASSERT_NE((struct template_type *)NULL, tpl);

	/* The creator holds a reference, released by template_destroy */
	EXPECT_EQ(0, template_increment_reference(tpl));

	EXPECT_EQ(0, template_add_parameter(tpl, "T"));

	struct value_type *int_type = template_test_type(TYPE_INT, "int");

	ASSERT_NE((struct value_type *)NULL, int_type);

	struct template_argument_type args[] = {
		{ "T", int_type }
	};

	/* The loader returns a class for a function template, so the value is destroyed */
	EXPECT_EQ((struct value_type *)NULL, template_instantiate(tpl, args, sizeof(args) / sizeof(args[0])));

	EXPECT_EQ(1, impl.instantiate);
	EXPECT_EQ(1, impl.instance_destroy);

	/* It is not cached, so the loader is called again */
	EXPECT_EQ((struct value_type *)NULL, template_instantiate(tpl, args, sizeof(args) / sizeof(args[0])));

	EXPECT_EQ(2, impl.instantiate);
	EXPECT_EQ(2, impl.instance_destroy);

	template_destroy(tpl);

	EXPECT_EQ(1, impl.destroy);

	value_type_destroy(int_type);
}

TEST_F(reflect_template_test, ConstantArgument)
{
	struct template_test_impl_type impl = { 0, 0, 0, 0 };

	struct template_type *tpl = template_create("array", TYPE_CLASS, &impl, &template_test_singleton);

	ASSERT_NE((struct template_type *)NULL, tpl);

	/* The creator holds a reference, released by template_destroy */
	EXPECT_EQ(0, template_increment_reference(tpl));

	EXPECT_EQ(0, template_add_parameter(tpl, "T"));
	EXPECT_EQ(0, template_add_parameter(tpl, "N"));

	struct value_type *int_type = template_test_type(TYPE_INT, "int");
	struct value_type *three = value_create_int(3);
	struct value_type *other_three = value_create_int(3);
	struct value_type *four = value_create_int(4);

	ASSERT_NE((struct value_type *)NULL, int_type);
	ASSERT_NE((struct value_type *)NULL, three);
	ASSERT_NE((struct value_type *)NULL, other_three);
	ASSERT_NE((struct value_type *)NULL, four);

	struct template_argument_type args[] = {
		{ "T", int_type },
		{ "N", three }
	};

	struct class_type *array_three = template_test_class(template_instantiate(tpl, args, sizeof(args) / sizeof(args[0])));

	ASSERT_NE((struct class_type *)NULL, array_three);

	EXPECT_STREQ("array<int, 3>", class_name(array_three));

	/* Another value with the same constant is the same instance */
	args[1].v = other_three;

	EXPECT_EQ(array_three, template_test_class(template_instantiate(tpl, args, sizeof(args) / sizeof(args[0]))));

	EXPECT_EQ(1, impl.instantiate);

	/* The instance keeps its own copy, so the constant of the caller can be destroyed */
	value_type_destroy(three);

	EXPECT_EQ(array_three, template_test_class(template_instantiate(tpl, args, sizeof(args) / sizeof(args[0]))));

	EXPECT_EQ(1, impl.instantiate);

	/* A different constant is a different instance */
	args[1].v = four;

	struct class_type *array_four = template_test_class(template_instantiate(tpl, args, sizeof(args) / sizeof(args[0])));

	ASSERT_NE((struct class_type *)NULL, array_four);

	EXPECT_NE(array_three, array_four);

	EXPECT_STREQ("array<int, 4>", class_name(array_four));

	EXPECT_EQ(2, impl.instantiate);

	/* A constant of another type is a different instance */
	struct value_type *three_str = value_create_string("3", 1);

	ASSERT_NE((struct value_type *)NULL, three_str);

	args[1].v = three_str;

	struct class_type *array_str = template_test_class(template_instantiate(tpl, args, sizeof(args) / sizeof(args[0])));

	ASSERT_NE((struct class_type *)NULL, array_str);

	EXPECT_STREQ("array<int, \"3\">", class_name(array_str));

	EXPECT_EQ(3, impl.instantiate);

	template_destroy(tpl);

	EXPECT_EQ(3, impl.instance_destroy);

	value_type_destroy(three_str);
	value_type_destroy(other_three);
	value_type_destroy(four);
	value_type_destroy(int_type);
}

TEST_F(reflect_template_test, ContainerArgument)
{
	struct template_test_impl_type impl = { 0, 0, 0, 0 };

	struct template_type *tpl = template_create("tuple", TYPE_FUNCTION, &impl, &template_test_singleton);

	ASSERT_NE((struct template_type *)NULL, tpl);

	/* The creator holds a reference, released by template_destroy */
	EXPECT_EQ(0, template_increment_reference(tpl));

	EXPECT_EQ(0, template_add_parameter(tpl, "T"));

	struct value_type *list[] = { value_create_int(1), value_create_string("a", 1) };
	struct value_type *other_list[] = { value_create_int(1), value_create_string("a", 1) };
	struct value_type *different_list[] = { value_create_int(1), value_create_string("b", 1) };

	struct value_type *array = value_create_array(list, 2);
	struct value_type *other_array = value_create_array(other_list, 2);
	struct value_type *different_array = value_create_array(different_list, 2);

	ASSERT_NE((struct value_type *)NULL, array);
	ASSERT_NE((struct value_type *)NULL, other_array);
	ASSERT_NE((struct value_type *)NULL, different_array);

	struct template_argument_type args[] = {
		{ "T", array }
	};

	struct function_type *f = template_test_function(template_instantiate(tpl, args, sizeof(args) / sizeof(args[0])));

	ASSERT_NE((struct function_type *)NULL, f);

	/* Arrays are compared by their elements */
	args[0].v = other_array;

	EXPECT_EQ(f, template_test_function(template_instantiate(tpl, args, sizeof(args) / sizeof(args[0]))));

	EXPECT_EQ(1, impl.instantiate);

	args[0].v = different_array;

	EXPECT_NE(f, template_test_function(template_instantiate(tpl, args, sizeof(args) / sizeof(args[0]))));

	EXPECT_EQ(2, impl.instantiate);

	template_destroy(tpl);

	/* The arrays own their elements, so they are destroyed with them */
	value_type_destroy(array);
	value_type_destroy(other_array);
	value_type_destroy(different_array);
}

TEST_F(reflect_template_test, TypeLifetime)
{
	int type_destroyed = 0;

	struct template_type *tpl = template_create("identity", TYPE_FUNCTION, NULL, &template_test_singleton);

	ASSERT_NE((struct template_type *)NULL, tpl);

	/* The creator holds a reference, released by template_destroy */
	EXPECT_EQ(0, template_increment_reference(tpl));

	EXPECT_EQ(0, template_add_parameter(tpl, "T"));

	struct value_type *int_type = value_create_type(type_create(TYPE_INT, "int", &type_destroyed, &template_test_type_singleton));

	ASSERT_NE((struct value_type *)NULL, int_type);

	struct template_argument_type args[] = {
		{ "T", int_type }
	};

	ASSERT_NE((struct function_type *)NULL, template_test_function(template_instantiate(tpl, args, sizeof(args) / sizeof(args[0]))));

	/* The instance holds a reference to the type, so it survives the value of the caller */
	value_type_destroy(int_type);

	EXPECT_EQ(0, type_destroyed);

	/* The last reference is released with the instances of the template */
	template_destroy(tpl);

	EXPECT_EQ(1, type_destroyed);
}


TEST_F(reflect_template_test, ConcurrentDestroy){
	ASSERT_EQ((int)0, (int)metacall_initialize());

	for(int i=0; i<20000; ++i){
		struct template_test_impl_type impl = { 0, 0, 0, 0 };

		struct template_type *tpl = template_create("concurrent", TYPE_FUNCTION, &impl, &template_test_singleton);

		ASSERT_NE((struct template_type *)NULL, tpl);


		/*one reference for each thread  */

		EXPECT_EQ(0, template_increment_reference(tpl));
		EXPECT_EQ(0, template_increment_reference(tpl));

		std::atomic<int> ready(0);


		std::thread t1(template_destroy, tpl);

		std:: thread t2(template_destroy, tpl);

		t1.join();

		t2.join();

		ASSERT_EQ((int)1, (int)impl.destroy);

	}
}