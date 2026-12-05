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

#include <adt/adt_map.h>
#include <adt/adt_set.h>
#include <adt/adt_vector.h>

#include <reflect/reflect_class.h>
#include <reflect/reflect_value_type.h>

#include <reflect/reflect_accessor.h>

#include <reflect/reflect_memory_tracker.h>

#include <threading/threading_atomic_ref_count.h>

#include <log/log.h>

#include <stdlib.h>
#include <string.h>

struct class_type
{
	char *name;
	enum accessor_type_id accessor;
	class_impl impl;
	struct class_interface_type *interface;
	struct threading_atomic_ref_count_type ref;
	struct vector_type *constructors;
	struct map_type *methods;
	struct map_type *static_methods;
	struct set_type *attributes;
	struct set_type *static_attributes;
};

reflect_memory_tracker(class_stats);

static struct value_type *class_metadata_name(struct class_type *cls);
static struct value_type *class_metadata_constructors(struct class_type *cls);
static struct value_type *class_metadata_methods_impl(const char name[], size_t size, struct map_type *methods);
static struct value_type *class_metadata_methods(struct class_type *cls);
static struct value_type *class_metadata_static_methods(struct class_type *cls);
static struct value_type *class_metadata_attributes_impl(const char name[], size_t size, struct set_type *attributes);
static struct value_type *class_metadata_attributes(struct class_type *cls);
static struct value_type *class_metadata_static_attributes(struct class_type *cls);
static struct method_type *class_get_method_type_safe(struct vector_type *v, type_id ret, type_id args[], size_t size);
static void class_constructors_destroy(struct class_type *cls);

struct class_type *class_create(const char *name, enum accessor_type_id accessor, class_impl impl, class_impl_interface_singleton singleton)
{
	struct class_type *cls = malloc(sizeof(struct class_type));

	if (cls == NULL)
	{
		return NULL;
	}

	if (name != NULL)
	{
		size_t cls_name_size = strlen(name) + 1;

		cls->name = malloc(sizeof(char) * cls_name_size);

		if (cls->name == NULL)
		{
			log_write("metacall", LOG_LEVEL_ERROR, "Invalid class name allocation <%s>", name);

			free(cls);

			return NULL;
		}

		memcpy(cls->name, name, cls_name_size);
	}
	else
	{
		cls->name = NULL;
	}

	cls->impl = impl;
	cls->accessor = accessor;
	threading_atomic_ref_count_initialize(&cls->ref);
	cls->interface = singleton ? singleton() : NULL;
	cls->constructors = vector_create_type(struct constructor_type *);
	cls->methods = map_create(&hash_callback_str, &comparable_callback_str);
	cls->static_methods = map_create(&hash_callback_str, &comparable_callback_str);
	cls->attributes = set_create(&hash_callback_str, &comparable_callback_str);
	cls->static_attributes = set_create(&hash_callback_str, &comparable_callback_str);

	if (cls->interface != NULL && cls->interface->create != NULL)
	{
		if (cls->interface->create(cls, impl) != 0)
		{
			log_write("metacall", LOG_LEVEL_ERROR, "Invalid class (%s) create callback <%p>", cls->name, cls->interface->create);

			free(cls->name);
			threading_atomic_ref_count_destroy(&cls->ref);
			vector_destroy(cls->constructors);
			map_destroy(cls->methods);
			map_destroy(cls->static_methods);
			set_destroy(cls->attributes);
			set_destroy(cls->static_attributes);
			free(cls);

			return NULL;
		}
	}

	reflect_memory_tracker_allocation(class_stats);

	return cls;
}

int class_increment_reference(struct class_type *cls)
{
	if (cls == NULL)
	{
		return 1;
	}

	if (threading_atomic_ref_count_increment(&cls->ref) == 1)
	{
		return 1;
	}

	reflect_memory_tracker_increment(class_stats);

	return 0;
}

int class_decrement_reference(struct class_type *cls)
{
	if (cls == NULL)
	{
		return 1;
	}

	if (threading_atomic_ref_count_decrement(&cls->ref) == 1)
	{
		return 1;
	}

	reflect_memory_tracker_decrement(class_stats);

	return 0;
}

class_impl class_impl_get(struct class_type *cls)
{
	return cls->impl;
}

struct class_interface_type *class_interface_get(struct class_type *cls)
{
	if (cls != NULL)
	{
		return cls->interface;
	}

	return NULL;
}

void class_attributes_begin(struct class_type *cls, struct set_iterator_type *it)
{
	set_iterator_begin(it, cls != NULL ? cls->attributes : NULL);
}

