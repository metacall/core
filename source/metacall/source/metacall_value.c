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

/* -- Headers -- */

#include <metacall/metacall_value.h>

#include <portability/portability_assert.h>

#include <reflect/reflect_class.h>
#include <reflect/reflect_function.h>
#include <reflect/reflect_future.h>
#include <reflect/reflect_object.h>
#include <reflect/reflect_template.h>
#include <reflect/reflect_value.h>
#include <reflect/reflect_value_type.h>

/* -- Member Data -- */

static const enum metacall_value_id value_id_map[] = {
	METACALL_BOOL,
	METACALL_CHAR,
	METACALL_SHORT,
	METACALL_INT,
	METACALL_LONG,
	METACALL_FLOAT,
	METACALL_DOUBLE,
	METACALL_STRING,
	METACALL_BUFFER,
	METACALL_ARRAY,
	METACALL_MAP,
	METACALL_PTR,
	METACALL_FUTURE,
	METACALL_FUNCTION,
	METACALL_NULL,
	METACALL_CLASS,
	METACALL_OBJECT,
	METACALL_EXCEPTION,
	METACALL_THROWABLE,
	METACALL_TYPE,
	METACALL_TEMPLATE
};

/* -- Static Assertions -- */

portability_static_assert((int)TYPE_SIZE == (int)METACALL_SIZE,
	"Type size does not match MetaCall type size");

portability_static_assert(((int)TYPE_BOOL == (int)METACALL_BOOL) &&
							  ((int)TYPE_CHAR == (int)METACALL_CHAR) &&
							  ((int)TYPE_SHORT == (int)METACALL_SHORT) &&
							  ((int)TYPE_INT == (int)METACALL_INT) &&
							  ((int)TYPE_LONG == (int)METACALL_LONG) &&
							  ((int)TYPE_FLOAT == (int)METACALL_FLOAT) &&
							  ((int)TYPE_DOUBLE == (int)METACALL_DOUBLE) &&
							  ((int)TYPE_STRING == (int)METACALL_STRING) &&
							  ((int)TYPE_BUFFER == (int)METACALL_BUFFER) &&
							  ((int)TYPE_ARRAY == (int)METACALL_ARRAY) &&
							  ((int)TYPE_MAP == (int)METACALL_MAP) &&
							  ((int)TYPE_PTR == (int)METACALL_PTR) &&
							  ((int)TYPE_FUTURE == (int)METACALL_FUTURE) &&
							  ((int)TYPE_FUNCTION == (int)METACALL_FUNCTION) &&
							  ((int)TYPE_NULL == (int)METACALL_NULL) &&
							  ((int)TYPE_CLASS == (int)METACALL_CLASS) &&
							  ((int)TYPE_OBJECT == (int)METACALL_OBJECT) &&
							  ((int)TYPE_EXCEPTION == (int)METACALL_EXCEPTION) &&
							  ((int)TYPE_THROWABLE == (int)METACALL_THROWABLE) &&
							  ((int)TYPE_TYPE == (int)METACALL_TYPE) &&
							  ((int)TYPE_TEMPLATE == (int)METACALL_TEMPLATE) &&
							  ((int)TYPE_SIZE == (int)METACALL_SIZE) &&
							  ((int)TYPE_INVALID == (int)METACALL_INVALID),
	"Internal reflect value types does not match with public metacall API value types");

portability_static_assert((int)sizeof(value_id_map) / sizeof(value_id_map[0]) == (int)METACALL_SIZE,
	"Size of value id map does not match the type size");

/* -- Methods -- */

static int metacall_future_create(struct future_type *f, future_impl impl)
{
	(void)f;
	(void)impl;

	return 0;
}

static struct value_type *metacall_future_await(struct future_type *f, future_impl impl, future_resolve_callback resolve, future_reject_callback reject, void *context)
{
	(void)f;
	(void)impl;
	(void)resolve;
	(void)reject;
	(void)context;

	return NULL;
}

static void metacall_future_destroy(struct future_type *f, future_impl impl)
{
	(void)f;
	(void)impl;
}

static struct future_interface_type *metacall_future_singleton(void)
{
	static struct future_interface_type metacall_future_interface = {
		&metacall_future_create,
		&metacall_future_await,
		&metacall_future_destroy
	};

	return &metacall_future_interface;
}

