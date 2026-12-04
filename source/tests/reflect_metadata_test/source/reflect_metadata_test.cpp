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

#include <reflect/reflect_signature.h>
#include <reflect/reflect_value_type.h>

#include <serial/serial.h>

#include <log/log.h>

struct example_arg_type
{
	int a;
	float b;
	char c[10];
};

typedef void (*function_example_ptr)(char, int, void *);

struct function_impl_example_type
{
	function_example_ptr ptr;
};

void function_example(char c, int i, void *p)
{
	struct example_arg_type *e = (struct example_arg_type *)p;

	log_write("metacall", LOG_LEVEL_DEBUG, "char: %c; int: %d; ptr: %p", c, i, p);

	log_write("metacall", LOG_LEVEL_DEBUG, "e->a: %d; e->b: %f; e->c: %s", e->a, e->b, e->c);
}

int function_example_interface_create(struct function_type *func, function_impl impl)
{
	struct function_impl_example_type *example_impl = (struct function_impl_example_type *)impl;

	(void)func;

	if (example_impl != NULL)
	{
		example_impl->ptr = &function_example;

		return 0;
	}

	return 1;
}

struct value_type *function_example_interface_invoke(struct function_type *func, function_impl func_impl, struct value_type *args[], size_t size)
{
	struct function_impl_example_type *example_impl = (struct function_impl_example_type *)func_impl;

	(void)func;
	(void)size;

	example_impl->ptr(*((char *)(args[0])), *((int *)(args[1])), (void *)(args[2]));

	return NULL;
}

struct value_type *function_example_interface_await(struct function_type *func, function_impl impl, struct value_type *args[], size_t size, function_resolve_callback resolve_callback, function_reject_callback reject_callback, void *context)
{
	/* TODO */

	(void)func;
	(void)impl;
	(void)args;
	(void)size;
	(void)resolve_callback;
	(void)reject_callback;
	(void)context;

	return NULL;
}

void function_example_interface_destroy(struct function_type *func, function_impl func_impl)
{
	(void)func;

	free(func_impl);
}

struct function_interface_type *function_example_singleton()
{
	static struct function_interface_type example_interface = {
		&function_example_interface_create,
		&function_example_interface_invoke,
		&function_example_interface_await,
		&function_example_interface_destroy
	};

	return &example_interface;
}

class reflect_metadata_test : public testing::Test
{
public:
};

TEST_F(reflect_metadata_test, DefaultConstructor)
{
	EXPECT_EQ((int)0, (int)log_configure("metacall",
						  log_policy_format_text(),
						  log_policy_schedule_sync(),
						  log_policy_storage_sequential(),
						  log_policy_stream_stdio(stdout)));

	// Initialize serial
	EXPECT_EQ((int)0, (int)serial_initialize());

	// Create serial
	struct plugin_type *s = serial_create("rapid_json");

	ASSERT_NE((struct plugin_type *)NULL, (struct plugin_type *)s);

	struct type_type *char_type = type_create(TYPE_CHAR, "char", NULL, NULL);
	struct type_type *int_type = type_create(TYPE_INT, "int", NULL, NULL);
	struct type_type *ptr_type = type_create(TYPE_PTR, "ptr", NULL, NULL);

	ASSERT_NE((struct type_type *)char_type, (struct type_type *)NULL);
	ASSERT_NE((struct type_type *)int_type, (struct type_type *)NULL);
	ASSERT_NE((struct type_type *)ptr_type, (struct type_type *)NULL);

	EXPECT_EQ((int)type_increment_reference(char_type), (int)0);
	EXPECT_EQ((int)type_increment_reference(int_type), (int)0);
	EXPECT_EQ((int)type_increment_reference(ptr_type), (int)0);

	{
		struct function_type *f;

		struct function_impl_example_type *example_impl = (struct function_impl_example_type *)malloc(sizeof(struct function_impl_example_type));

		char *str;

		size_t size;

		f = function_create("example", 3, example_impl, &function_example_singleton);

		EXPECT_NE((struct function_type *)f, (struct function_type *)NULL);

		EXPECT_EQ((int)function_increment_reference(f), (int)0);

		if (f != NULL)
		{
			struct signature_type *sig = function_signature(f);

			struct value_type *metadata;

			struct memory_allocator_type *allocator = memory_allocator_std(&std::malloc, &std::realloc, &std::free);

			signature_set(sig, 0, "c", char_type);
			signature_set(sig, 1, "i", int_type);
			signature_set(sig, 2, "p", ptr_type);

			/* function call example */
			{
				char c = 'm';
				int i = 123456789;
				struct example_arg_type e = { 5, 3.3f, "ABCDEFGHI" };

				/* Each value points to its body, so the addresses of the bodies are passed as values */
				struct value_type *args[] = { (struct value_type *)(void *)&c, (struct value_type *)(void *)&i, (struct value_type *)(void *)&e };

				function_call(f, args, sizeof(args) / sizeof(args[0]));
			}

			metadata = function_metadata(f);

			str = serial_serialize(s, metadata, &size, allocator);

			log_write("metacall", LOG_LEVEL_DEBUG, "Function serialization info: %s", str);

			memory_allocator_deallocate(allocator, str);

			memory_allocator_destroy(allocator);

			value_type_destroy(metadata);

			function_destroy(f);
		}

		type_destroy(char_type);
		type_destroy(int_type);
		type_destroy(ptr_type);
	}

	// Clear serial
	EXPECT_EQ((int)0, (int)serial_clear(s));

	// Destroy serial
	serial_destroy();
}