void class_static_attributes_begin(struct class_type *cls, struct set_iterator_type *it)
{
	set_iterator_begin(it, cls != NULL ? cls->static_attributes : NULL);
}

void class_methods_begin(struct class_type *cls, struct map_iterator_type *it)
{
	map_iterator_begin(it, cls != NULL ? cls->methods : NULL);
}

void class_static_methods_begin(struct class_type *cls, struct map_iterator_type *it)
{
	map_iterator_begin(it, cls != NULL ? cls->static_methods : NULL);
}

const char *class_name(struct class_type *cls)
{
	if (cls != NULL)
	{
		return cls->name;
	}

	return NULL;
}

struct value_type *class_metadata_name(struct class_type *cls)
{
	static const char class_str[] = "name";
	struct value_type *name = value_create_array(NULL, 2);
	struct value_type **name_array;

	if (name == NULL)
	{
		return NULL;
	}

	name_array = value_to_array(name);

	name_array[0] = value_create_string(class_str, sizeof(class_str) - 1);

	if (name_array[0] == NULL)
	{
		value_type_destroy(name);

		return NULL;
	}

	name_array[1] = value_create_string(cls->name, strlen(cls->name));

	if (name_array[1] == NULL)
	{
		value_type_destroy(name);

		return NULL;
	}

	return name;
}

struct value_type *class_metadata_constructors(struct class_type *cls)
{
	static const char constructors_str[] = "constructors";
	size_t iterator, size = vector_size(cls->constructors);
	struct value_type **v_array, *v = value_create_array(NULL, 2);
	struct value_type **ctors_array;

	if (v == NULL)
	{
		return NULL;
	}

	v_array = value_to_array(v);
	v_array[0] = value_create_string(constructors_str, sizeof(constructors_str) - 1);

	if (v_array[0] == NULL)
	{
		value_type_destroy(v);
		return NULL;
	}

	v_array[1] = value_create_array(NULL, size);

	if (v_array[1] == NULL)
	{
		value_type_destroy(v);
		return NULL;
	}

	ctors_array = value_to_array(v_array[1]);

	for (iterator = 0; iterator < size; ++iterator)
	{
		ctors_array[iterator] = constructor_metadata(vector_at_type(cls->constructors, iterator, struct constructor_type *));
	}

	return v;
}

struct value_type *class_metadata_methods_impl(const char name[], size_t size, struct map_type *methods)
{
	struct value_type *v = value_create_array(NULL, 2);
	struct value_type **v_array;
	struct map_iterator_type it;
	size_t count;

	if (v == NULL)
	{
		return NULL;
	}

	v_array = value_to_array(v);
	v_array[0] = value_create_string(name, size - 1);

	if (v_array[0] == NULL)
	{
		goto error_value;
	}

	v_array[1] = value_create_array(NULL, map_size(methods));

	if (v_array[1] == NULL)
	{
		goto error_value;
	}

	for (map_iterator_begin(&it, methods), count = 0; map_iterator_end(&it) != 0; map_iterator_next(&it))
	{
		struct value_type **method_array = value_to_array(v_array[1]);

		method_array[count++] = method_metadata((struct method_type *)map_iterator_value(&it));
	}

	return v;
error_value:
	value_type_destroy(v);
	return NULL;
}

struct value_type *class_metadata_methods(struct class_type *cls)
{
	static const char name[] = "methods";
	return class_metadata_methods_impl(name, sizeof(name), cls->methods);
}

struct value_type *class_metadata_static_methods(struct class_type *cls)
{
	static const char name[] = "static_methods";
	return class_metadata_methods_impl(name, sizeof(name), cls->static_methods);
}

struct value_type *class_metadata_attributes_impl(const char name[], size_t size, struct set_type *attributes)
{
	struct value_type *v = value_create_array(NULL, 2);
	struct value_type **v_array;
	struct set_iterator_type it;
	size_t count;

	if (v == NULL)
	{
		return NULL;
	}

	v_array = value_to_array(v);
	v_array[0] = value_create_string(name, size - 1);

	if (v_array[0] == NULL)
	{
		goto error_value;
	}

	v_array[1] = value_create_array(NULL, set_size(attributes));

	if (v_array[1] == NULL)
	{
		goto error_value;
	}

	for (set_iterator_begin(&it, attributes), count = 0; set_iterator_end(&it) != 0; set_iterator_next(&it))
	{
		struct value_type **attribute_array = value_to_array(v_array[1]);

		attribute_array[count++] = attribute_metadata(set_iterator_value(&it));
	}

	return v;
error_value:
	value_type_destroy(v);
	return NULL;
}