static int metacall_function_create(struct function_type *f, function_impl impl)
{
	(void)f;
	(void)impl;

	return 0;
}

static struct value_type *metacall_function_invoke(struct function_type *f, function_impl impl, struct value_type *args[], size_t argc)
{
	(void)f;
	(void)impl;
	(void)args;
	(void)argc;

	return NULL;
}

static struct value_type *metacall_function_await(struct function_type *f, function_impl impl, struct value_type *args[], size_t argc, function_resolve_callback resolve, function_reject_callback reject, void *context)
{
	(void)f;
	(void)impl;
	(void)args;
	(void)argc;
	(void)resolve;
	(void)reject;
	(void)context;

	return NULL;
}

static void metacall_function_destroy(struct function_type *f, function_impl impl)
{
	(void)f;
	(void)impl;
}

static struct function_interface_type *metacall_function_singleton(void)
{
	static struct function_interface_type metacall_function_interface = {
		&metacall_function_create,
		&metacall_function_invoke,
		&metacall_function_await,
		&metacall_function_destroy
	};

	return &metacall_function_interface;
}

static int metacall_class_create(struct class_type *cls, class_impl impl)
{
	(void)cls;
	(void)impl;

	return 0;
}

static struct object_type *metacall_class_constructor(struct class_type *cls, class_impl impl, const char *name, struct constructor_type *ctor, struct value_type *args[], size_t argc)
{
	(void)cls;
	(void)impl;
	(void)name;
	(void)ctor;
	(void)args;
	(void)argc;

	return NULL;
}

static struct value_type *metacall_class_static_get(struct class_type *cls, class_impl impl, struct accessor_type *accessor)
{
	(void)cls;
	(void)impl;
	(void)accessor;

	return NULL;
}

static int metacall_class_static_set(struct class_type *cls, class_impl impl, struct accessor_type *accessor, struct value_type *v)
{
	(void)cls;
	(void)impl;
	(void)accessor;
	(void)v;

	return 0;
}

static struct value_type *metacall_class_static_invoke(struct class_type *cls, class_impl impl, struct method_type *method, struct value_type *args[], size_t argc)
{
	(void)cls;
	(void)impl;
	(void)method;
	(void)args;
	(void)argc;

	return NULL;
}

static struct value_type *metacall_class_static_await(struct class_type *cls, class_impl impl, struct method_type *method, struct value_type *args[], size_t argc, class_resolve_callback resolve, class_reject_callback reject, void *context)
{
	(void)cls;
	(void)impl;
	(void)method;
	(void)args;
	(void)argc;
	(void)resolve;
	(void)reject;
	(void)context;

	return NULL;
}

static void metacall_class_destroy(struct class_type *cls, class_impl impl)
{
	(void)cls;
	(void)impl;
}

static struct class_interface_type *metacall_class_singleton(void)
{
	static struct class_interface_type metacall_class_interface = {
		&metacall_class_create,
		&metacall_class_constructor,
		&metacall_class_static_get,
		&metacall_class_static_set,
		&metacall_class_static_invoke,
		&metacall_class_static_await,
		&metacall_class_destroy
	};

	return &metacall_class_interface;
}

static int metacall_object_create(struct object_type *obj, object_impl impl)
{
	(void)obj;
	(void)impl;

	return 0;
}

static struct value_type *metacall_object_get(struct object_type *obj, object_impl impl, struct accessor_type *accessor)
{
	(void)obj;
	(void)impl;
	(void)accessor;

	return NULL;
}

static int metacall_object_set(struct object_type *obj, object_impl impl, struct accessor_type *accessor, struct value_type *v)
{
	(void)obj;
	(void)impl;
	(void)accessor;
	(void)v;

	return 0;
}

static struct value_type *metacall_object_method_invoke(struct object_type *obj, object_impl impl, struct method_type *method, struct value_type *args[], size_t argc)
{
	(void)obj;
	(void)impl;
	(void)method;
	(void)args;
	(void)argc;

	return NULL;
}

static struct value_type *metacall_object_method_await(struct object_type *obj, object_impl impl, struct method_type *method, struct value_type *args[], size_t argc, object_resolve_callback resolve, object_reject_callback reject, void *context)
{
	(void)obj;
	(void)impl;
	(void)method;
	(void)args;
	(void)argc;
	(void)resolve;
	(void)reject;
	(void)context;

