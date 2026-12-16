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

/* -- Headers -- */

#include <reflect/reflect_value_type.h>

#include <log/log.h>

#include <stdint.h>
#include <string.h>

/* -- Methods -- */

struct value_type *value_type_create(const void *data, size_t bytes, type_id id)
{
	struct value_type *v = value_alloc(bytes + sizeof(type_id));

	if (v == NULL)
	{
		return NULL;
	}

	/* Memset body */
	value_from(v, data, bytes);

	/* Memset header */
	value_from((struct value_type *)(((uintptr_t)v) + bytes), &id, sizeof(type_id));

	return v;
}

struct value_type *value_type_copy(struct value_type *v)
{
	if (v != NULL)
	{
		type_id id = value_type_id(v);

		if (type_id_array(id) == 0)
		{
			size_t index, size = value_type_count(v);

			struct value_type *new_v = value_create_array(NULL, size);

			struct value_type **new_v_array = value_to_array(new_v);

			struct value_type **v_array = value_to_array(v);

			for (index = 0; index < size; ++index)
			{
				new_v_array[index] = value_type_copy(v_array[index]);
			}

			return new_v;
		}
		else if (type_id_map(id) == 0)
		{
			size_t index, size = value_type_count(v);

			struct value_type *new_v = value_create_map(NULL, size);

			struct value_type **new_v_map = value_to_map(new_v);

			struct value_type **v_map = value_to_map(v);

			for (index = 0; index < size; ++index)
			{
				new_v_map[index] = value_type_copy(v_map[index]);
			}

			return new_v;
		}
		else if (type_id_function(id) == 0)
		{
			struct value_type *cpy = value_copy(v);

			if (cpy != NULL)
			{
				struct function_type *f = value_to_function(cpy);

				function_increment_reference(f);
			}

			return cpy;
		}
		else if (type_id_future(id) == 0)
		{
			struct value_type *cpy = value_copy(v);

			if (cpy != NULL)
			{
				struct future_type *f = value_to_future(cpy);

				future_increment_reference(f);
			}

			return cpy;
		}
		else if (type_id_class(id) == 0)
		{
			struct value_type *cpy = value_copy(v);

			if (cpy != NULL)
			{
				struct class_type *cls = value_to_class(v);

				class_increment_reference(cls);
			}

			return cpy;
		}
		else if (type_id_type(id) == 0)
		{
			struct value_type *cpy = value_copy(v);

			if (cpy != NULL)
			{
				struct type_type *t = value_to_type(v);

				type_increment_reference(t);
			}

			return cpy;
		}
		else if (type_id_template(id) == 0)
		{
			struct value_type *cpy = value_copy(v);

			if (cpy != NULL)
			{
				struct template_type *tpl = value_to_template(v);

				template_increment_reference(tpl);
			}

			return cpy;
		}
		else if (type_id_object(id) == 0)
		{
			struct value_type *cpy = value_copy(v);

			if (cpy != NULL)
			{
				struct object_type *obj = value_to_object(cpy);

				object_increment_reference(obj);
			}

			return cpy;
		}
		else if (type_id_exception(id) == 0)
		{
			struct value_type *cpy = value_copy(v);

			if (cpy != NULL)
			{
				struct exception_type *ex = value_to_exception(cpy);

				exception_increment_reference(ex);
			}

			return cpy;
		}
		else if (type_id_throwable(id) == 0)
		{
			/* Create a new throwable from the previous one, throwable_create flattens it so it is not nested */
			struct throwable_type *th = throwable_create(v);
			struct value_type *cpy;

			if (th == NULL)
			{
				return NULL;
			}

			cpy = value_create_throwable(th);

			if (cpy == NULL)
			{
				throwable_destroy(th);
			}

			return cpy;
		}

		if (type_id_invalid(id) != 0)
		{
			return value_copy(v);
		}
	}

	return NULL;
}

