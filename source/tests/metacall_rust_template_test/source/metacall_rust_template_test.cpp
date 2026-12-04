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

#include <metacall/metacall.hpp>

#include <cstdlib>
#include <initializer_list>
#include <iostream>
#include <string>
#include <vector>

using namespace metacall;

/* Templates to instantiate at load time, each element is { "<template>": [ "<type>", ... ] } */
using template_map = metacall::map_typed<std::string, metacall::array>;

/* The arguments of an instantiation are values borrowed by the template, so they are destroyed at the end of the scope */
class template_arguments
{
public:
	template_arguments(std::initializer_list<metacall_value_t *> list) :
		values(list) {}

	template_arguments(const template_arguments &) = delete;

	template_arguments &operator=(const template_arguments &) = delete;

	~template_arguments()
	{
		for (metacall_value_t *v : values)
		{
			metacall_value_destroy(v);
		}
	}

	metacall_value_t **data()
	{
		return values.data();
	}

	size_t size() const
	{
		return values.size();
	}

private:
	std::vector<metacall_value_t *> values;
};

/* The instance is a value owned by the template, so it is only unwrapped (not destroyed) */
static metacall_function_t *metacall_rust_template_function(metacall_value_t *v)
{
	if (v == NULL)
	{
		return NULL;
	}

	EXPECT_EQ((enum metacall_value_id)METACALL_FUNCTION, metacall_value_id(v));

	return metacall_value_to_function(v);
}

class metacall_rust_template_test : public testing::Test
{
protected:
	static void SetUpTestSuite()
	{
		metacall_print_info();

		ASSERT_EQ(0, metacall_initialize());

		/* Reproduces a bug when loading multiple files: each path was searched in the execution paths
		 * from where the previous path was found, instead of in all of them, so a second execution path
		 * after the scripts folder is needed (see FileWithoutLoadData) */
		const char *script_path = std::getenv("LOADER_SCRIPT_PATH");

		ASSERT_NE(script_path, nullptr);

		ASSERT_EQ(0, metacall_execution_path("rs", (std::string(script_path) + "/template_path").c_str()));
	}

	static void TearDownTestSuite()
	{
		metacall_destroy();
	}
};

TEST_F(metacall_rust_template_test, DefaultConstructor)
{
	const char script[] =
		"pub fn identity<T>(x: T) -> T {"
		"    x"
		"}"
		"pub fn pair<T, U>(a: T, b: U) -> U {"
		"    b"
		"}"
		"pub fn add<T: std::ops::Add<Output = T>>(a: T, b: T) -> T {"
		"    a + b"
		"}";

	template_map data{ { "templates", metacall::array(
										  template_map{ { "identity", metacall::array("f64") } },
										  template_map{ { "pair", metacall::array("i32", "f64") } }) } };

	int result = metacall_load_from_memory_ex(
		"rs",
		script,
		sizeof(script) - 1,
		NULL,
		data.to_raw());

	ASSERT_EQ(0, result);

	metacall_function_t *identity = metacall_function("identity::<f64>");
	void *pair = metacall_function("pair::<i32, f64>");

	std::cout << "identity::<f64>: " << identity << std::endl;
	std::cout << "pair::<i32, f64>: " << pair << std::endl;

	ASSERT_NE(identity, nullptr);
	ASSERT_NE(pair, nullptr);

	metacall_value_t *identity_ret = metacall::metacall("identity::<f64>", 42.5);

	ASSERT_NE(identity_ret, nullptr);
	EXPECT_EQ((double)metacall_value_to_double(identity_ret), 42.5);

	metacall_value_t *pair_ret = metacall::metacall("pair::<i32, f64>", 123, 3.14);

	ASSERT_NE(pair_ret, nullptr);
	EXPECT_EQ((double)metacall_value_to_double(pair_ret), 3.14);

	/* Templates in the global scope */
	metacall_template_t *identity_tpl = metacall_template("identity");
	metacall_template_t *pair_tpl = metacall_template("pair");

	ASSERT_NE(identity_tpl, nullptr);
	ASSERT_NE(pair_tpl, nullptr);

	EXPECT_EQ((size_t)1, metacall_template_size(identity_tpl));
	EXPECT_STREQ("T", metacall_template_parameter(identity_tpl, 0));
	EXPECT_EQ(nullptr, metacall_template_parameter(identity_tpl, 1));

	EXPECT_EQ((size_t)2, metacall_template_size(pair_tpl));
	EXPECT_STREQ("T", metacall_template_parameter(pair_tpl, 0));
	EXPECT_STREQ("U", metacall_template_parameter(pair_tpl, 1));
	EXPECT_EQ(nullptr, metacall_template_parameter(pair_tpl, 2));

	/* Templates and instantiations are not mixed */
	EXPECT_EQ(nullptr, metacall_function("identity"));
	EXPECT_EQ(nullptr, metacall_template("identity::<f64>"));
	EXPECT_EQ(nullptr, metacall_template("does_not_exist"));

	/* Invalid arguments */
	EXPECT_EQ((size_t)0, metacall_template_size(NULL));
	EXPECT_EQ(nullptr, metacall_template_parameter(NULL, 0));

	/* Instantiation through the API */
	struct metacall_loader_type f64_type, i32_type, f32_type;

	ASSERT_EQ(0, metacall_loader_type("rs", "f64", &f64_type));
	ASSERT_EQ(0, metacall_loader_type("rs", "i32", &i32_type));
	ASSERT_EQ(0, metacall_loader_type("rs", "f32", &f32_type));

	template_arguments identity_args = {
		metacall_value_create_type(f64_type.t)
	};

	template_arguments pair_args = {
		metacall_value_create_type(i32_type.t),
		metacall_value_create_type(f64_type.t)
	};

	/* The instantiations done at load time are cached in the template, so the same function is returned */
	EXPECT_EQ(identity, metacall_rust_template_function(metacall_template_instantiate(identity_tpl, identity_args.data(), identity_args.size())));
	EXPECT_EQ(identity, metacall_rust_template_function(metacall_template_instantiate(identity_tpl, identity_args.data(), identity_args.size())));
	EXPECT_EQ(pair, metacall_rust_template_function(metacall_template_instantiate(pair_tpl, pair_args.data(), pair_args.size())));

	{
		metacall_value_t *args[] = {
			metacall_value_create_double(7.5)
		};

		metacall_value_t *ret = metacallfv_s(metacall_rust_template_function(metacall_template_instantiate(identity_tpl, identity_args.data(), identity_args.size())), args, sizeof(args) / sizeof(args[0]));

		ASSERT_NE(ret, nullptr);
		EXPECT_EQ((double)metacall_value_to_double(ret), 7.5);

		metacall_value_destroy(ret);
		metacall_value_destroy(args[0]);
	}

	/* The instantiations not compiled at load time are compiled into a new crate */
	template_arguments f32_args = {
		metacall_value_create_type(f32_type.t)
	};

	metacall_function_t *identity_f32 = metacall_rust_template_function(metacall_template_instantiate(identity_tpl, f32_args.data(), f32_args.size()));

	ASSERT_NE(identity_f32, nullptr);

	/* The instantiation is cached in the template, it is not compiled again */
	EXPECT_EQ(identity_f32, metacall_rust_template_function(metacall_template_instantiate(identity_tpl, f32_args.data(), f32_args.size())));

	{
		metacall_value_t *args[] = {
			metacall_value_create_float(2.5f)
		};

		metacall_value_t *ret = metacallfv_s(identity_f32, args, sizeof(args) / sizeof(args[0]));

		ASSERT_NE(ret, nullptr);
		EXPECT_EQ((float)metacall_value_to_float(ret), 2.5f);

		metacall_value_destroy(ret);
		metacall_value_destroy(args[0]);
	}

	/* Templates with trait bounds */
	metacall_template_t *add_tpl = metacall_template("add");

	ASSERT_NE(add_tpl, nullptr);

	template_arguments add_i32_args = {
		metacall_value_create_type(i32_type.t)
	};

	metacall_function_t *add_i32 = metacall_rust_template_function(metacall_template_instantiate(add_tpl, add_i32_args.data(), add_i32_args.size()));

	ASSERT_NE(add_i32, nullptr);

	{
		metacall_value_t *args[] = {
			metacall_value_create_int(3),
			metacall_value_create_int(4)
		};

		metacall_value_t *ret = metacallfv_s(add_i32, args, sizeof(args) / sizeof(args[0]));

		ASSERT_NE(ret, nullptr);
		EXPECT_EQ((int)metacall_value_to_int(ret), 7);

		metacall_value_destroy(ret);
		metacall_value_destroy(args[0]);
		metacall_value_destroy(args[1]);
	}

	/* String does not implement Add<String>, so the instantiation does not compile */
	struct metacall_loader_type string_type;

	ASSERT_EQ(0, metacall_loader_type("rs", "std::string::String", &string_type));

	template_arguments add_string_args = {
		metacall_value_create_type(string_type.t)
	};

	EXPECT_EQ(nullptr, metacall_template_instantiate(add_tpl, add_string_args.data(), add_string_args.size()));

	/* The failed instantiation is not cached, the valid ones still work */
	EXPECT_EQ(add_i32, metacall_rust_template_function(metacall_template_instantiate(add_tpl, add_i32_args.data(), add_i32_args.size())));

	/* Invalid instantiations */
	EXPECT_EQ(nullptr, metacall_template_instantiate(identity_tpl, pair_args.data(), pair_args.size()));
	EXPECT_EQ(nullptr, metacall_template_instantiate(identity_tpl, NULL, 0));
	EXPECT_EQ(nullptr, metacall_template_instantiate(NULL, identity_args.data(), identity_args.size()));

	/* Templates in a private handle */
	const char handle_script[] =
		"pub fn wrap<V>(x: V) -> V {"
		"    x"
		"}";

	metacall_handle_t *handle = NULL;

	ASSERT_EQ(0, metacall_load_from_memory_ex("rs", handle_script, sizeof(handle_script) - 1, &handle, NULL));

	ASSERT_NE(handle, nullptr);

	metacall_template_t *wrap_tpl = metacall_handle_template(handle, "wrap");

	ASSERT_NE(wrap_tpl, nullptr);

	EXPECT_EQ((size_t)1, metacall_template_size(wrap_tpl));
	EXPECT_STREQ("V", metacall_template_parameter(wrap_tpl, 0));

	/* Instantiation of a template of a private handle, without instantiations at load time */
	struct metacall_loader_type i64_type;

	ASSERT_EQ(0, metacall_loader_type("rs", "i64", &i64_type));

	template_arguments wrap_args = {
		metacall_value_create_type(i64_type.t)
	};

	metacall_function_t *wrap_i64 = metacall_rust_template_function(metacall_template_instantiate(wrap_tpl, wrap_args.data(), wrap_args.size()));

	ASSERT_NE(wrap_i64, nullptr);

	{
		metacall_value_t *args[] = {
			metacall_value_create_long(1234567890123L)
		};

		metacall_value_t *ret = metacallfv_s(wrap_i64, args, sizeof(args) / sizeof(args[0]));

		ASSERT_NE(ret, nullptr);
		EXPECT_EQ((long)metacall_value_to_long(ret), 1234567890123L);

		metacall_value_destroy(ret);
		metacall_value_destroy(args[0]);
	}

	/* The handle is private, so its templates are not in the global scope */
	EXPECT_EQ(nullptr, metacall_template("wrap"));

	/* The templates of the global scope are not in the private handle */
	EXPECT_EQ(nullptr, metacall_handle_template(handle, "identity"));

	EXPECT_EQ(0, metacall_clear(handle));
}