	return NULL;
}

static int metacall_object_destructor(struct object_type *obj, object_impl impl)
{
	(void)obj;
	(void)impl;

	return 0;
}

static void metacall_object_destroy(struct object_type *obj, object_impl impl)
{
	(void)obj;
	(void)impl;
}

static struct object_interface_type *metacall_object_singleton(void)
{
	static struct object_interface_type metacall_object_interface = {
		&metacall_object_create,
		&metacall_object_get,
		&metacall_object_set,
		&metacall_object_method_invoke,
		&metacall_object_method_await,
		&metacall_object_destructor,
		&metacall_object_destroy
	};

	return &metacall_object_interface;
}

static int metacall_template_create(struct template_type *tpl, template_impl impl)
{
	(void)tpl;
	(void)impl;

	return 0;
}

static struct value_type *metacall_template_instantiate(struct template_type *tpl, template_impl impl, struct template_argument_type args[], size_t size)
{
	(void)tpl;
	(void)impl;
	(void)args;
	(void)size;

	return NULL;
}

static void metacall_template_destroy(struct template_type *tpl, template_impl impl)
{
	(void)tpl;
	(void)impl;
}

static struct template_interface_type *metacall_template_singleton(void)
{
	static struct template_interface_type metacall_template_interface = {
		&metacall_template_create,
		&metacall_template_instantiate,
		&metacall_template_destroy
	};

	return &metacall_template_interface;
}

metacall_value_t *metacall_value_create(enum metacall_value_id id)
{
	switch (id)
	{
		case METACALL_BOOL:
			return value_create_bool(0L);

		case METACALL_CHAR:
			return value_create_char(0);

		case METACALL_SHORT:
			return value_create_short(0);

		case METACALL_INT:
			return value_create_int(0);

		case METACALL_LONG:
			return value_create_long(0L);

		case METACALL_FLOAT:
			return value_create_float(0.0f);

		case METACALL_DOUBLE:
			return value_create_double(0.0f);

		case METACALL_STRING:
			return value_create_string("", 0);

		case METACALL_BUFFER:
			return value_create_buffer("", 1);

		case METACALL_ARRAY:
			return value_create_array(NULL, 0);

		case METACALL_MAP:
			return value_create_map(NULL, 0);

		case METACALL_PTR:
			return value_create_ptr(NULL);

		case METACALL_FUTURE:
			return value_create_future(future_create(NULL, &metacall_future_singleton));

		case METACALL_FUNCTION:
			return value_create_function(function_create(NULL, 0, NULL, &metacall_function_singleton));

		case METACALL_NULL:
			return value_create_null();

		case METACALL_CLASS:
			return value_create_class(class_create(NULL, ACCESSOR_TYPE_STATIC, NULL, &metacall_class_singleton));

		case METACALL_OBJECT:
			return value_create_object(object_create(NULL, ACCESSOR_TYPE_STATIC, NULL, &metacall_object_singleton, class_create(NULL, ACCESSOR_TYPE_STATIC, NULL, &metacall_class_singleton)));

		case METACALL_EXCEPTION:
			return value_create_exception(exception_create_const("", "", 0, ""));

		case METACALL_THROWABLE:
			return value_create_throwable(throwable_create(metacall_value_create(METACALL_EXCEPTION)));

		case METACALL_TYPE:
			return value_create_type(type_create(TYPE_NULL, "", NULL, NULL));

		case METACALL_TEMPLATE:
			return value_create_template(template_create("", TYPE_FUNCTION, NULL, &metacall_template_singleton));

		case METACALL_SIZE:
		case METACALL_INVALID:
		default:
			return NULL;
	}
}

metacall_value_t *metacall_value_create_bool(boolean b)
{
	return value_create_bool(b);
}

metacall_value_t *metacall_value_create_char(char c)
{
	return value_create_char(c);
}

metacall_value_t *metacall_value_create_short(short s)
{
	return value_create_short(s);
}

metacall_value_t *metacall_value_create_int(int i)
{
	return value_create_int(i);
}

metacall_value_t *metacall_value_create_long(long l)
{
	return value_create_long(l);
}

metacall_value_t *metacall_value_create_float(float f)
{
	return value_create_float(f);
}