int value_type_equal(struct value_type *left, struct value_type *right)
{
	type_id id;

	if (left == right)
	{
		return 0;
	}

	if (left == NULL || right == NULL)
	{
		return 1;
	}

	id = value_type_id(left);

	if (id != value_type_id(right))
	{
		return 1;
	}

	if (type_id_array(id) == 0 || type_id_map(id) == 0)
	{
		/* The pairs of the map are arrays of two elements, so they are compared recursively too */
		size_t iterator, size = value_type_count(left);
		struct value_type **left_values, **right_values;

		if (size != value_type_count(right))
		{
			return 1;
		}

		left_values = type_id_array(id) == 0 ? value_to_array(left) : value_to_map(left);
		right_values = type_id_array(id) == 0 ? value_to_array(right) : value_to_map(right);

		for (iterator = 0; iterator < size; ++iterator)
		{
			if (value_type_equal(left_values[iterator], right_values[iterator]) != 0)
			{
				return 1;
			}
		}

		return 0;
	}

	/* The data is stored in place, so the content of scalars, strings and buffers is compared,
	and the pointer for the rest of types (functions, classes, objects, types, templates...) */
	if (value_type_size(left) != value_type_size(right))
	{
		return 1;
	}

	return memcmp(value_data(left), value_data(right), value_type_size(left)) != 0;
}

struct value_type *value_type_reference(struct value_type *v)
{
	void *data = value_data(v);

	return value_create_ptr(data);
}

struct value_type *value_type_dereference(struct value_type *v)
{
	void *data = value_to_ptr(v);

	return value_container(data);
}

size_t value_type_size(struct value_type *v)
{
	size_t size = value_size(v);

	return size - sizeof(type_id);
}

size_t value_type_count(void *v)
{
	const type_id id = value_type_id(v);

	if (id == TYPE_ARRAY || id == TYPE_MAP)
	{
		/* Array and map can contain multiple values */
		return value_type_size(v) / sizeof(struct value_type *const);
	}
	else if (id == TYPE_INVALID)
	{
		/* Invalid does not contain any value */
		return 0;
	}

	/* Rest of values only can contain one value */
	return 1;
}

type_id value_type_id(struct value_type *v)
{
	type_id id = TYPE_INVALID;

	if (v != NULL)
	{
		size_t size = value_size(v);

		size_t offset = size - sizeof(type_id);

		value_to((struct value_type *)(((uintptr_t)v) + offset), &id, sizeof(type_id));
	}

	return id;
}

struct value_type *value_create_bool(boolean b)
{
	return value_type_create(&b, sizeof(boolean), TYPE_BOOL);
}

struct value_type *value_create_char(char c)
{
	return value_type_create(&c, sizeof(char), TYPE_CHAR);
}

struct value_type *value_create_short(short s)
{
	return value_type_create(&s, sizeof(short), TYPE_SHORT);
}

struct value_type *value_create_int(int i)
{
	return value_type_create(&i, sizeof(int), TYPE_INT);
}

struct value_type *value_create_long(long l)
{
	return value_type_create(&l, sizeof(long), TYPE_LONG);
}

struct value_type *value_create_float(float f)
{
	return value_type_create(&f, sizeof(float), TYPE_FLOAT);
}

struct value_type *value_create_double(double d)
{
	return value_type_create(&d, sizeof(double), TYPE_DOUBLE);
}

struct value_type *value_create_string(const char *str, size_t length)
{
	return value_type_create(str, sizeof(char) * (length + 1), TYPE_STRING);
}

struct value_type *value_create_buffer(const void *buffer, size_t size)
{
	return value_type_create(buffer, sizeof(char) * size, TYPE_BUFFER);
}

struct value_type *value_create_array(struct value_type *const *values, size_t size)
{
	return value_type_create(values, sizeof(struct value_type *const) * size, TYPE_ARRAY);
}

struct value_type *value_create_map(struct value_type *const *tuples, size_t size)
{
	return value_type_create(tuples, sizeof(struct value_type *const) * size, TYPE_MAP);
}

struct value_type *value_create_ptr(const void *ptr)
{
	return value_type_create(&ptr, sizeof(const void *), TYPE_PTR);
}

struct value_type *value_create_future(struct future_type *f)
{
	struct value_type *v = value_type_create(&f, sizeof(struct future_type *), TYPE_FUTURE);

	if (v != NULL)
	{
		future_increment_reference(f);
	}

	return v;
}

struct value_type *value_create_function(struct function_type *f)
{
	struct value_type *v = value_type_create(&f, sizeof(struct function_type *), TYPE_FUNCTION);

	if (v != NULL)
	{
		function_increment_reference(f);
	}

	return v;
}