TEST_F(metacall_rust_template_test, MemoryLoadData)
{
	const char script[] =
		"pub fn identity<T>(x: T) -> T { x }"
		"pub fn pair<T, U>(_a: T, b: U) -> U { b }";

	/* A successful load is cleared, so the same script can be loaded again */
	auto load = [&script](metacall_value_t *data) {
		metacall_handle_t *handle = NULL;
		int result = metacall_load_from_memory_ex("rs", script, sizeof(script) - 1, &handle, data);

		if (result == 0)
		{
			EXPECT_EQ(0, metacall_clear(handle));
		}

		return result;
	};

	/* The load data is not a map */
	EXPECT_NE(0, load(metacall::array("identity").to_raw()));

	/* The templates are not an array */
	EXPECT_NE(0, load(metacall::map_typed<std::string, std::string>{ { "templates", "identity" } }.to_raw()));

	/* An element of the templates is not a map */
	EXPECT_NE(0, load(template_map{ { "templates", metacall::array("identity") } }.to_raw()));

	/* An element of the templates has more than one name */
	EXPECT_NE(0, load(template_map{ { "templates", metacall::array(template_map{ { "identity", metacall::array("i64") }, { "pair", metacall::array("i32", "i64") } }) } }.to_raw()));

	/* The types of a template are not an array */
	EXPECT_NE(0, load(template_map{ { "templates", metacall::array(metacall::map_typed<std::string, std::string>{ { "identity", "i64" } }) } }.to_raw()));

	/* A type parameter does not accept a constant */
	EXPECT_NE(0, load(template_map{ { "templates", metacall::array(template_map{ { "identity", metacall::array(64) } }) } }.to_raw()));

	/* The nested template does not exist */
	EXPECT_NE(0, load(template_map{ { "templates", metacall::array(template_map{ { "identity", metacall::array(template_map{ { "Inner", metacall::array("i64", "i64") } }) } }) } }.to_raw()));

	/* A nested template must be a class template, Rust has no higher-kinded types */
	EXPECT_NE(0, load(template_map{ { "templates", metacall::array(template_map{ { "identity", metacall::array(template_map{ { "pair", metacall::array("i32", "i64") } }) } }) } }.to_raw()));

	/* The template does not exist */
	EXPECT_NE(0, load(template_map{ { "templates", metacall::array(template_map{ { "does_not_exist", metacall::array("i64") } }) } }.to_raw()));

	/* The template expects a different number of types */
	EXPECT_NE(0, load(template_map{ { "templates", metacall::array(template_map{ { "pair", metacall::array("i64") } }) } }.to_raw()));

	/* Without templates in the load data nothing is instantiated */
	{
		metacall::map_typed<std::string, std::string> data{ { "other", "value" } };
		metacall_handle_t *handle = NULL;

		ASSERT_EQ(0, metacall_load_from_memory_ex("rs", script, sizeof(script) - 1, &handle, data.to_raw()));

		EXPECT_NE(nullptr, metacall_handle_template(handle, "identity"));
		EXPECT_EQ(nullptr, metacall_handle_function(handle, "identity::<i64>"));

		EXPECT_EQ(0, metacall_clear(handle));
	}
}

/* Two files where only one declares the template, in both orders, it is instantiated
 * at load time in the file which declares it, and at run time through the handle */
TEST_F(metacall_rust_template_test, FileTemplateInOneFile)
{
	const char *orders[][2] = {
		{ "template_identity.rs", "template_twice.rs" },
		{ "template_twice.rs", "template_identity.rs" }
	};

	for (auto &scripts : orders)
	{
		template_map data{ { "templates", metacall::array(template_map{ { "identity", metacall::array("i64") } }) } };
		metacall_handle_t *handle = NULL;

		ASSERT_EQ(0, metacall_load_from_file_ex("rs", scripts, 2, &handle, data.to_raw()));

		{
			metacall::function<long, long> identity(handle, "identity::<i64>");
			metacall::function<int, int> twice(handle, "twice");

			EXPECT_EQ(1234567890123L, identity(1234567890123L).to_value());
			EXPECT_EQ(42, twice(21).to_value());

			/* Instantiation at run time, the instance is owned by the template */
			struct metacall_loader_type f64_type;

			ASSERT_EQ(0, metacall_loader_type("rs", "f64", &f64_type));

			template_arguments args = {
				metacall_value_create_type(f64_type.t)
			};

			metacall::function<double, double> identity_f64("identity::<f64>", metacall_template_instantiate(metacall_handle_template(handle, "identity"), args.data(), args.size()));

			EXPECT_EQ(2.5, identity_f64(2.5).to_value());
		}

		EXPECT_EQ(0, metacall_clear(handle));
	}
}

/* Two files where none declares the template, the load fails */
TEST_F(metacall_rust_template_test, FileTemplateNotFound)
{
	const char *scripts[] = { "template_twice.rs", "template_triple.rs" };
	template_map data{ { "templates", metacall::array(template_map{ { "identity", metacall::array("i64") } }) } };
	metacall_handle_t *handle = NULL;

	EXPECT_NE(0, metacall_load_from_file_ex("rs", scripts, sizeof(scripts) / sizeof(scripts[0]), &handle, data.to_raw()));
}

/* Two files which declare the same template, the load fails */
TEST_F(metacall_rust_template_test, FileTemplateInMoreThanOneFile)
{
	const char *scripts[] = { "template_identity.rs", "template_identity_other.rs" };
	template_map data{ { "templates", metacall::array(template_map{ { "identity", metacall::array("i64") } }) } };
	metacall_handle_t *handle = NULL;

	EXPECT_NE(0, metacall_load_from_file_ex("rs", scripts, sizeof(scripts) / sizeof(scripts[0]), &handle, data.to_raw()));
}

/* Two files without load data, the first one is found in the second execution path and the
 * second one in the first, so each path must be searched in all the execution paths */
TEST_F(metacall_rust_template_test, FileWithoutLoadData)
{
	const char *scripts[] = { "template_quadruple.rs", "template_twice.rs" };
	metacall_handle_t *handle = NULL;

	ASSERT_EQ(0, metacall_load_from_file_ex("rs", scripts, sizeof(scripts) / sizeof(scripts[0]), &handle, NULL));

	{
		metacall::function<int, int> quadruple(handle, "quadruple");
		metacall::function<int, int> twice(handle, "twice");

		EXPECT_EQ(20, quadruple(5).to_value());
		EXPECT_EQ(42, twice(21).to_value());
	}

	EXPECT_EQ(0, metacall_clear(handle));
}

/* Containers (Vec and HashMap) are types created from the signatures, the loader only stores
 * the instances (i.e: std::vec::Vec<i32>) by the name printed by the compiler (full path) */
TEST_F(metacall_rust_template_test, ContainerSignatures)
{
	const char script[] =
		"use std::collections::HashMap;\n"
		"pub fn sum(v: Vec<i32>) -> i32 { v.iter().sum() }\n"
		"pub fn nested(v: Vec<Vec<f64>>) -> Vec<Vec<f64>> { v }\n"
		"pub fn count(m: HashMap<String, i32>) -> i64 { m.len() as i64 }\n";

	metacall_handle_t *handle = NULL;

	ASSERT_EQ(0, metacall_load_from_memory_ex("rs", script, sizeof(script) - 1, &handle, NULL));

	enum metacall_value_id id;

	ASSERT_EQ(0, metacall_function_parameter_type(metacall_handle_function(handle, "sum"), 0, &id));
	EXPECT_EQ(METACALL_ARRAY, id);

	ASSERT_EQ(0, metacall_function_parameter_type(metacall_handle_function(handle, "nested"), 0, &id));
	EXPECT_EQ(METACALL_ARRAY, id);

	ASSERT_EQ(0, metacall_function_return_type(metacall_handle_function(handle, "nested"), &id));
	EXPECT_EQ(METACALL_ARRAY, id);

	ASSERT_EQ(0, metacall_function_parameter_type(metacall_handle_function(handle, "count"), 0, &id));
	EXPECT_EQ(METACALL_MAP, id);

	struct metacall_loader_type container_type;

	ASSERT_EQ(0, metacall_loader_type("rs", "std::vec::Vec<i32>", &container_type));
	EXPECT_EQ(METACALL_ARRAY, container_type.id);

	ASSERT_EQ(0, metacall_loader_type("rs", "std::vec::Vec<std::vec::Vec<f64>>", &container_type));
	EXPECT_EQ(METACALL_ARRAY, container_type.id);

	ASSERT_EQ(0, metacall_loader_type("rs", "std::collections::HashMap<std::string::String, i32>", &container_type));
	EXPECT_EQ(METACALL_MAP, container_type.id);

	/* The containers are not registered without their arguments, neither by their short name */
	EXPECT_NE(0, metacall_loader_type("rs", "Array", &container_type));
	EXPECT_NE(0, metacall_loader_type("rs", "Map", &container_type));
	EXPECT_NE(0, metacall_loader_type("rs", "Vec<i32>", &container_type));

	/* The values are converted as before */
	{
		metacall_value_t *values[] = {
			metacall_value_create_int(1),
			metacall_value_create_int(2),
			metacall_value_create_int(3)
		};

		metacall_value_t *args[] = {
			metacall_value_create_array(values, sizeof(values) / sizeof(values[0]))
		};

		metacall_value_t *ret = metacallhv_s(handle, "sum", args, sizeof(args) / sizeof(args[0]));

		ASSERT_NE(ret, nullptr);
		EXPECT_EQ(6, metacall_value_to_int(ret));

		metacall_value_destroy(ret);
		metacall_value_destroy(args[0]);
	}

	EXPECT_EQ(0, metacall_clear(handle));
}

/* The signature of an instantiation is obtained from the compiler, so the containers of generics
 * are substituted (i.e: Vec<T> becomes std::vec::Vec<i32>), and a container can be an argument */