struct value_type *class_metadata_attributes(struct class_type *cls)
{
	static const char name[] = "attributes";
	return class_metadata_attributes_impl(name, sizeof(name), cls->attributes);
}

struct value_type *class_metadata_static_attributes(struct class_type *cls)
{
	static const char name[] = "static_attributes";
	return class_metadata_attributes_impl(name, sizeof(name), cls->static_attributes);
}

struct value_type *class_metadata(struct class_type *cls)
{
	/* The structure of the metadata is:
	* {
	*	name: "ClassName",
	*	constructors: [{}],
	*	methods: [{}],
	*	static_methods: [{}],
	*	attributes: {
	*		"attr1": {}
	*	},
	*	static_attributes: {
	*		"static_attr1": {}
	*	}
	* }
	*/

	/* Create class map (name + constructors + methods + static_methods + attributes + static_attributes) */
	struct value_type **c_map, *c = value_create_map(NULL, 6);

	if (c == NULL)
	{
		return NULL;
	}

	c_map = value_to_map(c);

	/* Create class name array */
	c_map[0] = class_metadata_name(cls);

	if (c_map[0] == NULL)
	{
		goto error_value;
	}

	/* Create constructors array */
	c_map[1] = class_metadata_constructors(cls);

	if (c_map[1] == NULL)
	{
		goto error_value;
	}

	/* Create class methods array */
	c_map[2] = class_metadata_methods(cls);

	if (c_map[2] == NULL)
	{
		goto error_value;
	}

	/* Create class static_methods array */
	c_map[3] = class_metadata_static_methods(cls);

	if (c_map[3] == NULL)
	{
		goto error_value;
	}

	/* Create class attributes array */
	c_map[4] = class_metadata_attributes(cls);

	if (c_map[4] == NULL)
	{
		goto error_value;
	}

	/* Create class static_attributes array */
	c_map[5] = class_metadata_static_attributes(cls);

	if (c_map[5] == NULL)
	{
		goto error_value;
	}

	return c;

error_value:
	value_type_destroy(c);
	return NULL;
}

struct object_type *class_new(struct class_type *cls, const char *name, struct constructor_type *ctor, struct value_type *args[], size_t argc)
{
	if (cls != NULL && cls->interface != NULL && cls->interface->constructor != NULL)
	{
		struct object_type *obj = cls->interface->constructor(cls, cls->impl, name, ctor, args, argc);

		if (obj == NULL)
		{
			log_write("metacall", LOG_LEVEL_ERROR, "Invalid class (%s) constructor <%p>", cls->name, cls->interface->static_set);

			return NULL;
		}

		return obj;
	}

	return NULL;
}

struct value_type *class_static_get(struct class_type *cls, const char *key)
{
	if (cls != NULL && cls->interface != NULL && cls->interface->static_get != NULL && key != NULL)
	{
		struct accessor_type accessor;
		struct attribute_type *attr = set_get(cls->static_attributes, (set_key)key);

		if (attr == NULL)
		{
			switch (cls->accessor)
			{
				case ACCESSOR_TYPE_STATIC: {
					log_write("metacall", LOG_LEVEL_ERROR, "Static attribute %s in class %s is not defined", key, cls->name);
					return NULL;
				}

				case ACCESSOR_TYPE_DYNAMIC: {
					accessor.data.key = key;
					break;
				}

				default: {
					break;
				}
			}

			accessor.id = ACCESSOR_TYPE_DYNAMIC;
		}
		else
		{
			accessor.data.attr = attr;
			accessor.id = ACCESSOR_TYPE_STATIC;
		}

		struct value_type *v = cls->interface->static_get(cls, cls->impl, &accessor);

		if (v == NULL)
		{
			log_write("metacall", LOG_LEVEL_ERROR, "Invalid class %s get of static attribute %s", cls->name, key);
		}

		return v;
	}

	return NULL;
}

int class_static_set(struct class_type *cls, const char *key, struct value_type *v)
{
	if (cls != NULL && cls->interface != NULL && cls->interface->static_set != NULL && key != NULL && v != NULL)
	{
		struct accessor_type accessor;
		struct attribute_type *attr = set_get(cls->static_attributes, (set_key)key);

		if (attr == NULL)
		{
			switch (cls->accessor)
			{
				case ACCESSOR_TYPE_STATIC: {
					log_write("metacall", LOG_LEVEL_ERROR, "Static attribute %s in class %s is not defined", key, cls->name);
					return 3;
				}

				case ACCESSOR_TYPE_DYNAMIC: {
					accessor.data.key = key;
					break;
				}

				default: {
					break;
				}
			}

			accessor.id = ACCESSOR_TYPE_DYNAMIC;
		}
		else
		{
			accessor.data.attr = attr;
			accessor.id = ACCESSOR_TYPE_STATIC;
		}

		if (cls->interface->static_set(cls, cls->impl, &accessor, v) != 0)
		{
			log_write("metacall", LOG_LEVEL_ERROR, "Invalid class %s set of static attribute %s", cls->name, key);
			return 2;
		}

		return 0;
	}

	return 1;
}