metacall_value_t *metacall_value_create_double(double d)
{
	return value_create_double(d);
}

metacall_value_t *metacall_value_create_string(const char *str, size_t length)
{
	return value_create_string(str, length);
}

metacall_value_t *metacall_value_create_buffer(const void *buffer, size_t size)
{
	return value_create_buffer(buffer, size);
}

metacall_value_t *metacall_value_create_array(metacall_value_t *const values[], size_t size)
{
	return value_create_array((struct value_type *const *)values, size);
}

metacall_value_t *metacall_value_create_map(metacall_value_t *const tuples[], size_t size)
{
	return value_create_map((struct value_type *const *)tuples, size);
}

metacall_value_t *metacall_value_create_ptr(const void *ptr)
{
	return value_create_ptr(ptr);
}

metacall_value_t *metacall_value_create_future(metacall_future_t *f)
{
	return value_create_future(f);
}

metacall_value_t *metacall_value_create_function(metacall_function_t *f)
{
	return value_create_function(f);
}

metacall_value_t *metacall_value_create_function_closure(metacall_function_t *f, void *c)
{
	return value_create_function_closure(f, c);
}

metacall_value_t *metacall_value_create_null(void)
{
	return value_create_null();
}

metacall_value_t *metacall_value_create_class(metacall_class_t *c)
{
	return value_create_class(c);
}

metacall_value_t *metacall_value_create_object(metacall_object_t *o)
{
	return value_create_object(o);
}

metacall_value_t *metacall_value_create_exception(metacall_exception_t *ex)
{
	return value_create_exception(ex);
}

metacall_value_t *metacall_value_create_throwable(metacall_throwable_t *th)
{
	return value_create_throwable(th);
}

metacall_value_t *metacall_value_create_type(metacall_type_t *t)
{
	return value_create_type(t);
}

metacall_value_t *metacall_value_create_template(metacall_template_t *tpl)
{
	return value_create_template(tpl);
}

size_t metacall_value_size(metacall_value_t *v)
{
	return value_type_size(v);
}

size_t metacall_value_count(metacall_value_t *v)
{
	return value_type_count(v);
}

enum metacall_value_id metacall_value_id(metacall_value_t *v)
{
	type_id id = value_type_id(v);

	if (id >= 0 && id < TYPE_SIZE)
	{
		return value_id_map[id];
	}

	return METACALL_INVALID;
}

const char *metacall_value_id_name(enum metacall_value_id id)
{
	return type_id_name(id);
}

const char *metacall_value_type_name(metacall_value_t *v)
{
	type_id id = value_type_id(v);

	return type_id_name(id);
}

metacall_value_t *metacall_value_copy(metacall_value_t *v)
{
	return value_type_copy(v);
}

metacall_value_t *metacall_value_reference(metacall_value_t *v)
{
	return value_type_reference(v);
}

metacall_value_t *metacall_value_dereference(metacall_value_t *v)
{
	return value_type_dereference(v);
}

void metacall_value_move(metacall_value_t *src, metacall_value_t *dst)
{
	value_move(src, dst);
}

boolean metacall_value_to_bool(metacall_value_t *v)
{
	portability_assert(value_type_id(v) == TYPE_BOOL);

	return value_to_bool(v);
}

char metacall_value_to_char(metacall_value_t *v)
{
	portability_assert(value_type_id(v) == TYPE_CHAR);

	return value_to_char(v);
}

short metacall_value_to_short(metacall_value_t *v)
{
	portability_assert(value_type_id(v) == TYPE_SHORT);

	return value_to_short(v);
}

int metacall_value_to_int(metacall_value_t *v)
{
	portability_assert(value_type_id(v) == TYPE_INT);

	return value_to_int(v);
}

long metacall_value_to_long(metacall_value_t *v)
{
	portability_assert(value_type_id(v) == TYPE_LONG);

	return value_to_long(v);
}

float metacall_value_to_float(metacall_value_t *v)
{
	portability_assert(value_type_id(v) == TYPE_FLOAT);

	return value_to_float(v);
}

double metacall_value_to_double(metacall_value_t *v)
{
	portability_assert(value_type_id(v) == TYPE_DOUBLE);

	return value_to_double(v);
}

char *metacall_value_to_string(metacall_value_t *v)
{
	portability_assert(value_type_id(v) == TYPE_STRING);

	return value_to_string(v);
}