TEST_F(metacall_rust_template_test, ContainerInstantiation)
{
	const char script[] =
		"pub fn identity<T>(x: T) -> T { x }\n"
		"pub fn first<T: Clone>(v: Vec<T>) -> T { v[0].clone() }\n"
		"pub fn wrap<T>(x: T) -> Vec<T> { vec![x] }\n";

	metacall_handle_t *handle = NULL;

	ASSERT_EQ(0, metacall_load_from_memory_ex("rs", script, sizeof(script) - 1, &handle, NULL));

	struct metacall_loader_type i32_type;

	ASSERT_EQ(0, metacall_loader_type("rs", "i32", &i32_type));

	template_arguments i32_args = {
		metacall_value_create_type(i32_type.t)
	};

	enum metacall_value_id id;

	metacall_function_t *first = metacall_rust_template_function(metacall_template_instantiate(metacall_handle_template(handle, "first"), i32_args.data(), i32_args.size()));

	ASSERT_NE(first, nullptr);

	ASSERT_EQ(0, metacall_function_parameter_type(first, 0, &id));
	EXPECT_EQ(METACALL_ARRAY, id);

	ASSERT_EQ(0, metacall_function_return_type(first, &id));
	EXPECT_EQ(METACALL_INT, id);

	metacall_function_t *wrap = metacall_rust_template_function(metacall_template_instantiate(metacall_handle_template(handle, "wrap"), i32_args.data(), i32_args.size()));

	ASSERT_NE(wrap, nullptr);

	ASSERT_EQ(0, metacall_function_parameter_type(wrap, 0, &id));
	EXPECT_EQ(METACALL_INT, id);

	ASSERT_EQ(0, metacall_function_return_type(wrap, &id));
	EXPECT_EQ(METACALL_ARRAY, id);

	{
		metacall_value_t *values[] = {
			metacall_value_create_int(7),
			metacall_value_create_int(8),
			metacall_value_create_int(9)
		};

		metacall_value_t *args[] = {
			metacall_value_create_array(values, sizeof(values) / sizeof(values[0]))
		};

		metacall_value_t *ret = metacallfv_s(first, args, sizeof(args) / sizeof(args[0]));

		ASSERT_NE(ret, nullptr);
		EXPECT_EQ(7, metacall_value_to_int(ret));

		metacall_value_destroy(ret);
		metacall_value_destroy(args[0]);
	}

	/* The container type created by the signature of first::<i32> is the argument of identity */
	struct metacall_loader_type vec_type;

	ASSERT_EQ(0, metacall_loader_type("rs", "std::vec::Vec<i32>", &vec_type));

	template_arguments vec_args = {
		metacall_value_create_type(vec_type.t)
	};

	metacall_function_t *identity = metacall_rust_template_function(metacall_template_instantiate(metacall_handle_template(handle, "identity"), vec_args.data(), vec_args.size()));

	ASSERT_NE(identity, nullptr);

	ASSERT_EQ(0, metacall_function_parameter_type(identity, 0, &id));
	EXPECT_EQ(METACALL_ARRAY, id);

	{
		metacall_value_t *values[] = {
			metacall_value_create_int(4),
			metacall_value_create_int(5)
		};

		metacall_value_t *args[] = {
			metacall_value_create_array(values, sizeof(values) / sizeof(values[0]))
		};

		metacall_value_t *ret = metacallfv_s(identity, args, sizeof(args) / sizeof(args[0]));

		ASSERT_NE(ret, nullptr);
		ASSERT_EQ(METACALL_ARRAY, metacall_value_id(ret));
		ASSERT_EQ((size_t)2, metacall_value_count(ret));

		metacall_value_t **array = metacall_value_to_array(ret);

		EXPECT_EQ(4, metacall_value_to_int(array[0]));
		EXPECT_EQ(5, metacall_value_to_int(array[1]));

		metacall_value_destroy(ret);
		metacall_value_destroy(args[0]);
	}

	EXPECT_EQ(0, metacall_clear(handle));
}

/* A container in the load data, the type of the argument is obtained from the compiler, so the
 * instantiation at run time with the same type returns the one compiled at load time */
TEST_F(metacall_rust_template_test, ContainerLoadData)
{
	const char script[] = "pub fn identity<T>(x: T) -> T { x }\n";

	template_map data{ { "templates", metacall::array(template_map{ { "identity", metacall::array("std::vec::Vec<i32>") } }) } };

	metacall_handle_t *handle = NULL;

	ASSERT_EQ(0, metacall_load_from_memory_ex("rs", script, sizeof(script) - 1, &handle, data.to_raw()));

	metacall_function_t *loaded = metacall_handle_function(handle, "identity::<std::vec::Vec<i32>>");

	ASSERT_NE(loaded, nullptr);

	enum metacall_value_id id;

	ASSERT_EQ(0, metacall_function_parameter_type(loaded, 0, &id));
	EXPECT_EQ(METACALL_ARRAY, id);

	struct metacall_loader_type vec_type;

	ASSERT_EQ(0, metacall_loader_type("rs", "std::vec::Vec<i32>", &vec_type));

	template_arguments vec_args = {
		metacall_value_create_type(vec_type.t)
	};

	EXPECT_EQ(loaded, metacall_rust_template_function(metacall_template_instantiate(metacall_handle_template(handle, "identity"), vec_args.data(), vec_args.size())));

	EXPECT_EQ(0, metacall_clear(handle));
}

/* An optional value has the type of its value, and the null value is None */
TEST_F(metacall_rust_template_test, OptionType)
{
	const char script[] =
		"pub fn find(id: i32) -> Option<String> { if id == 1 { Some(String::from(\"one\")) } else { None } }\n"
		"pub fn or_default(x: Option<i32>) -> i32 { x.unwrap_or(-1) }\n"
		"pub fn identity<T>(x: T) -> T { x }\n";

	metacall_handle_t *handle = NULL;

	ASSERT_EQ(0, metacall_load_from_memory_ex("rs", script, sizeof(script) - 1, &handle, NULL));

	enum metacall_value_id id;

	ASSERT_EQ(0, metacall_function_return_type(metacall_handle_function(handle, "find"), &id));
	EXPECT_EQ(METACALL_STRING, id);

	ASSERT_EQ(0, metacall_function_parameter_type(metacall_handle_function(handle, "or_default"), 0, &id));
	EXPECT_EQ(METACALL_INT, id);

	struct metacall_loader_type option_type;

	ASSERT_EQ(0, metacall_loader_type("rs", "std::option::Option<std::string::String>", &option_type));
	EXPECT_EQ(METACALL_STRING, option_type.id);

	ASSERT_EQ(0, metacall_loader_type("rs", "std::option::Option<i32>", &option_type));
	EXPECT_EQ(METACALL_INT, option_type.id);

	/* Some is the value and None is the null value */
	{
		metacall_value_t *args[] = { metacall_value_create_int(1) };
		metacall_value_t *ret = metacallhv_s(handle, "find", args, sizeof(args) / sizeof(args[0]));

		ASSERT_NE(ret, nullptr);
		ASSERT_EQ(METACALL_STRING, metacall_value_id(ret));
		EXPECT_STREQ("one", metacall_value_to_string(ret));

		metacall_value_destroy(ret);
		metacall_value_destroy(args[0]);
	}

	{
		metacall_value_t *args[] = { metacall_value_create_int(2) };
		metacall_value_t *ret = metacallhv_s(handle, "find", args, sizeof(args) / sizeof(args[0]));

		ASSERT_NE(ret, nullptr);
		EXPECT_EQ(METACALL_NULL, metacall_value_id(ret));

		metacall_value_destroy(ret);
		metacall_value_destroy(args[0]);
	}

	{
		metacall_value_t *args[] = { metacall_value_create_null() };
		metacall_value_t *ret = metacallhv_s(handle, "or_default", args, sizeof(args) / sizeof(args[0]));

		ASSERT_NE(ret, nullptr);
		EXPECT_EQ(-1, metacall_value_to_int(ret));

		metacall_value_destroy(ret);
		metacall_value_destroy(args[0]);
	}

	{
		metacall_value_t *args[] = { metacall_value_create_int(5) };
		metacall_value_t *ret = metacallhv_s(handle, "or_default", args, sizeof(args) / sizeof(args[0]));

		ASSERT_NE(ret, nullptr);
		EXPECT_EQ(5, metacall_value_to_int(ret));

		metacall_value_destroy(ret);
		metacall_value_destroy(args[0]);
	}

	/* An optional value can be the argument of a template */
	template_arguments option_args = {
		metacall_value_create_type(option_type.t)
	};

	metacall_function_t *identity = metacall_rust_template_function(metacall_template_instantiate(metacall_handle_template(handle, "identity"), option_args.data(), option_args.size()));

	ASSERT_NE(identity, nullptr);

	{
		metacall_value_t *args[] = { metacall_value_create_null() };
		metacall_value_t *ret = metacallfv_s(identity, args, sizeof(args) / sizeof(args[0]));

		ASSERT_NE(ret, nullptr);
		EXPECT_EQ(METACALL_NULL, metacall_value_id(ret));

		metacall_value_destroy(ret);
		metacall_value_destroy(args[0]);
	}

	{
		metacall_value_t *args[] = { metacall_value_create_int(3) };
		metacall_value_t *ret = metacallfv_s(identity, args, sizeof(args) / sizeof(args[0]));

		ASSERT_NE(ret, nullptr);
		EXPECT_EQ(3, metacall_value_to_int(ret));

		metacall_value_destroy(ret);
		metacall_value_destroy(args[0]);
	}

	EXPECT_EQ(0, metacall_clear(handle));
}