struct vector_type *class_constructors(struct class_type *cls)
{
	if (cls == NULL)
	{
		return NULL;
	}

	return cls->constructors;
}

struct constructor_type *class_default_constructor(struct class_type *cls)
{
	if (cls == NULL)
	{
		return NULL;
	}

	return (struct constructor_type *)vector_at(cls->constructors, 0);
}

struct constructor_type *class_constructor(struct class_type *cls, type_id args[], size_t size)
{
	/* This method tries to find a valid constructor with correct types,
	* if this cannot be achieved, we return the default constructor and
	* we let the loader handle the new invokation with variadic arguments */
	if (cls == NULL)
	{
		return NULL;
	}

	size_t iterator, constructor_size = vector_size(cls->constructors);

	if (constructor_size == 0)
	{
		log_write("metacall", LOG_LEVEL_ERROR, "Class %s does not have any constructor", cls->name);
		return NULL;
	}
	else if (constructor_size == 1)
	{
		return vector_at_type(cls->constructors, 0, struct constructor_type *);
	}

	for (iterator = 0; iterator < constructor_size; ++iterator)
	{
		struct constructor_type *ctor = vector_at_type(cls->constructors, iterator, struct constructor_type *);

		if (constructor_compare(ctor, args, size) == 0)
		{
			return ctor;
		}
	}

	/* Return default constructor if there is not a match */
	return vector_at_type(cls->constructors, 0, struct constructor_type *);
}

struct vector_type *class_static_methods(struct class_type *cls, const char *key)
{
	if (cls == NULL || key == NULL)
	{
		return NULL;
	}

	return map_get(cls->static_methods, (map_key)key);
}

struct vector_type *class_methods(struct class_type *cls, const char *key)
{
	if (cls == NULL || key == NULL)
	{
		return NULL;
	}

	return map_get(cls->methods, (map_key)key);
}

struct method_type *class_get_method_type_safe(struct vector_type *v, type_id ret, type_id args[], size_t size)
{
	if (v != NULL)
	{
		size_t iterator, method_size = vector_size(v);

		for (iterator = 0; iterator < method_size; ++iterator)
		{
			struct method_type *m = vector_at_type(v, iterator, struct method_type *);

			if (signature_compare(method_signature(m), ret, args, size) == 0)
			{
				vector_destroy(v);
				return m;
			}
		}

		vector_destroy(v);
	}

	return NULL;
}

struct method_type *class_static_method(struct class_type *cls, const char *key, type_id ret, type_id args[], size_t size)
{
	return class_get_method_type_safe(class_static_methods(cls, key), ret, args, size);
}

struct method_type *class_method(struct class_type *cls, const char *key, type_id ret, type_id args[], size_t size)
{
	return class_get_method_type_safe(class_methods(cls, key), ret, args, size);
}

struct attribute_type *class_static_attribute(struct class_type *cls, const char *key)
{
	if (cls == NULL || key == NULL)
	{
		return NULL;
	}

	return set_get(cls->static_attributes, (set_key)key);
}

struct attribute_type *class_attribute(struct class_type *cls, const char *key)
{
	if (cls == NULL || key == NULL)
	{
		return NULL;
	}

	return set_get(cls->attributes, (set_key)key);
}

int class_register_constructor(struct class_type *cls, struct constructor_type *ctor)
{
	if (cls == NULL || ctor == NULL)
	{
		return 1;
	}

	vector_push_back(cls->constructors, &ctor);

	return 0;
}

int class_register_static_method(struct class_type *cls, struct method_type *m)
{
	if (cls == NULL || m == NULL)
	{
		return 1;
	}

	return map_insert(cls->static_methods, (map_key)method_name(m), m);
}

int class_register_method(struct class_type *cls, struct method_type *m)
{
	if (cls == NULL || m == NULL)
	{
		return 1;
	}

	return map_insert(cls->methods, (map_key)method_name(m), m);
}

int class_register_static_attribute(struct class_type *cls, struct attribute_type *attr)
{
	if (cls == NULL || attr == NULL)
	{
		return 1;
	}

	return set_insert(cls->static_attributes, (set_key)attribute_name(attr), attr);
}