void *metacall_value_to_buffer(metacall_value_t *v)
{
	portability_assert(value_type_id(v) == TYPE_BUFFER);

	return value_to_buffer(v);
}

metacall_value_t **metacall_value_to_array(metacall_value_t *v)
{
	portability_assert(value_type_id(v) == TYPE_ARRAY);

	return value_to_array(v);
}

metacall_value_t **metacall_value_to_map(metacall_value_t *v)
{
	portability_assert(value_type_id(v) == TYPE_MAP);

	return value_to_map(v);
}

void *metacall_value_to_ptr(metacall_value_t *v)
{
	portability_assert(value_type_id(v) == TYPE_PTR);

	return value_to_ptr(v);
}

metacall_future_t *metacall_value_to_future(metacall_value_t *v)
{
	portability_assert(value_type_id(v) == TYPE_FUTURE);

	return value_to_future(v);
}

metacall_function_t *metacall_value_to_function(metacall_value_t *v)
{
	portability_assert(value_type_id(v) == TYPE_FUNCTION);

	return value_to_function(v);
}

void *metacall_value_to_null(metacall_value_t *v)
{
	portability_assert(value_type_id(v) == TYPE_NULL);

	return value_to_null(v);
}

metacall_class_t *metacall_value_to_class(metacall_value_t *v)
{
	portability_assert(value_type_id(v) == TYPE_CLASS);

	return value_to_class(v);
}

metacall_object_t *metacall_value_to_object(metacall_value_t *v)
{
	portability_assert(value_type_id(v) == TYPE_OBJECT);

	return value_to_object(v);
}

metacall_exception_t *metacall_value_to_exception(metacall_value_t *v)
{
	portability_assert(value_type_id(v) == TYPE_EXCEPTION);

	return value_to_exception(v);
}

metacall_throwable_t *metacall_value_to_throwable(metacall_value_t *v)
{
	portability_assert(value_type_id(v) == TYPE_THROWABLE);

	return value_to_throwable(v);
}

metacall_type_t *metacall_value_to_type(metacall_value_t *v)
{
	portability_assert(value_type_id(v) == TYPE_TYPE);

	return value_to_type(v);
}

metacall_template_t *metacall_value_to_template(metacall_value_t *v)
{
	portability_assert(value_type_id(v) == TYPE_TEMPLATE);

	return value_to_template(v);
}

metacall_value_t *metacall_value_from_bool(metacall_value_t *v, boolean b)
{
	return value_from_bool(v, b);
}

metacall_value_t *metacall_value_from_char(metacall_value_t *v, char c)
{
	return value_from_char(v, c);
}

metacall_value_t *metacall_value_from_short(metacall_value_t *v, short s)
{
	return value_from_short(v, s);
}

metacall_value_t *metacall_value_from_int(metacall_value_t *v, int i)
{
	return value_from_int(v, i);
}

metacall_value_t *metacall_value_from_long(metacall_value_t *v, long l)
{
	return value_from_long(v, l);
}

metacall_value_t *metacall_value_from_float(metacall_value_t *v, float f)
{
	return value_from_float(v, f);
}

metacall_value_t *metacall_value_from_double(metacall_value_t *v, double d)
{
	return value_from_double(v, d);
}

metacall_value_t *metacall_value_from_string(metacall_value_t *v, const char *str, size_t length)
{
	return value_from_string(v, str, length);
}

metacall_value_t *metacall_value_from_buffer(metacall_value_t *v, const void *buffer, size_t size)
{
	return value_from_buffer(v, buffer, size);
}

metacall_value_t *metacall_value_from_array(metacall_value_t *v, metacall_value_t *const values[], size_t size)
{
	return value_from_array(v, (struct value_type *const *)values, size);
}

metacall_value_t *metacall_value_from_map(metacall_value_t *v, metacall_value_t *const tuples[], size_t size)
{
	return value_from_map(v, (struct value_type *const *)tuples, size);
}

metacall_value_t *metacall_value_from_ptr(metacall_value_t *v, const void *ptr)
{
	return value_from_ptr(v, ptr);
}

metacall_value_t *metacall_value_from_future(metacall_value_t *v, metacall_future_t *f)
{
	return value_from_future(v, f);
}