/* Pointers have the type of their pointee (i.e: *mut i32), they are created like the containers */
TEST_F(metacall_rust_template_test, PointerType)
{
	const char script[] =
		"pub fn address(x: *mut i32) -> *mut i32 { x }\n"
		"pub fn read(x: *const i32) -> i32 { unsafe { *x } }\n"
		"pub fn opaque(x: *mut std::ffi::c_void) -> *mut std::ffi::c_void { x }\n"
		"pub fn identity<T>(x: T) -> T { x }\n";

	metacall_handle_t *handle = NULL;

	ASSERT_EQ(0, metacall_load_from_memory_ex("rs", script, sizeof(script) - 1, &handle, NULL));

	enum metacall_value_id id;

	ASSERT_EQ(0, metacall_function_parameter_type(metacall_handle_function(handle, "address"), 0, &id));
	EXPECT_EQ(METACALL_PTR, id);

	ASSERT_EQ(0, metacall_function_return_type(metacall_handle_function(handle, "address"), &id));
	EXPECT_EQ(METACALL_PTR, id);

	ASSERT_EQ(0, metacall_function_parameter_type(metacall_handle_function(handle, "read"), 0, &id));
	EXPECT_EQ(METACALL_PTR, id);

	struct metacall_loader_type pointer_type;

	ASSERT_EQ(0, metacall_loader_type("rs", "*const i32", &pointer_type));
	EXPECT_EQ(METACALL_PTR, pointer_type.id);

	ASSERT_EQ(0, metacall_loader_type("rs", "*mut std::ffi::c_void", &pointer_type));
	EXPECT_EQ(METACALL_PTR, pointer_type.id);

	ASSERT_EQ(0, metacall_loader_type("rs", "*mut i32", &pointer_type));
	EXPECT_EQ(METACALL_PTR, pointer_type.id);

	/* The pointer is passed and returned as it is */
	int value = 42;

	{
		metacall_value_t *args[] = { metacall_value_create_ptr(&value) };
		metacall_value_t *ret = metacallhv_s(handle, "read", args, sizeof(args) / sizeof(args[0]));

		ASSERT_NE(ret, nullptr);
		EXPECT_EQ(42, metacall_value_to_int(ret));

		metacall_value_destroy(ret);
		metacall_value_destroy(args[0]);
	}

	{
		metacall_value_t *args[] = { metacall_value_create_ptr(&value) };
		metacall_value_t *ret = metacallhv_s(handle, "address", args, sizeof(args) / sizeof(args[0]));

		ASSERT_NE(ret, nullptr);
		ASSERT_EQ(METACALL_PTR, metacall_value_id(ret));
		EXPECT_EQ((void *)&value, metacall_value_to_ptr(ret));

		metacall_value_destroy(ret);
		metacall_value_destroy(args[0]);
	}

	/* A pointer can be the argument of a template */
	template_arguments pointer_args = {
		metacall_value_create_type(pointer_type.t)
	};

	metacall_function_t *identity = metacall_rust_template_function(metacall_template_instantiate(metacall_handle_template(handle, "identity"), pointer_args.data(), pointer_args.size()));

	ASSERT_NE(identity, nullptr);

	ASSERT_EQ(0, metacall_function_parameter_type(identity, 0, &id));
	EXPECT_EQ(METACALL_PTR, id);

	{
		metacall_value_t *args[] = { metacall_value_create_ptr(&value) };
		metacall_value_t *ret = metacallfv_s(identity, args, sizeof(args) / sizeof(args[0]));

		ASSERT_NE(ret, nullptr);
		EXPECT_EQ((void *)&value, metacall_value_to_ptr(ret));

		metacall_value_destroy(ret);
		metacall_value_destroy(args[0]);
	}

	EXPECT_EQ(0, metacall_clear(handle));
}

/* Generic structs are class templates, they are registered with their type parameters and
 * they are instantiated at run time, the class has the types of the arguments */
TEST_F(metacall_rust_template_test, ClassTemplate)
{
	const char script[] =
		"pub struct Point<T> { pub x: T, pub y: T }\n"
		"impl<T: Copy + std::ops::Add<Output = T>> Point<T> {\n"
		"    pub fn new(x: T, y: T) -> Self { Point { x, y } }\n"
		"    pub fn sum(&self) -> T { self.x + self.y }\n"
		"    pub fn twice(value: T) -> T { value + value }\n"
		"}\n"
		"pub struct Pair<T, U> { pub first: T, pub second: U }\n";

	metacall_handle_t *handle = NULL;

	ASSERT_EQ(0, metacall_load_from_memory_ex("rs", script, sizeof(script) - 1, &handle, NULL));

	metacall_template_t *point_tpl = metacall_handle_template(handle, "Point");

	ASSERT_NE(point_tpl, nullptr);

	EXPECT_EQ((size_t)1, metacall_template_size(point_tpl));
	EXPECT_STREQ("T", metacall_template_parameter(point_tpl, 0));

	metacall_template_t *pair_tpl = metacall_handle_template(handle, "Pair");

	ASSERT_NE(pair_tpl, nullptr);

	EXPECT_EQ((size_t)2, metacall_template_size(pair_tpl));
	EXPECT_STREQ("T", metacall_template_parameter(pair_tpl, 0));
	EXPECT_STREQ("U", metacall_template_parameter(pair_tpl, 1));

	/* Instantiation at run time, the class is compiled into a new crate */
	struct metacall_loader_type i32_type;

	ASSERT_EQ(0, metacall_loader_type("rs", "i32", &i32_type));

	template_arguments args = {
		metacall_value_create_type(i32_type.t)
	};

	metacall_value_t *point_v = metacall_template_instantiate(point_tpl, args.data(), args.size());

	ASSERT_NE(point_v, nullptr);
	ASSERT_EQ(METACALL_CLASS, metacall_value_id(point_v));

	/* The instantiation is cached in the template, it is not compiled again */
	EXPECT_EQ(point_v, metacall_template_instantiate(point_tpl, args.data(), args.size()));

	metacall_class_t *point = metacall_value_to_class(point_v);

	/* The object is created with the constructor (new) */
	metacall_value_t *constructor_args[] = {
		metacall_value_create_int(3),
		metacall_value_create_int(4)
	};

	metacall_value_t *object_v = metacall_class_new(point, "point", constructor_args, sizeof(constructor_args) / sizeof(constructor_args[0]));

	metacall_value_destroy(constructor_args[0]);
	metacall_value_destroy(constructor_args[1]);

	ASSERT_NE(object_v, nullptr);
	ASSERT_EQ(METACALL_OBJECT, metacall_value_id(object_v));

	metacall_object_t *object = metacall_value_to_object(object_v);

	/* Get and set the fields */
	{
		metacall_value_t *x = metacall_object_get(object, "x");

		ASSERT_NE(x, nullptr);
		ASSERT_EQ(METACALL_INT, metacall_value_id(x));
		EXPECT_EQ(3, metacall_value_to_int(x));

		metacall_value_destroy(x);

		metacall_value_t *value = metacall_value_create_int(10);

		EXPECT_EQ(0, metacall_object_set(object, "x", value));

		metacall_value_destroy(value);

		x = metacall_object_get(object, "x");

		ASSERT_NE(x, nullptr);
		EXPECT_EQ(10, metacall_value_to_int(x));

		metacall_value_destroy(x);
	}

	/* Call a method */
	{
		metacall_value_t *ret = metacallv_object(object, "sum", metacall_null_args, 0);

		ASSERT_NE(ret, nullptr);
		ASSERT_EQ(METACALL_INT, metacall_value_id(ret));
		EXPECT_EQ(14, metacall_value_to_int(ret));

		metacall_value_destroy(ret);
	}

	/* Call a static method */
	{
		metacall_value_t *static_args[] = { metacall_value_create_int(5) };
		metacall_value_t *ret = metacallv_class(point, "twice", static_args, sizeof(static_args) / sizeof(static_args[0]));

		ASSERT_NE(ret, nullptr);
		ASSERT_EQ(METACALL_INT, metacall_value_id(ret));
		EXPECT_EQ(10, metacall_value_to_int(ret));

		metacall_value_destroy(ret);
		metacall_value_destroy(static_args[0]);
	}

	metacall_value_destroy(object_v);

	EXPECT_EQ(0, metacall_clear(handle));
}

/* A class template in the load data is instantiated at load time and registered by its name
 * (there is no metacall_handle_class, so the script is loaded in the global scope) */
TEST_F(metacall_rust_template_test, ClassTemplateLoadData)
{
	const char script[] =
		"pub struct Vector<T> { pub x: T, pub y: T }\n"
		"impl<T: Copy + std::ops::Add<Output = T>> Vector<T> {\n"
		"    pub fn new(x: T, y: T) -> Self { Vector { x, y } }\n"
		"    pub fn sum(&self) -> T { self.x + self.y }\n"
		"    pub fn twice(value: T) -> T { value + value }\n"
		"}\n";

	template_map data{ { "templates", metacall::array(template_map{ { "Vector", metacall::array("i32") } }) } };

	ASSERT_EQ(0, metacall_load_from_memory_ex("rs", script, sizeof(script) - 1, NULL, data.to_raw()));

	metacall_class_t *vector = metacall_class("Vector<i32>");

	ASSERT_NE(vector, nullptr);

	/* The object is created with the constructor (new) */
	metacall_value_t *constructor_args[] = {
		metacall_value_create_int(1),
		metacall_value_create_int(2)
	};

	metacall_value_t *object_v = metacall_class_new(vector, "vector", constructor_args, sizeof(constructor_args) / sizeof(constructor_args[0]));

	metacall_value_destroy(constructor_args[0]);
	metacall_value_destroy(constructor_args[1]);

	ASSERT_NE(object_v, nullptr);
	ASSERT_EQ(METACALL_OBJECT, metacall_value_id(object_v));

	metacall_object_t *object = metacall_value_to_object(object_v);

	/* Get and set the fields */
	{
		metacall_value_t *y = metacall_object_get(object, "y");

		ASSERT_NE(y, nullptr);
		ASSERT_EQ(METACALL_INT, metacall_value_id(y));
		EXPECT_EQ(2, metacall_value_to_int(y));

		metacall_value_destroy(y);

		metacall_value_t *value = metacall_value_create_int(5);

		EXPECT_EQ(0, metacall_object_set(object, "y", value));

		metacall_value_destroy(value);

		y = metacall_object_get(object, "y");

		ASSERT_NE(y, nullptr);
		EXPECT_EQ(5, metacall_value_to_int(y));

		metacall_value_destroy(y);
	}

	/* Call a method */
	{
		metacall_value_t *ret = metacallv_object(object, "sum", metacall_null_args, 0);

		ASSERT_NE(ret, nullptr);
		ASSERT_EQ(METACALL_INT, metacall_value_id(ret));
		EXPECT_EQ(6, metacall_value_to_int(ret));

		metacall_value_destroy(ret);
	}

	/* Call a static method */
	{
		metacall_value_t *static_args[] = { metacall_value_create_int(4) };
		metacall_value_t *ret = metacallv_class(vector, "twice", static_args, sizeof(static_args) / sizeof(static_args[0]));

		ASSERT_NE(ret, nullptr);
		ASSERT_EQ(METACALL_INT, metacall_value_id(ret));
		EXPECT_EQ(8, metacall_value_to_int(ret));

		metacall_value_destroy(ret);
		metacall_value_destroy(static_args[0]);
	}

	metacall_value_destroy(object_v);

	/* The instantiation at run time with the same type returns the one compiled at load time */
	struct metacall_loader_type i32_type;

	ASSERT_EQ(0, metacall_loader_type("rs", "i32", &i32_type));

	template_arguments args = {
		metacall_value_create_type(i32_type.t)
	};

	metacall_value_t *vector_v = metacall_template_instantiate(metacall_template("Vector"), args.data(), args.size());

	ASSERT_NE(vector_v, nullptr);
	ASSERT_EQ(METACALL_CLASS, metacall_value_id(vector_v));
	EXPECT_EQ(vector, metacall_value_to_class(vector_v));
}