int class_register_attribute(struct class_type *cls, struct attribute_type *attr)
{
	if (cls == NULL || attr == NULL)
	{
		return 1;
	}

	return set_insert(cls->attributes, (set_key)attribute_name(attr), attr);
}

struct value_type *class_static_call(struct class_type *cls, struct method_type *m, struct value_type *args[], size_t argc)
{
	if (cls != NULL && cls->interface != NULL && cls->interface->static_invoke != NULL && m != NULL)
	{
		struct value_type *v = cls->interface->static_invoke(cls, cls->impl, m, args, argc);

		if (v == NULL)
		{
			log_write("metacall", LOG_LEVEL_ERROR, "Invalid class %s invoke of static method %s", cls->name, method_name(m));

			return NULL;
		}

		return v;
	}

	return NULL;
}

struct value_type *class_static_await(struct class_type *cls, struct method_type *m, struct value_type *args[], size_t size, class_resolve_callback resolve_callback, class_reject_callback reject_callback, void *context)
{
	if (cls != NULL && cls->interface != NULL && cls->interface->static_invoke != NULL && m != NULL)
	{
		struct value_type *v = cls->interface->static_await(cls, cls->impl, m, args, size, resolve_callback, reject_callback, context);

		if (v == NULL)
		{
			log_write("metacall", LOG_LEVEL_ERROR, "Invalid class %s await of method %s", cls->name, method_name(m));

			return NULL;
		}

		return v;
	}

	return NULL;
}

void class_constructors_destroy(struct class_type *cls)
{
	size_t iterator, size = vector_size(cls->constructors);

	for (iterator = 0; iterator < size; ++iterator)
	{
		struct constructor_type *ctor = vector_at_type(cls->constructors, iterator, struct constructor_type *);

		constructor_destroy(ctor);
	}
}

void class_stats_debug(void)
{
	reflect_memory_tracker_print(class_stats, "CLASSES");
}

void class_destroy(struct class_type *cls)
{
	if (cls != NULL)
	{
		if (class_decrement_reference(cls) != 0)
		{
			log_write("metacall", LOG_LEVEL_ERROR, "Invalid reference counter in class: %s", cls->name ? cls->name : "<anonymous>");
		}

		if (threading_atomic_ref_count_load(&cls->ref) == 0)
		{
			/* TODO: Disable logs here until log is completely thread safe and async signal safe */

			/*
			if (cls->name == NULL)
			{
				log_write("metacall", LOG_LEVEL_DEBUG, "Destroy anonymous class <%p>", (void *)cls);
			}
			else
			{
				log_write("metacall", LOG_LEVEL_DEBUG, "Destroy class %s <%p>", cls->name, (void *)cls);
			}
			*/

			class_constructors_destroy(cls);

			/* Destroy attributes */
			{
				struct set_iterator_type it;

				for (set_iterator_begin(&it, cls->attributes); set_iterator_end(&it) != 0; set_iterator_next(&it))
				{
					attribute_destroy(set_iterator_value(&it));
				}

				for (set_iterator_begin(&it, cls->static_attributes); set_iterator_end(&it) != 0; set_iterator_next(&it))
				{
					attribute_destroy(set_iterator_value(&it));
				}
			}

			/* Destroy methods */
			{
				struct map_iterator_type it;

				for (map_iterator_begin(&it, cls->methods); map_iterator_end(&it) != 0; map_iterator_next(&it))
				{
					method_destroy(map_iterator_value(&it));
				}

				for (map_iterator_begin(&it, cls->static_methods); map_iterator_end(&it) != 0; map_iterator_next(&it))
				{
					method_destroy(map_iterator_value(&it));
				}
			}

			if (cls->interface != NULL && cls->interface->destroy != NULL)
			{
				cls->interface->destroy(cls, cls->impl);
			}

			if (cls->name != NULL)
			{
				free(cls->name);
			}

			if (cls->constructors != NULL)
			{
				vector_destroy(cls->constructors);
			}

			if (cls->methods != NULL)
			{
				map_destroy(cls->methods);
			}

			if (cls->static_methods != NULL)
			{
				map_destroy(cls->static_methods);
			}

			if (cls->attributes != NULL)
			{
				set_destroy(cls->attributes);
			}

			if (cls->static_attributes != NULL)
			{
				set_destroy(cls->static_attributes);
			}

			threading_atomic_ref_count_destroy(&cls->ref);

			free(cls);

			reflect_memory_tracker_deallocation(class_stats);
		}
	}
}
