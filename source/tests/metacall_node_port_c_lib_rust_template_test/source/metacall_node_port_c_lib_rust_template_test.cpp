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

class metacall_node_port_c_lib_rust_template_test : public testing::Test
{
public:
};

TEST_F(metacall_node_port_c_lib_rust_template_test, DefaultConstructor)
{
	metacall_print_info();

	ASSERT_EQ((int)0, (int)metacall_initialize());

	static const char buffer[] =
		"const assert = require('assert');\n"
		"const { metacall_load_from_package_ex } = require('" METACALL_NODE_PORT_PATH "');\n"
		"const metacall = metacall_load_from_package_ex('c', 'metacall', {\n"
		"	include_search_paths: ['" METACALL_API_INCLUDE_DIR "', '" METACALL_INCLUDE_DIR "'],\n"
		"	headers: ['" METACALL_INCLUDE_DIR "/metacall/metacall.h'],\n"
		"	libs: ['" METACALL_LIBRARY "']\n"
		"});\n"

		/* Loading the Rust generic function */
		"const script = 'pub fn identity<T>(x: T) -> T { x }';\n"
		"const handle_ptr = metacall.metacall_value_create_ptr(null);\n"
		"metacall.metacall_load_from_memory('rs', script, script.length, handle_ptr);\n"
		"const handle = metacall.metacall_value_to_ptr(handle_ptr);\n"

		/* Finding the template */
		"const tpl = metacall.metacall_handle_template(handle, 'identity');\n"
		"assert(metacall.metacall_template_parameter(tpl, 0) === 'T');\n"

		/* Instantiating it with f64 */
		"const type = metacall.metacall_loader_type_value('rs', 'f64');\n"
		"const instance = metacall.metacall_template_instantiate(tpl, [ type ], 1);\n"
		"const func = metacall.metacall_value_to_function(instance);\n"

		/* Calling identity::<f64>(42.5) */
		"const args = [ metacall.metacall_value_create_double(42.5) ];\n"
		"const result = metacall.metacallfv_s(func, args, 1);\n"
		"assert(metacall.metacall_value_to_double(result) === 42.5);\n"

		"metacall.metacall_value_destroy(result);\n"
		"metacall.metacall_value_destroy(args[0]);\n"
		"metacall.metacall_value_destroy(type);\n"
		"metacall.metacall_value_destroy(handle_ptr);\n";

	ASSERT_EQ((int)0, (int)metacall_load_from_memory("node", buffer, sizeof(buffer), NULL));

	metacall_destroy();
}