/* The instantiations of the class templates are classes, so the fields, arguments and return values of
 * their types are objects of the instantiated class (i.e: Cell<i32>), in the crate of the template and in
 * the crates of the instantiations compiled after load */
TEST_F(metacall_rust_template_test, ClassTemplateField)
{
	const char script[] =
		"#[derive(Clone)]\n"
		"pub struct Cell<T> { pub value: T }\n"
		"impl<T: Copy> Cell<T> {\n"
		"    pub fn new(value: T) -> Self { Cell { value } }\n"
		"    pub fn get(&self) -> T { self.value }\n"
		"}\n"
		"pub struct Holder { pub cell: Cell<i32> }\n"
		"impl Holder {\n"
		"    pub fn new(value: i32) -> Self { Holder { cell: Cell::new(value) } }\n"
		"    pub fn make(value: i32) -> Cell<i32> { Cell::new(value) }\n"
		"    pub fn read(cell: &Cell<i32>) -> i32 { cell.value }\n"
		"}\n"
		"pub struct Duo<T> { pub left: Cell<T> }\n"
		"impl<T: Copy> Duo<T> {\n"
		"    pub fn new(value: T) -> Self { Duo { left: Cell::new(value) } }\n"
		"}\n";

	/* The class Cell<i32> is instantiated at load time */
	template_map data{ { "templates", metacall::array(template_map{ { "Cell", metacall::array("i32") } }) } };

	metacall_handle_t *handle = NULL;

	ASSERT_EQ(0, metacall_load_from_memory_ex("rs", script, sizeof(script) - 1, &handle, data.to_raw()));

	metacall_class_t *holder_class = metacall_handle_class(handle, "Holder");
	ASSERT_NE(holder_class, nullptr);

	metacall_value_t *holder_args[] = {
		metacall_value_create_int(5)
	};

	metacall_value_t *holder_v = metacall_class_new(holder_class, "holder", holder_args, 1);
	metacall_value_destroy(holder_args[0]);
	ASSERT_NE(holder_v, nullptr);

	metacall_object_t *holder = metacall_value_to_object(holder_v);

	/* The field is an object of Cell<i32> */
	metacall_value_t *cell_v = metacall_object_get(holder, "cell");
	ASSERT_NE(cell_v, nullptr);
	ASSERT_EQ(METACALL_OBJECT, metacall_value_id(cell_v));

	metacall_value_t *ret = metacallv_object(metacall_value_to_object(cell_v), "get", metacall_null_args, 0);
	ASSERT_NE(ret, nullptr);
	EXPECT_EQ(5, metacall_value_to_int(ret));
	metacall_value_destroy(ret);

	/* Static method returning a Cell<i32> and taking a &Cell<i32> */
	metacall_value_t *make_args[] = {
		metacall_value_create_int(7)
	};

	metacall_value_t *made_v = metacallv_class(holder_class, "make", make_args, 1);
	metacall_value_destroy(make_args[0]);
	ASSERT_NE(made_v, nullptr);
	ASSERT_EQ(METACALL_OBJECT, metacall_value_id(made_v));

	ret = metacallv_object(metacall_value_to_object(made_v), "get", metacall_null_args, 0);
	EXPECT_EQ(7, metacall_value_to_int(ret));
	metacall_value_destroy(ret);
	metacall_value_destroy(made_v);

	metacall_value_t *read_args[] = { cell_v };
	ret = metacallv_class(holder_class, "read", read_args, 1);
	ASSERT_NE(ret, nullptr);
	EXPECT_EQ(5, metacall_value_to_int(ret));
	metacall_value_destroy(ret);

	metacall_value_destroy(cell_v);
	metacall_value_destroy(holder_v);

	/* Instantiations compiled after load, the field left of Duo<i64> is a Cell<i64> */
	struct metacall_loader_type i64_type;

	ASSERT_EQ(0, metacall_loader_type("rs", "i64", &i64_type));

	template_arguments args = {
		metacall_value_create_type(i64_type.t)
	};

	metacall_template_t *cell_tpl = metacall_handle_template(handle, "Cell");
	ASSERT_NE(cell_tpl, nullptr);

	ASSERT_NE(nullptr, metacall_template_instantiate(cell_tpl, args.data(), args.size()));

	metacall_template_t *duo_tpl = metacall_handle_template(handle, "Duo");
	ASSERT_NE(duo_tpl, nullptr);

	metacall_value_t *duo_class_v = metacall_template_instantiate(duo_tpl, args.data(), args.size());
	ASSERT_NE(duo_class_v, nullptr);
	ASSERT_EQ(METACALL_CLASS, metacall_value_id(duo_class_v));

	metacall_value_t *duo_args[] = {
		metacall_value_create_long(9)
	};

	metacall_value_t *duo_v = metacall_class_new(metacall_value_to_class(duo_class_v), "duo", duo_args, 1);
	metacall_value_destroy(duo_args[0]);
	ASSERT_NE(duo_v, nullptr);

	metacall_value_t *left_v = metacall_object_get(metacall_value_to_object(duo_v), "left");
	ASSERT_NE(left_v, nullptr);
	ASSERT_EQ(METACALL_OBJECT, metacall_value_id(left_v));

	ret = metacallv_object(metacall_value_to_object(left_v), "get", metacall_null_args, 0);
	ASSERT_NE(ret, nullptr);
	EXPECT_EQ(9, metacall_value_to_long(ret));
	metacall_value_destroy(ret);

	metacall_value_destroy(left_v);
	metacall_value_destroy(duo_v);

	EXPECT_EQ(0, metacall_clear(handle));
}

TEST_F(metacall_rust_template_test, ClassArgument)
{
	const char script[] =
		"#[derive(Clone)]\n"
		"pub struct Inner { pub value: i64 }\n"
		"impl Inner {\n"
		"    pub fn new(value: i64) -> Self { Inner { value } }\n"
		"    pub fn get(&self) -> i64 { self.value }\n"
		"}\n"
		"pub struct Handle { pub id: i64 }\n"
		"impl Handle {\n"
		"    pub fn new(id: i64) -> Self { Handle { id } }\n"
		"}\n"
		"#[derive(Clone)]\n"
		"pub struct Cell<T> { pub value: T }\n"
		"impl<T: Clone> Cell<T> {\n"
		"    pub fn new(value: T) -> Self { Cell { value } }\n"
		"    pub fn get(&self) -> T { self.value.clone() }\n"
		"}\n"
		"pub fn identity<T>(x: T) -> T { x }\n"
		"pub fn peek<T: Clone>(x: &T) -> T { x.clone() }\n";

	metacall_handle_t *handle = NULL;

	ASSERT_EQ(0, metacall_load_from_memory_ex("rs", script, sizeof(script) - 1, &handle, NULL));

	metacall_class_t *inner_class = metacall_handle_class(handle, "Inner");
	ASSERT_NE(inner_class, nullptr);

	metacall_value_t *inner_args[] = {
		metacall_value_create_long(3)
	};

	metacall_value_t *inner_v = metacall_class_new(inner_class, "inner", inner_args, 1);
	metacall_value_destroy(inner_args[0]);
	ASSERT_NE(inner_v, nullptr);

	template_arguments inner_arg = {
		metacall_value_create_class(inner_class)
	};

	/* Function templates, the object is cloned by value and borrowed by reference */
	metacall_template_t *identity_tpl = metacall_handle_template(handle, "identity");
	ASSERT_NE(identity_tpl, nullptr);

	metacall_value_t *identity_v = metacall_template_instantiate(identity_tpl, inner_arg.data(), inner_arg.size());
	ASSERT_NE(identity_v, nullptr);
	ASSERT_EQ(METACALL_FUNCTION, metacall_value_id(identity_v));

	metacall_value_t *call_args[] = { inner_v };
	metacall_value_t *ret = metacallfv_s(metacall_value_to_function(identity_v), call_args, 1);
	ASSERT_NE(ret, nullptr);
	ASSERT_EQ(METACALL_OBJECT, metacall_value_id(ret));

	metacall_value_t *value = metacallv_object(metacall_value_to_object(ret), "get", metacall_null_args, 0);
	ASSERT_NE(value, nullptr);
	EXPECT_EQ(3, metacall_value_to_long(value));
	metacall_value_destroy(value);
	metacall_value_destroy(ret);

	metacall_template_t *peek_tpl = metacall_handle_template(handle, "peek");
	ASSERT_NE(peek_tpl, nullptr);

	metacall_value_t *peek_v = metacall_template_instantiate(peek_tpl, inner_arg.data(), inner_arg.size());
	ASSERT_NE(peek_v, nullptr);

	ret = metacallfv_s(metacall_value_to_function(peek_v), call_args, 1);
	ASSERT_NE(ret, nullptr);
	ASSERT_EQ(METACALL_OBJECT, metacall_value_id(ret));

	value = metacallv_object(metacall_value_to_object(ret), "get", metacall_null_args, 0);
	EXPECT_EQ(3, metacall_value_to_long(value));
	metacall_value_destroy(value);
	metacall_value_destroy(ret);

	/* Class templates, the field value of Cell<Inner> is an Inner object */
	metacall_template_t *cell_tpl = metacall_handle_template(handle, "Cell");
	ASSERT_NE(cell_tpl, nullptr);

	metacall_value_t *cell_class_v = metacall_template_instantiate(cell_tpl, inner_arg.data(), inner_arg.size());
	ASSERT_NE(cell_class_v, nullptr);
	ASSERT_EQ(METACALL_CLASS, metacall_value_id(cell_class_v));

	metacall_class_t *cell_class = metacall_value_to_class(cell_class_v);

	metacall_value_t *cell_args[] = { inner_v };
	metacall_value_t *cell_v = metacall_class_new(cell_class, "cell", cell_args, 1);
	ASSERT_NE(cell_v, nullptr);

	metacall_value_t *field_v = metacall_object_get(metacall_value_to_object(cell_v), "value");
	ASSERT_NE(field_v, nullptr);
	ASSERT_EQ(METACALL_OBJECT, metacall_value_id(field_v));

	value = metacallv_object(metacall_value_to_object(field_v), "get", metacall_null_args, 0);
	EXPECT_EQ(3, metacall_value_to_long(value));
	metacall_value_destroy(value);
	metacall_value_destroy(field_v);

	ret = metacallv_object(metacall_value_to_object(cell_v), "get", metacall_null_args, 0);
	ASSERT_NE(ret, nullptr);
	ASSERT_EQ(METACALL_OBJECT, metacall_value_id(ret));

	value = metacallv_object(metacall_value_to_object(ret), "get", metacall_null_args, 0);
	EXPECT_EQ(3, metacall_value_to_long(value));
	metacall_value_destroy(value);
	metacall_value_destroy(ret);

	/* An instantiation is a class of the crate too (i.e: Cell<Cell<Inner>>) */
	template_arguments cell_arg = {
		metacall_value_create_class(cell_class)
	};

	metacall_value_t *nested_class_v = metacall_template_instantiate(cell_tpl, cell_arg.data(), cell_arg.size());
	ASSERT_NE(nested_class_v, nullptr);

	metacall_value_t *nested_args[] = { cell_v };
	metacall_value_t *nested_v = metacall_class_new(metacall_value_to_class(nested_class_v), "nested", nested_args, 1);
	ASSERT_NE(nested_v, nullptr);

	field_v = metacall_object_get(metacall_value_to_object(nested_v), "value");
	ASSERT_NE(field_v, nullptr);
	ASSERT_EQ(METACALL_OBJECT, metacall_value_id(field_v));

	metacall_value_t *inner_field_v = metacall_object_get(metacall_value_to_object(field_v), "value");
	ASSERT_NE(inner_field_v, nullptr);
	ASSERT_EQ(METACALL_OBJECT, metacall_value_id(inner_field_v));

	value = metacallv_object(metacall_value_to_object(inner_field_v), "get", metacall_null_args, 0);
	EXPECT_EQ(3, metacall_value_to_long(value));
	metacall_value_destroy(value);
	metacall_value_destroy(inner_field_v);
	metacall_value_destroy(field_v);

	/* A class which does not implement Clone cannot be passed by value */
	metacall_class_t *handle_class = metacall_handle_class(handle, "Handle");
	ASSERT_NE(handle_class, nullptr);

	template_arguments handle_arg = {
		metacall_value_create_class(handle_class)
	};

	EXPECT_EQ(nullptr, metacall_template_instantiate(identity_tpl, handle_arg.data(), handle_arg.size()));

	/* Rust has no higher-kinded types, a template cannot be an argument */
	template_arguments template_arg = {
		metacall_value_create_template(cell_tpl)
	};

	EXPECT_EQ(nullptr, metacall_template_instantiate(identity_tpl, template_arg.data(), template_arg.size()));

	/* The instantiations are owned by their template */
	metacall_value_destroy(nested_v);
	metacall_value_destroy(cell_v);
	metacall_value_destroy(inner_v);

	EXPECT_EQ(0, metacall_clear(handle));
}