metacall_value_t *metacall_value_from_function(metacall_value_t *v, metacall_function_t *f)
{
	return value_from_function(v, f);
}

metacall_value_t *metacall_value_from_null(metacall_value_t *v)
{
	return value_from_null(v);
}

metacall_value_t *metacall_value_from_class(metacall_value_t *v, metacall_class_t *c)
{
	return value_from_class(v, c);
}

metacall_value_t *metacall_value_from_object(metacall_value_t *v, metacall_object_t *o)
{
	return value_from_object(v, o);
}

metacall_value_t *metacall_value_from_exception(metacall_value_t *v, metacall_exception_t *ex)
{
	return value_from_exception(v, ex);
}

metacall_value_t *metacall_value_from_throwable(metacall_value_t *v, metacall_throwable_t *th)
{
	return value_from_throwable(v, th);
}

metacall_value_t *metacall_value_from_type(metacall_value_t *v, metacall_type_t *t)
{
	return value_from_type(v, t);
}

metacall_value_t *metacall_value_from_template(metacall_value_t *v, metacall_template_t *tpl)
{
	return value_from_template(v, tpl);
}

metacall_value_t *metacall_value_cast(metacall_value_t *v, enum metacall_value_id id)
{
	return (void *)value_type_cast(v, (type_id)id);
}

boolean metacall_value_cast_bool(metacall_value_t **v)
{
	if (value_type_id(*v) != TYPE_BOOL)
	{
		struct value_type *v_cast = value_type_cast(*v, TYPE_BOOL);

		if (v_cast != NULL)
		{
			*v = v_cast;
		}
	}

	return value_to_bool(*v);
}

char metacall_value_cast_char(metacall_value_t **v)
{
	if (value_type_id(*v) != TYPE_CHAR)
	{
		struct value_type *v_cast = value_type_cast(*v, TYPE_CHAR);

		if (v_cast != NULL)
		{
			*v = v_cast;
		}
	}

	return value_to_char(*v);
}

short metacall_value_cast_short(metacall_value_t **v)
{
	if (value_type_id(*v) != TYPE_SHORT)
	{
		struct value_type *v_cast = value_type_cast(*v, TYPE_SHORT);

		if (v_cast != NULL)
		{
			*v = v_cast;
		}
	}

	return value_to_short(*v);
}

int metacall_value_cast_int(metacall_value_t **v)
{
	if (value_type_id(*v) != TYPE_INT)
	{
		struct value_type *v_cast = value_type_cast(*v, TYPE_INT);

		if (v_cast != NULL)
		{
			*v = v_cast;
		}
	}

	return value_to_int(*v);
}

long metacall_value_cast_long(metacall_value_t **v)
{
	if (value_type_id(*v) != TYPE_LONG)
	{
		struct value_type *v_cast = value_type_cast(*v, TYPE_LONG);

		if (v_cast != NULL)
		{
			*v = v_cast;
		}
	}

	return value_to_long(*v);
}

float metacall_value_cast_float(metacall_value_t **v)
{
	if (value_type_id(*v) != TYPE_FLOAT)
	{
		struct value_type *v_cast = value_type_cast(*v, TYPE_FLOAT);

		if (v_cast != NULL)
		{
			*v = v_cast;
		}
	}

	return value_to_float(*v);
}

double metacall_value_cast_double(metacall_value_t **v)
{
	if (value_type_id(*v) != TYPE_DOUBLE)
	{
		struct value_type *v_cast = value_type_cast(*v, TYPE_DOUBLE);

		if (v_cast != NULL)
		{
			*v = v_cast;
		}
	}

	return value_to_double(*v);
}

char *metacall_value_cast_string(metacall_value_t **v)
{
	if (value_type_id(*v) != TYPE_STRING)
	{
		struct value_type *v_cast = value_type_cast(*v, TYPE_STRING);

		if (v_cast != NULL)
		{
			*v = v_cast;
		}
	}

	return value_to_string(*v);
}

void *metacall_value_cast_buffer(metacall_value_t **v)
{
	if (value_type_id(*v) != TYPE_BUFFER)
	{
		struct value_type *v_cast = value_type_cast(*v, TYPE_BUFFER);

		if (v_cast != NULL)
		{
			*v = v_cast;
		}
	}

	return value_to_buffer(*v);
}