struct value_type *value_create_function_closure(struct function_type *f, void *c)
{
	// TODO: Review this for the lock-free implementation!!
	// The functions should be immutable, maybe the binding should be a new type
	// or the bind should be stored in the value instead of in the function

	struct value_type *v = value_type_create(&f, sizeof(struct function_type *), TYPE_FUNCTION);

	if (v != NULL)
	{
		function_bind(f, c);
		function_increment_reference(f);
	}

	return v;
}

struct value_type *value_create_null(void)
{
	return value_type_create(NULL, 0, TYPE_NULL);
}

struct value_type *value_create_class(struct class_type *c)
{
	struct value_type *v = value_type_create(&c, sizeof(struct class_type *), TYPE_CLASS);

	if (v != NULL)
	{
		class_increment_reference(c);
	}

	return v;
}

struct value_type *value_create_object(struct object_type *o)
{
	struct value_type *v = value_type_create(&o, sizeof(struct object_type *), TYPE_OBJECT);

	if (v != NULL)
	{
		object_increment_reference(o);
	}

	return v;
}

struct value_type *value_create_exception(struct exception_type *ex)
{
	struct value_type *v = value_type_create(&ex, sizeof(struct exception_type *), TYPE_EXCEPTION);

	if (v != NULL)
	{
		exception_increment_reference(ex);
	}

	return v;
}

struct value_type *value_create_throwable(struct throwable_type *th)
{
	return value_type_create(&th, sizeof(struct throwable_type *), TYPE_THROWABLE);
}

struct value_type *value_create_type(struct type_type *t)
{
	struct value_type *v = value_type_create(&t, sizeof(struct type_type *), TYPE_TYPE);

	if (v != NULL)
	{
		type_increment_reference(t);
	}

	return v;
}

struct value_type *value_create_template(struct template_type *tpl)
{
	struct value_type *v = value_type_create(&tpl, sizeof(struct template_type *), TYPE_TEMPLATE);

	if (v != NULL)
	{
		template_increment_reference(tpl);
	}

	return v;
}

boolean value_to_bool(struct value_type *v)
{
	boolean b = 0;

	value_to(v, &b, sizeof(boolean));

	return b;
}

char value_to_char(struct value_type *v)
{
	char c = '\0';

	value_to(v, &c, sizeof(char));

	return c;
}

short value_to_short(struct value_type *v)
{
	short s = 0;

	value_to(v, &s, sizeof(short));

	return s;
}

int value_to_int(struct value_type *v)
{
	int i = 0;

	value_to(v, &i, sizeof(int));

	return i;
}

long value_to_long(struct value_type *v)
{
	long l = 0L;

	value_to(v, &l, sizeof(long));

	return l;
}

float value_to_float(struct value_type *v)
{
	float f = 0.0f;

	value_to(v, &f, sizeof(float));

	return f;
}

double value_to_double(struct value_type *v)
{
	double d = 0.0;

	value_to(v, &d, sizeof(double));

	return d;
}

char *value_to_string(struct value_type *v)
{
	return value_data(v);
}

void *value_to_buffer(struct value_type *v)
{
	return value_data(v);
}

struct value_type **value_to_array(struct value_type *v)
{
	return value_data(v);
}

struct value_type **value_to_map(struct value_type *v)
{
	return value_data(v);
}

void *value_to_ptr(struct value_type *v)
{
	uintptr_t *uint_ptr = value_data(v);

	return (void *)(*uint_ptr);
}

struct future_type *value_to_future(struct value_type *v)
{
	uintptr_t *uint_future = value_data(v);

	return (struct future_type *)(*uint_future);
}

struct function_type *value_to_function(struct value_type *v)
{
	uintptr_t *uint_function = value_data(v);

	return (struct function_type *)(*uint_function);
}

void *value_to_null(struct value_type *v)
{
	(void)v;

	return (void *)NULL;
}

struct class_type *value_to_class(struct value_type *v)
{
	uintptr_t *uint_class = value_data(v);

	return (struct class_type *)(*uint_class);
}

struct object_type *value_to_object(struct value_type *v)
{
	uintptr_t *uint_object = value_data(v);

	return (struct object_type *)(*uint_object);
}

struct exception_type *value_to_exception(struct value_type *v)
{
	uintptr_t *uint_exception = value_data(v);

	return (struct exception_type *)(*uint_exception);
}