/* TODO: The classes of other crates (i.e: loaded in another handle) cannot be arguments of the
 * templates yet, the crate of the instantiation must depend on their crate too, this test shows
 * the current behavior, the instantiation fails */
TEST_F(metacall_rust_template_test, ClassArgumentOtherHandle)
{
	const char template_script[] =
		"pub fn identity<T>(x: T) -> T { x }\n";

	const char class_script[] =
		"#[derive(Clone)]\n"
		"pub struct Other { pub value: i64 }\n"
		"impl Other {\n"
		"    pub fn new(value: i64) -> Self { Other { value } }\n"
		"}\n";

	metacall_handle_t *template_handle = NULL;
	metacall_handle_t *class_handle = NULL;

	ASSERT_EQ(0, metacall_load_from_memory_ex("rs", template_script, sizeof(template_script) - 1, &template_handle, NULL));
	ASSERT_EQ(0, metacall_load_from_memory_ex("rs", class_script, sizeof(class_script) - 1, &class_handle, NULL));

	metacall_template_t *identity_tpl = metacall_handle_template(template_handle, "identity");
	ASSERT_NE(identity_tpl, nullptr);

	metacall_class_t *other_class = metacall_handle_class(class_handle, "Other");
	ASSERT_NE(other_class, nullptr);

	template_arguments args = {
		metacall_value_create_class(other_class)
	};

	EXPECT_EQ(nullptr, metacall_template_instantiate(identity_tpl, args.data(), args.size()));

	EXPECT_EQ(0, metacall_clear(class_handle));
	EXPECT_EQ(0, metacall_clear(template_handle));
}

TEST_F(metacall_rust_template_test, Recursive)
{
	const char script[] =
		"pub fn identity<T>(x: T) -> T { x }\n"
		"pub fn pair<T, U>(_a: T, b: U) -> U { b }\n"
		"#[derive(Clone)]\n"
		"pub struct Inner<T, U> { pub first: T, pub second: U }\n"
		"impl<T: Clone, U: Clone> Inner<T, U> {\n"
		"    pub fn new(first: T, second: U) -> Self { Inner { first, second } }\n"
		"    pub fn get_first(&self) -> T { self.first.clone() }\n"
		"}\n"
		"#[derive(Clone)]\n"
		"pub struct Recursive<T, U> { pub value: T, pub inner: U }\n"
		"impl<T: Clone, U: Clone> Recursive<T, U> {\n"
		"    pub fn new(value: T, inner: U) -> Self { Recursive { value, inner } }\n"
		"    pub fn get_inner(&self) -> U { self.inner.clone() }\n"
		"}\n";

	/* The nested instantiation Inner<i64, i64> is instantiated once, before the ones which use it */
	template_map data{ { "templates", metacall::array(
										  template_map{ { "identity", metacall::array("i64") } },
										  template_map{ { "identity", metacall::array("i32") } },
										  template_map{ { "pair", metacall::array("i32", "i64") } },
										  template_map{ { "Recursive", metacall::array("i32", template_map{ { "Inner", metacall::array("i64", "i64") } }) } },
										  template_map{ { "identity", metacall::array(template_map{ { "Inner", metacall::array("i64", "i64") } }) } }) } };

	metacall_handle_t *handle = NULL;

	ASSERT_EQ(0, metacall_load_from_memory_ex("rs", script, sizeof(script) - 1, &handle, data.to_raw()));

	EXPECT_NE(nullptr, metacall_handle_function(handle, "identity::<i64>"));
	EXPECT_NE(nullptr, metacall_handle_function(handle, "identity::<i32>"));
	EXPECT_NE(nullptr, metacall_handle_function(handle, "pair::<i32, i64>"));
	EXPECT_NE(nullptr, metacall_handle_template(handle, "Recursive"));
	EXPECT_NE(nullptr, metacall_handle_template(handle, "Inner"));

	/* The instantiations are registered in the handle by name */
	metacall_class_t *inner_class = metacall_handle_class(handle, "Inner<i64, i64>");
	ASSERT_NE(inner_class, nullptr);

	metacall_class_t *recursive_class = metacall_handle_class(handle, "Recursive<i32, Inner<i64, i64>>");
	ASSERT_NE(recursive_class, nullptr);

	metacall_function_t *identity_inner = metacall_handle_function(handle, "identity::<Inner<i64, i64>>");
	ASSERT_NE(identity_inner, nullptr);

	/* Objects of the instantiations */
	metacall_value_t *inner_args[] = {
		metacall_value_create_long(1),
		metacall_value_create_long(2)
	};

	metacall_value_t *inner_v = metacall_class_new(inner_class, "inner", inner_args, 2);
	metacall_value_destroy(inner_args[0]);
	metacall_value_destroy(inner_args[1]);
	ASSERT_NE(inner_v, nullptr);

	metacall_value_t *recursive_args[] = {
		metacall_value_create_int(7),
		inner_v
	};

	metacall_value_t *recursive_v = metacall_class_new(recursive_class, "recursive", recursive_args, 2);
	metacall_value_destroy(recursive_args[0]);
	ASSERT_NE(recursive_v, nullptr);

	metacall_object_t *recursive = metacall_value_to_object(recursive_v);

	metacall_value_t *value_v = metacall_object_get(recursive, "value");
	ASSERT_NE(value_v, nullptr);
	EXPECT_EQ(7, metacall_value_to_int(value_v));
	metacall_value_destroy(value_v);

	/* The field inner is an object of Inner<i64, i64> */
	metacall_value_t *field_v = metacall_object_get(recursive, "inner");
	ASSERT_NE(field_v, nullptr);
	ASSERT_EQ(METACALL_OBJECT, metacall_value_id(field_v));

	metacall_value_t *ret = metacallv_object(metacall_value_to_object(field_v), "get_first", metacall_null_args, 0);
	ASSERT_NE(ret, nullptr);
	EXPECT_EQ(1, metacall_value_to_long(ret));
	metacall_value_destroy(ret);
	metacall_value_destroy(field_v);

	/* The method returns an object of Inner<i64, i64> */
	metacall_value_t *got_v = metacallv_object(recursive, "get_inner", metacall_null_args, 0);
	ASSERT_NE(got_v, nullptr);
	ASSERT_EQ(METACALL_OBJECT, metacall_value_id(got_v));

	ret = metacallv_object(metacall_value_to_object(got_v), "get_first", metacall_null_args, 0);
	EXPECT_EQ(1, metacall_value_to_long(ret));
	metacall_value_destroy(ret);
	metacall_value_destroy(got_v);

	/* The field can be set, Inner<i64, i64> implements Clone */
	metacall_value_t *other_args[] = {
		metacall_value_create_long(5),
		metacall_value_create_long(6)
	};

	metacall_value_t *other_v = metacall_class_new(inner_class, "other", other_args, 2);
	metacall_value_destroy(other_args[0]);
	metacall_value_destroy(other_args[1]);
	ASSERT_NE(other_v, nullptr);

	EXPECT_EQ(0, metacall_object_set(recursive, "inner", other_v));
	metacall_value_destroy(other_v);

	field_v = metacall_object_get(recursive, "inner");
	ASSERT_NE(field_v, nullptr);

	ret = metacallv_object(metacall_value_to_object(field_v), "get_first", metacall_null_args, 0);
	EXPECT_EQ(5, metacall_value_to_long(ret));
	metacall_value_destroy(ret);
	metacall_value_destroy(field_v);

	/* Function template instantiated with a class at load time */
	metacall_value_t *call_args[] = { inner_v };
	ret = metacallfv_s(identity_inner, call_args, 1);
	ASSERT_NE(ret, nullptr);
	ASSERT_EQ(METACALL_OBJECT, metacall_value_id(ret));

	metacall_value_t *first = metacallv_object(metacall_value_to_object(ret), "get_first", metacall_null_args, 0);
	EXPECT_EQ(1, metacall_value_to_long(first));
	metacall_value_destroy(first);
	metacall_value_destroy(ret);

	/* Instantiating after load with the same arguments returns the instantiations of the load */
	struct metacall_loader_type i32_type, i64_type;

	ASSERT_EQ(0, metacall_loader_type("rs", "i32", &i32_type));
	ASSERT_EQ(0, metacall_loader_type("rs", "i64", &i64_type));

	template_arguments inner_types = {
		metacall_value_create_type(i64_type.t),
		metacall_value_create_type(i64_type.t)
	};

	metacall_value_t *inner_class_v = metacall_template_instantiate(metacall_handle_template(handle, "Inner"), inner_types.data(), inner_types.size());
	ASSERT_NE(inner_class_v, nullptr);
	EXPECT_EQ(inner_class, metacall_value_to_class(inner_class_v));

	template_arguments recursive_types = {
		metacall_value_create_type(i32_type.t),
		metacall_value_create_class(inner_class)
	};

	metacall_value_t *recursive_class_v = metacall_template_instantiate(metacall_handle_template(handle, "Recursive"), recursive_types.data(), recursive_types.size());
	ASSERT_NE(recursive_class_v, nullptr);
	EXPECT_EQ(recursive_class, metacall_value_to_class(recursive_class_v));

	metacall_value_destroy(recursive_v);
	metacall_value_destroy(inner_v);

	EXPECT_EQ(0, metacall_clear(handle));
}