metacall_value_t **metacall_value_cast_array(metacall_value_t **v)
{
	if (value_type_id(*v) != TYPE_ARRAY)
	{
		struct value_type *v_cast = value_type_cast(*v, TYPE_ARRAY);

		if (v_cast != NULL)
		{
			*v = v_cast;
		}
	}

	return value_to_array(*v);
}

metacall_value_t **metacall_value_cast_map(metacall_value_t **v)
{
	if (value_type_id(*v) != TYPE_MAP)
	{
		struct value_type *v_cast = value_type_cast(*v, TYPE_MAP);

		if (v_cast != NULL)
		{
			*v = v_cast;
		}
	}

	return value_to_map(*v);
}

void *metacall_value_cast_ptr(metacall_value_t **v)
{
	if (value_type_id(*v) != TYPE_PTR)
	{
		struct value_type *v_cast = value_type_cast(*v, TYPE_PTR);

		if (v_cast != NULL)
		{
			*v = v_cast;
		}
	}

	return value_to_ptr(*v);
}

metacall_future_t *metacall_value_cast_future(metacall_value_t **v)
{
	if (value_type_id(*v) != TYPE_FUTURE)
	{
		struct value_type *v_cast = value_type_cast(*v, TYPE_FUTURE);

		if (v_cast != NULL)
		{
			*v = v_cast;
		}
	}

	return value_to_future(*v);
}

metacall_function_t *metacall_value_cast_function(metacall_value_t **v)
{
	if (value_type_id(*v) != TYPE_FUNCTION)
	{
		struct value_type *v_cast = value_type_cast(*v, TYPE_FUNCTION);

		if (v_cast != NULL)
		{
			*v = v_cast;
		}
	}

	return value_to_function(*v);
}

void *metacall_value_cast_null(metacall_value_t **v)
{
	if (value_type_id(*v) != TYPE_NULL)
	{
		struct value_type *v_cast = value_type_cast(*v, TYPE_NULL);

		if (v_cast != NULL)
		{
			*v = v_cast;
		}
	}

	return value_to_null(*v);
}

metacall_class_t *metacall_value_cast_class(metacall_value_t **v)
{
	if (value_type_id(*v) != TYPE_CLASS)
	{
		struct value_type *v_cast = value_type_cast(*v, TYPE_CLASS);

		if (v_cast != NULL)
		{
			*v = v_cast;
		}
	}

	return value_to_class(*v);
}

metacall_object_t *metacall_value_cast_object(metacall_value_t **v)
{
	if (value_type_id(*v) != TYPE_OBJECT)
	{
		struct value_type *v_cast = value_type_cast(*v, TYPE_OBJECT);

		if (v_cast != NULL)
		{
			*v = v_cast;
		}
	}

	return value_to_object(*v);
}

metacall_exception_t *metacall_value_cast_exception(metacall_value_t **v)
{
	if (value_type_id(*v) != TYPE_EXCEPTION)
	{
		struct value_type *v_cast = value_type_cast(*v, TYPE_EXCEPTION);

		if (v_cast != NULL)
		{
			*v = v_cast;
		}
	}

	return value_to_exception(*v);
}

metacall_throwable_t *metacall_value_cast_throwable(metacall_value_t **v)
{
	if (value_type_id(*v) != TYPE_THROWABLE)
	{
		struct value_type *v_cast = value_type_cast(*v, TYPE_THROWABLE);

		if (v_cast != NULL)
		{
			*v = v_cast;
		}
	}

	return value_to_throwable(*v);
}

metacall_type_t *metacall_value_cast_type(metacall_value_t **v)
{
	if (value_type_id(*v) != TYPE_TYPE)
	{
		struct value_type *v_cast = value_type_cast(*v, TYPE_TYPE);

		if (v_cast != NULL)
		{
			*v = v_cast;
		}
	}

	return value_to_type(*v);
}

metacall_template_t *metacall_value_cast_template(metacall_value_t **v)
{
	if (value_type_id(*v) != TYPE_TEMPLATE)
	{
		struct value_type *v_cast = value_type_cast(*v, TYPE_TEMPLATE);

		if (v_cast != NULL)
		{
			*v = v_cast;
		}
	}

	return value_to_template(*v);
}

void metacall_value_destroy(metacall_value_t *v)
{
	value_type_destroy(v);
}