struct throwable_type *value_to_throwable(struct value_type *v)
{
	uintptr_t *uint_throwable = value_data(v);

	return (struct throwable_type *)(*uint_throwable);
}

struct type_type *value_to_type(struct value_type *v)
{
	uintptr_t *uint_type = value_data(v);

	return (struct type_type *)(*uint_type);
}

struct template_type *value_to_template(struct value_type *v)
{
	uintptr_t *uint_template = value_data(v);

	return (struct template_type *)(*uint_template);
}

struct value_type *value_from_bool(struct value_type *v, boolean b)
{
	return value_from(v, &b, sizeof(boolean));
}

struct value_type *value_from_char(struct value_type *v, char c)
{
	return value_from(v, &c, sizeof(char));
}

struct value_type *value_from_short(struct value_type *v, short s)
{
	return value_from(v, &s, sizeof(short));
}

struct value_type *value_from_int(struct value_type *v, int i)
{
	return value_from(v, &i, sizeof(int));
}

struct value_type *value_from_long(struct value_type *v, long l)
{
	return value_from(v, &l, sizeof(long));
}

struct value_type *value_from_float(struct value_type *v, float f)
{
	return value_from(v, &f, sizeof(float));
}

struct value_type *value_from_double(struct value_type *v, double d)
{
	return value_from(v, &d, sizeof(double));
}

struct value_type *value_from_string(struct value_type *v, const char *str, size_t length)
{
	if (v != NULL)
	{
		if (str == NULL || length == 0)
		{
			return value_from(v, NULL, 1);
		}
		else
		{
			size_t current_size = value_type_size(v);

			size_t bytes = length + 1;

			size_t size = (bytes <= current_size) ? bytes : current_size;

			value_from(v, str, size);

			if (bytes > current_size)
			{
				char *str = value_to_string(v);

				str[size - 1] = '\0';
			}
		}
	}

	return v;
}

struct value_type *value_from_buffer(struct value_type *v, const void *buffer, size_t size)
{
	if (v != NULL && buffer != NULL && size > 0)
	{
		size_t current_size = value_type_size(v);

		size_t bytes = sizeof(char) * size;

		return value_from(v, buffer, (bytes <= current_size) ? bytes : current_size);
	}

	return v;
}

struct value_type *value_from_array(struct value_type *v, struct value_type *const *values, size_t size)
{
	if (v != NULL && values != NULL && size > 0)
	{
		size_t current_size = value_type_size(v);

		size_t bytes = sizeof(struct value_type *const) * size;

		return value_from(v, values, (bytes <= current_size) ? bytes : current_size);
	}

	return v;
}

struct value_type *value_from_map(struct value_type *v, struct value_type *const *tuples, size_t size)
{
	if (v != NULL && tuples != NULL && size > 0)
	{
		size_t current_size = value_type_size(v);

		size_t bytes = sizeof(struct value_type *const) * size;

		return value_from(v, tuples, (bytes <= current_size) ? bytes : current_size);
	}

	return v;
}

struct value_type *value_from_ptr(struct value_type *v, const void *ptr)
{
	return value_from(v, &ptr, sizeof(const void *));
}

struct value_type *value_from_future(struct value_type *v, struct future_type *f)
{
	return value_from(v, &f, sizeof(struct future_type *));
}

struct value_type *value_from_function(struct value_type *v, struct function_type *f)
{
	return value_from(v, &f, sizeof(struct function_type *));
}

struct value_type *value_from_null(struct value_type *v)
{
	return value_from(v, NULL, 0);
}

struct value_type *value_from_class(struct value_type *v, struct class_type *c)
{
	return value_from(v, &c, sizeof(struct class_type *));
}

struct value_type *value_from_object(struct value_type *v, struct object_type *o)
{
	return value_from(v, &o, sizeof(struct object_type *));
}

struct value_type *value_from_exception(struct value_type *v, struct exception_type *ex)
{
	return value_from(v, &ex, sizeof(struct exception_type *));
}

struct value_type *value_from_throwable(struct value_type *v, struct throwable_type *th)
{
	return value_from(v, &th, sizeof(struct throwable_type *));
}

struct value_type *value_from_type(struct value_type *v, struct type_type *t)
{
	return value_from(v, &t, sizeof(struct type_type *));
}