/* The types are named by their full path, so the instantiations with a String are named
 * with std::string::String, as the compiler names them in the signatures (i.e: identity::<std::string::String>
 * or Inner<std::string::String>) */
TEST_F(metacall_rust_template_test, StringNames)
{
	const char script[] =
		"pub fn identity<T>(x: T) -> T { x }\n"
		"#[derive(Clone)]\n"
		"pub struct Inner<T> { pub value: T }\n"
		"impl<T: Clone> Inner<T> {\n"
		"    pub fn new(value: T) -> Self { Inner { value } }\n"
		"    pub fn get(&self) -> T { self.value.clone() }\n"
		"}\n";

	template_map data{ { "templates", metacall::array(template_map{ { "identity", metacall::array("String") } }, template_map{ { "Inner", metacall::array("String") } }) } };

	metacall_handle_t *handle = NULL;

	ASSERT_EQ(0, metacall_load_from_memory_ex("rs", script, sizeof(script) - 1, &handle, data.to_raw()));

	struct metacall_loader_type string_type;
	struct metacall_loader_type missing_type;

	ASSERT_EQ(0, metacall_loader_type("rs", "std::string::String", &string_type));
	EXPECT_NE(0, metacall_loader_type("rs", "String", &missing_type));

	EXPECT_EQ(nullptr, metacall_handle_function(handle, "identity::<String>"));

	metacall_function_t *identity = metacall_handle_function(handle, "identity::<std::string::String>");
	ASSERT_NE(identity, nullptr);

	metacall_value_t *args[] = {
		metacall_value_create_string("hello", sizeof("hello") - 1)
	};

	metacall_value_t *ret = metacallfv_s(identity, args, 1);
	metacall_value_destroy(args[0]);
	ASSERT_NE(ret, nullptr);
	EXPECT_STREQ("hello", metacall_value_to_string(ret));
	metacall_value_destroy(ret);

	/* The class of the instantiation with a String, its field value is a String */
	EXPECT_EQ(nullptr, metacall_handle_class(handle, "Inner<String>"));

	metacall_class_t *inner_class = metacall_handle_class(handle, "Inner<std::string::String>");
	ASSERT_NE(inner_class, nullptr);

	/* Instantiating it after load with the type std::string::String returns the same class */
	template_arguments string_arg = {
		metacall_value_create_type(string_type.t)
	};

	metacall_value_t *inner_class_v = metacall_template_instantiate(metacall_handle_template(handle, "Inner"), string_arg.data(), string_arg.size());
	ASSERT_NE(inner_class_v, nullptr);
	EXPECT_EQ(inner_class, metacall_value_to_class(inner_class_v));

	metacall_value_t *constructor_args[] = {
		metacall_value_create_string("world", sizeof("world") - 1)
	};

	metacall_value_t *inner_v = metacall_class_new(inner_class, "inner", constructor_args, sizeof(constructor_args) / sizeof(constructor_args[0]));
	metacall_value_destroy(constructor_args[0]);
	ASSERT_NE(inner_v, nullptr);

	metacall_object_t *inner = metacall_value_to_object(inner_v);

	metacall_value_t *value = metacall_object_get(inner, "value");
	ASSERT_NE(value, nullptr);
	EXPECT_STREQ("world", metacall_value_to_string(value));
	metacall_value_destroy(value);

	value = metacall_value_create_string("again", sizeof("again") - 1);
	EXPECT_EQ(0, metacall_object_set(inner, "value", value));
	metacall_value_destroy(value);

	ret = metacallv_object(inner, "get", metacall_null_args, 0);
	ASSERT_NE(ret, nullptr);
	EXPECT_STREQ("again", metacall_value_to_string(ret));
	metacall_value_destroy(ret);

	metacall_value_destroy(inner_v);

	EXPECT_EQ(0, metacall_clear(handle));
}

TEST_F(metacall_rust_template_test, ConstFunction)
{
	const char script[] =
		"pub fn scale<const N: i64>(x: i64) -> i64 { x * N }\n"
		"pub fn flag<const B: bool>() -> bool { B }\n"
		"pub fn letter<const C: char>() -> char { C }\n";

	metacall_handle_t *handle = NULL;

	ASSERT_EQ(0, metacall_load_from_memory_ex("rs", script, sizeof(script) - 1, &handle, NULL));

	/* The constant must be a value of the type registered for the type of the parameter, a long for i64 */
	metacall_template_t *scale_tpl = metacall_handle_template(handle, "scale");
	ASSERT_NE(scale_tpl, nullptr);

	template_arguments three = {
		metacall_value_create_long(3)
	};

	metacall_value_t *scale_v = metacall_template_instantiate(scale_tpl, three.data(), three.size());
	metacall_function_t *scale = metacall_rust_template_function(scale_v);
	ASSERT_NE(scale, nullptr);

	/* The instance is cached by the value of the constant */
	EXPECT_EQ(scale_v, metacall_template_instantiate(scale_tpl, three.data(), three.size()));

	{
		metacall_value_t *args[] = {
			metacall_value_create_long(5)
		};

		metacall_value_t *ret = metacallfv_s(scale, args, sizeof(args) / sizeof(args[0]));
		metacall_value_destroy(args[0]);
		ASSERT_NE(ret, nullptr);
		EXPECT_EQ(15L, metacall_value_to_long(ret));
		metacall_value_destroy(ret);
	}

	/* Negative constants are valid arguments (i.e: scale::<-2>) */
	{
		template_arguments negative = {
			metacall_value_create_long(-2)
		};

		metacall_function_t *scale_negative = metacall_rust_template_function(metacall_template_instantiate(scale_tpl, negative.data(), negative.size()));
		ASSERT_NE(scale_negative, nullptr);

		metacall_value_t *args[] = {
			metacall_value_create_long(5)
		};

		metacall_value_t *ret = metacallfv_s(scale_negative, args, sizeof(args) / sizeof(args[0]));
		metacall_value_destroy(args[0]);
		ASSERT_NE(ret, nullptr);
		EXPECT_EQ(-10L, metacall_value_to_long(ret));
		metacall_value_destroy(ret);
	}

	/* A constant with another type, or a type, is not accepted */
	{
		template_arguments int_arg = {
			metacall_value_create_int(3)
		};

		EXPECT_EQ(nullptr, metacall_template_instantiate(scale_tpl, int_arg.data(), int_arg.size()));

		struct metacall_loader_type i64_type;

		ASSERT_EQ(0, metacall_loader_type("rs", "i64", &i64_type));

		template_arguments type_arg = {
			metacall_value_create_type(i64_type.t)
		};

		EXPECT_EQ(nullptr, metacall_template_instantiate(scale_tpl, type_arg.data(), type_arg.size()));
	}

	/* A bool is a bool */
	{
		metacall_template_t *flag_tpl = metacall_handle_template(handle, "flag");
		ASSERT_NE(flag_tpl, nullptr);

		template_arguments yes = {
			metacall_value_create_bool(1L)
		};

		metacall_function_t *flag = metacall_rust_template_function(metacall_template_instantiate(flag_tpl, yes.data(), yes.size()));
		ASSERT_NE(flag, nullptr);

		metacall_value_t *ret = metacallfv_s(flag, metacall_null_args, 0);
		ASSERT_NE(ret, nullptr);
		ASSERT_EQ(METACALL_BOOL, metacall_value_id(ret));
		EXPECT_NE(0, metacall_value_to_bool(ret));
		metacall_value_destroy(ret);
	}

	/* A char is an int with the code point */
	{
		metacall_template_t *letter_tpl = metacall_handle_template(handle, "letter");
		ASSERT_NE(letter_tpl, nullptr);

		template_arguments a = {
			metacall_value_create_int('a')
		};

		metacall_function_t *letter = metacall_rust_template_function(metacall_template_instantiate(letter_tpl, a.data(), a.size()));
		ASSERT_NE(letter, nullptr);

		metacall_value_t *ret = metacallfv_s(letter, metacall_null_args, 0);
		ASSERT_NE(ret, nullptr);
		ASSERT_EQ(METACALL_INT, metacall_value_id(ret));
		EXPECT_EQ((int)'a', metacall_value_to_int(ret));
		metacall_value_destroy(ret);
	}

	EXPECT_EQ(0, metacall_clear(handle));
}

TEST_F(metacall_rust_template_test, ConstClass)
{
	const char script[] =
		"pub struct Buffer<const N: usize> { pub len: usize }\n"
		"impl<const N: usize> Buffer<N> {\n"
		"    pub fn new() -> Self { Buffer { len: N } }\n"
		"    pub fn size(&self) -> usize { N }\n"
		"}\n";

	metacall_handle_t *handle = NULL;

	ASSERT_EQ(0, metacall_load_from_memory_ex("rs", script, sizeof(script) - 1, &handle, NULL));

	metacall_template_t *buffer_tpl = metacall_handle_template(handle, "Buffer");
	ASSERT_NE(buffer_tpl, nullptr);

	/* A usize is a long */
	template_arguments four = {
		metacall_value_create_long(4)
	};

	metacall_value_t *buffer_class_v = metacall_template_instantiate(buffer_tpl, four.data(), four.size());
	ASSERT_NE(buffer_class_v, nullptr);
	ASSERT_EQ(METACALL_CLASS, metacall_value_id(buffer_class_v));

	metacall_value_t *buffer_v = metacall_class_new(metacall_value_to_class(buffer_class_v), "buffer", metacall_null_args, 0);
	ASSERT_NE(buffer_v, nullptr);

	metacall_value_t *size = metacallv_object(metacall_value_to_object(buffer_v), "size", metacall_null_args, 0);
	ASSERT_NE(size, nullptr);
	EXPECT_EQ(4L, metacall_value_to_long(size));
	metacall_value_destroy(size);

	metacall_value_t *len = metacall_object_get(metacall_value_to_object(buffer_v), "len");
	ASSERT_NE(len, nullptr);
	EXPECT_EQ(4L, metacall_value_to_long(len));
	metacall_value_destroy(len);

	metacall_value_destroy(buffer_v);

	/* The range of the constant is checked by the compiler, a negative number is not a usize */
	template_arguments negative = {
		metacall_value_create_long(-1)
	};

	EXPECT_EQ(nullptr, metacall_template_instantiate(buffer_tpl, negative.data(), negative.size()));

	EXPECT_EQ(0, metacall_clear(handle));
}

TEST_F(metacall_rust_template_test, ConstMixed)
{
	const char script[] =
		"#[derive(Clone)]\n"
		"pub struct Inner { pub value: i64 }\n"
		"impl Inner {\n"
		"    pub fn new(value: i64) -> Self { Inner { value } }\n"
		"    pub fn get(&self) -> i64 { self.value }\n"
		"}\n"
		"#[derive(Clone)]\n"
		"pub struct Repeat<T, const N: usize> { pub value: T }\n"
		"impl<T: Clone, const N: usize> Repeat<T, N> {\n"
		"    pub fn new(value: T) -> Self { Repeat { value } }\n"
		"    pub fn get(&self) -> T { self.value.clone() }\n"
		"    pub fn times(&self) -> usize { N }\n"
		"}\n"
		"pub fn fill<T: Clone, const N: usize>(x: T) -> Vec<T> { vec![x; N] }\n"
		"pub fn count<T, const N: usize>(_x: &T) -> usize { N }\n";

	metacall_handle_t *handle = NULL;

	ASSERT_EQ(0, metacall_load_from_memory_ex("rs", script, sizeof(script) - 1, &handle, NULL));

	metacall_class_t *inner_class = metacall_handle_class(handle, "Inner");
	ASSERT_NE(inner_class, nullptr);

	metacall_value_t *inner_args[] = {
		metacall_value_create_long(7)
	};

	metacall_value_t *inner_v = metacall_class_new(inner_class, "inner", inner_args, sizeof(inner_args) / sizeof(inner_args[0]));
	metacall_value_destroy(inner_args[0]);
	ASSERT_NE(inner_v, nullptr);

	/* Type and constant, fill::<i64, 3> */
	{
		struct metacall_loader_type i64_type;

		ASSERT_EQ(0, metacall_loader_type("rs", "i64", &i64_type));

		template_arguments args = {
			metacall_value_create_type(i64_type.t),
			metacall_value_create_long(3)
		};

		metacall_function_t *fill = metacall_rust_template_function(metacall_template_instantiate(metacall_handle_template(handle, "fill"), args.data(), args.size()));
		ASSERT_NE(fill, nullptr);

		metacall_value_t *call_args[] = {
			metacall_value_create_long(9)
		};

		metacall_value_t *ret = metacallfv_s(fill, call_args, sizeof(call_args) / sizeof(call_args[0]));
		metacall_value_destroy(call_args[0]);
		ASSERT_NE(ret, nullptr);
		ASSERT_EQ(METACALL_ARRAY, metacall_value_id(ret));
		ASSERT_EQ((size_t)3, metacall_value_count(ret));

		metacall_value_t **values = metacall_value_to_array(ret);

		for (size_t iterator = 0; iterator < 3; ++iterator)
		{
			EXPECT_EQ(9L, metacall_value_to_long(values[iterator]));
		}

		metacall_value_destroy(ret);
	}

	/* Class and constant in a function, count::<Inner, 2> */
	{
		template_arguments args = {
			metacall_value_create_class(inner_class),
			metacall_value_create_long(2)
		};

		metacall_function_t *count = metacall_rust_template_function(metacall_template_instantiate(metacall_handle_template(handle, "count"), args.data(), args.size()));
		ASSERT_NE(count, nullptr);

		metacall_value_t *call_args[] = { inner_v };
		metacall_value_t *ret = metacallfv_s(count, call_args, sizeof(call_args) / sizeof(call_args[0]));
		ASSERT_NE(ret, nullptr);
		EXPECT_EQ(2L, metacall_value_to_long(ret));
		metacall_value_destroy(ret);
	}

	/* Class and constant in a class, Repeat<Inner, 3> */
	{
		template_arguments args = {
			metacall_value_create_class(inner_class),
			metacall_value_create_long(3)
		};

		metacall_value_t *repeat_class_v = metacall_template_instantiate(metacall_handle_template(handle, "Repeat"), args.data(), args.size());
		ASSERT_NE(repeat_class_v, nullptr);
		ASSERT_EQ(METACALL_CLASS, metacall_value_id(repeat_class_v));

		metacall_value_t *constructor_args[] = { inner_v };
		metacall_value_t *repeat_v = metacall_class_new(metacall_value_to_class(repeat_class_v), "repeat", constructor_args, sizeof(constructor_args) / sizeof(constructor_args[0]));
		ASSERT_NE(repeat_v, nullptr);

		metacall_object_t *repeat = metacall_value_to_object(repeat_v);

		metacall_value_t *times = metacallv_object(repeat, "times", metacall_null_args, 0);
		ASSERT_NE(times, nullptr);
		EXPECT_EQ(3L, metacall_value_to_long(times));
		metacall_value_destroy(times);

		metacall_value_t *value_v = metacallv_object(repeat, "get", metacall_null_args, 0);
		ASSERT_NE(value_v, nullptr);
		ASSERT_EQ(METACALL_OBJECT, metacall_value_id(value_v));

		metacall_value_t *value = metacallv_object(metacall_value_to_object(value_v), "get", metacall_null_args, 0);
		ASSERT_NE(value, nullptr);
		EXPECT_EQ(7L, metacall_value_to_long(value));
		metacall_value_destroy(value);
		metacall_value_destroy(value_v);

		metacall_value_destroy(repeat_v);
	}

	metacall_value_destroy(inner_v);

	EXPECT_EQ(0, metacall_clear(handle));
}

TEST_F(metacall_rust_template_test, ConstLoadData)
{
	const char script[] =
		"#[derive(Clone)]\n"
		"pub struct Inner { pub value: i64 }\n"
		"impl Inner {\n"
		"    pub fn new(value: i64) -> Self { Inner { value } }\n"
		"}\n"
		"#[derive(Clone)]\n"
		"pub struct Repeat<T, const N: usize> { pub value: T }\n"
		"impl<T: Clone, const N: usize> Repeat<T, N> {\n"
		"    pub fn new(value: T) -> Self { Repeat { value } }\n"
		"    pub fn times(&self) -> usize { N }\n"
		"}\n"
		"pub struct Buffer<const N: usize> { pub len: usize }\n"
		"impl<const N: usize> Buffer<N> {\n"
		"    pub fn new() -> Self { Buffer { len: N } }\n"
		"}\n"
		"pub fn scale<const N: i64>(x: i64) -> i64 { x * N }\n"
		"pub fn letter<const C: char>() -> char { C }\n";

	/* The constants have the type registered for the type of their parameter, a long for i64 and usize, an int for char */
	template_map data{ { "templates", metacall::array(
										  template_map{ { "scale", metacall::array(2L) } },
										  template_map{ { "letter", metacall::array((int)'z') } },
										  template_map{ { "Buffer", metacall::array(4L) } },
										  template_map{ { "Repeat", metacall::array("Inner", 3L) } }) } };

	metacall_handle_t *handle = NULL;

	ASSERT_EQ(0, metacall_load_from_memory_ex("rs", script, sizeof(script) - 1, &handle, data.to_raw()));

	/* scale::<2> */
	{
		metacall_function_t *scale = metacall_handle_function(handle, "scale::<2>");
		ASSERT_NE(scale, nullptr);

		metacall_value_t *args[] = {
			metacall_value_create_long(21)
		};

		metacall_value_t *ret = metacallfv_s(scale, args, sizeof(args) / sizeof(args[0]));
		metacall_value_destroy(args[0]);
		ASSERT_NE(ret, nullptr);
		EXPECT_EQ(42L, metacall_value_to_long(ret));
		metacall_value_destroy(ret);
	}

	/* letter::<'z'> */
	{
		metacall_function_t *letter = metacall_handle_function(handle, "letter::<'z'>");
		ASSERT_NE(letter, nullptr);

		metacall_value_t *ret = metacallfv_s(letter, metacall_null_args, 0);
		ASSERT_NE(ret, nullptr);
		EXPECT_EQ((int)'z', metacall_value_to_int(ret));
		metacall_value_destroy(ret);
	}

	/* Buffer<4>, instantiating it after load returns the class compiled at load time */
	{
		metacall_class_t *buffer_class = metacall_handle_class(handle, "Buffer<4>");
		ASSERT_NE(buffer_class, nullptr);

		template_arguments four = {
			metacall_value_create_long(4)
		};

		metacall_value_t *buffer_class_v = metacall_template_instantiate(metacall_handle_template(handle, "Buffer"), four.data(), four.size());
		ASSERT_NE(buffer_class_v, nullptr);
		EXPECT_EQ(buffer_class, metacall_value_to_class(buffer_class_v));
	}

	/* Repeat<Inner, 3> */
	{
		metacall_class_t *repeat_class = metacall_handle_class(handle, "Repeat<Inner, 3>");
		ASSERT_NE(repeat_class, nullptr);

		metacall_value_t *inner_args[] = {
			metacall_value_create_long(1)
		};

		metacall_value_t *inner_v = metacall_class_new(metacall_handle_class(handle, "Inner"), "inner", inner_args, sizeof(inner_args) / sizeof(inner_args[0]));
		metacall_value_destroy(inner_args[0]);
		ASSERT_NE(inner_v, nullptr);

		metacall_value_t *constructor_args[] = { inner_v };
		metacall_value_t *repeat_v = metacall_class_new(repeat_class, "repeat", constructor_args, sizeof(constructor_args) / sizeof(constructor_args[0]));
		ASSERT_NE(repeat_v, nullptr);

		metacall_value_t *times = metacallv_object(metacall_value_to_object(repeat_v), "times", metacall_null_args, 0);
		ASSERT_NE(times, nullptr);
		EXPECT_EQ(3L, metacall_value_to_long(times));
		metacall_value_destroy(times);

		metacall_value_destroy(repeat_v);
		metacall_value_destroy(inner_v);
	}

	EXPECT_EQ(0, metacall_clear(handle));

	/* The load fails before compiling if a constant has another type, or a type parameter receives a constant */
	auto load = [&script](metacall_value_t *data) {
		metacall_handle_t *handle = NULL;
		int result = metacall_load_from_memory_ex("rs", script, sizeof(script) - 1, &handle, data);

		if (result == 0)
		{
			EXPECT_EQ(0, metacall_clear(handle));
		}

		return result;
	};

	EXPECT_NE(0, load(template_map{ { "templates", metacall::array(template_map{ { "scale", metacall::array(2) } }) } }.to_raw()));
	EXPECT_NE(0, load(template_map{ { "templates", metacall::array(template_map{ { "scale", metacall::array("i64") } }) } }.to_raw()));
	EXPECT_NE(0, load(template_map{ { "templates", metacall::array(template_map{ { "Repeat", metacall::array(3L, 3L) } }) } }.to_raw()));
}