struct value_type *value_from_template(struct value_type *v, struct template_type *tpl)
{
	return value_from(v, &tpl, sizeof(struct template_type *));
}

void value_type_destroy(struct value_type *v)
{
	/* TODO: Disable logs here until log is completely thread safe and async signal safe */

	if (v != NULL)
	{
		type_id id = value_type_id(v);

		if (type_id_array(id) == 0)
		{
			size_t index, size = value_type_count(v);

			struct value_type **v_array = value_to_array(v);

			/* log_write("metacall", LOG_LEVEL_DEBUG, "Destroy array value <%p> of size %u", (void *)v, size); */

			for (index = 0; index < size; ++index)
			{
				value_type_destroy(v_array[index]);
			}
		}
		else if (type_id_map(id) == 0)
		{
			size_t index, size = value_type_count(v);

			struct value_type **v_map = value_to_map(v);

			/* log_write("metacall", LOG_LEVEL_DEBUG, "Destroy map value <%p> of size %u", (void *)v, size); */

			for (index = 0; index < size; ++index)
			{
				value_type_destroy(v_map[index]);
			}
		}
		else if (type_id_future(id) == 0)
		{
			struct future_type *f = value_to_future(v);

			/* log_write("metacall", LOG_LEVEL_DEBUG, "Destroy future value <%p>", (void *)v); */

			future_destroy(f);
		}
		else if (type_id_function(id) == 0)
		{
			struct function_type *f = value_to_function(v);

			/*
			const char *name = function_name(f);

			if (name == NULL)
			{
				log_write("metacall", LOG_LEVEL_DEBUG, "Destroy anonymous function <%p> value <%p>", (void *)f, (void *)v);
			}
			else
			{
				log_write("metacall", LOG_LEVEL_DEBUG, "Destroy function %s <%p> value <%p>", name, (void *)f, (void *)v);
			}
			*/

			function_destroy(f);
		}
		else if (type_id_class(id) == 0)
		{
			struct class_type *c = value_to_class(v);

			/*
			const char *name = class_name(c);

			if (name == NULL)
			{
				log_write("metacall", LOG_LEVEL_DEBUG, "Destroy anonymous class <%p> value <%p>", (void *)c, (void *)v);
			}
			else
			{
				log_write("metacall", LOG_LEVEL_DEBUG, "Destroy class %s <%p> value <%p>", name, (void *)c, (void *)v);
			}
			*/

			class_destroy(c);
		}
		else if (type_id_type(id) == 0)
		{
			struct type_type *t = value_to_type(v);

			type_destroy(t);
		}
		else if (type_id_template(id) == 0)
		{
			struct template_type *tpl = value_to_template(v);

			template_destroy(tpl);
		}
		else if (type_id_object(id) == 0)
		{
			struct object_type *o = value_to_object(v);
			int delete_return;

			/*
			const char *name = object_name(o);

			if (name == NULL)
			{
				log_write("metacall", LOG_LEVEL_DEBUG, "Destroy anonymous object <%p> value <%p>", (void *)o, (void *)v);
			}
			else
			{
				log_write("metacall", LOG_LEVEL_DEBUG, "Destroy object %s <%p> value <%p>", name, (void *)o, (void *)v);
			}
			*/

			delete_return = object_delete(o);

			if (delete_return != 0)
			{
				log_write("metacall", LOG_LEVEL_ERROR, "Invalid deletion of object <%p>, destructor return error code %d", (void *)o, delete_return);
			}

			object_destroy(o);
		}
		else if (type_id_exception(id) == 0)
		{
			struct exception_type *ex = value_to_exception(v);

			/* log_write("metacall", LOG_LEVEL_DEBUG, "Destroy exception value <%p>", (void *)v); */

			exception_destroy(ex);
		}
		else if (type_id_throwable(id) == 0)
		{
			struct throwable_type *th = value_to_throwable(v);

			/* log_write("metacall", LOG_LEVEL_DEBUG, "Destroy throwable value <%p> containing the value <%p>", (void *)v, (void *)throwable_value(th)); */

			throwable_destroy(th);
		}

		if (type_id_invalid(id) != 0)
		{
			value_destroy(v);
		}
		else
		{
			log_write("metacall", LOG_LEVEL_ERROR, "Trying to destroy an invalid value <%p>", (void *)v);
		}
	}
}
