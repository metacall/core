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

#include <adt/adt_set.h>

#include <reflect/reflect_class.h>
#include <reflect/reflect_object.h>
#include <reflect/reflect_value_type.h>

#include <reflect/reflect_accessor.h>

#include <reflect/reflect_memory_tracker.h>

#include <threading/threading_atomic_ref_count.h>

#include <log/log.h>

#include <stdlib.h>
#include <string.h>

struct object_type
{
	char *name;
	enum accessor_type_id accessor;
	object_impl impl;
	struct object_interface_type *interface;
	struct threading_atomic_ref_count_type ref;
	struct class_type *cls;
};

reflect_memory_tracker(object_stats);

static struct value_type *object_metadata_name(struct object_type *obj);

struct object_type *object_create(const char *name, enum accessor_type_id accessor, object_impl impl, object_impl_interface_singleton singleton, struct class_type *cls)
{
	struct object_type *obj = malloc(sizeof(struct object_type));

	if (obj == NULL)
	{
		return NULL;
	}

	if (name != NULL)
	{
		size_t obj_name_size = strlen(name) + 1;

		obj->name = malloc(sizeof(char) * obj_name_size);

		if (obj->name == NULL)
		{
			log_write("metacall", LOG_LEVEL_ERROR, "Invalid object name allocation <%s>", name);

			goto name_error;
		}

		memcpy(obj->name, name, obj_name_size);
	}
	else
	{
		obj->name = NULL;
	}

	threading_atomic_ref_count_initialize(&obj->ref);

	obj->impl = impl;
	obj->accessor = accessor;
	obj->interface = singleton ? singleton() : NULL;
	obj->cls = cls;

	if (obj->interface != NULL && obj->interface->create != NULL)
	{
		if (obj->interface->create(obj, impl) != 0)
		{
			log_write("metacall", LOG_LEVEL_ERROR, "Invalid object (%s) create callback <%p>", obj->name, obj->interface->create);

			goto interface_create_error;
		}
	}

	/* The object keeps its class alive, it is released in object_destroy */
	if (cls != NULL && class_increment_reference(cls) != 0)
	{
		log_write("metacall", LOG_LEVEL_ERROR, "Invalid class reference counter in object: %s", obj->name ? obj->name : "<anonymous>");
	}

	reflect_memory_tracker_allocation(object_stats);

	return obj;

interface_create_error:
	if (obj->name != NULL)
	{
		free(obj->name);
	}
name_error:
	free(obj);

	return NULL;
}

int object_increment_reference(struct object_type *obj)
{
	if (obj == NULL)
	{
		return 1;
	}

	if (threading_atomic_ref_count_increment(&obj->ref) == 1)
	{
		return 1;
	}

	reflect_memory_tracker_increment(object_stats);

	return 0;
}

int object_decrement_reference(struct object_type *obj)
{
	if (obj == NULL)
	{
		return 1;
	}

	if (threading_atomic_ref_count_decrement(&obj->ref) == 1)
	{
		return 1;
	}

	reflect_memory_tracker_decrement(object_stats);

	return 0;
}

object_impl object_impl_get(struct object_type *obj)
{
	return obj->impl;
}

struct object_interface_type *object_interface_get(struct object_type *obj)
{
	if (obj != NULL)
	{
		return obj->interface;
	}

	return NULL;
}

struct class_type *object_class_get(struct object_type *obj)
{
	if (obj != NULL)
	{
		return obj->cls;
	}

	return NULL;
}

struct vector_type *object_methods(struct object_type *obj, const char *key)
{
	if (obj == NULL || key == NULL)
	{
		return NULL;
	}

	return class_methods(obj->cls, key);
}

struct method_type *object_method(struct object_type *obj, const char *key, type_id ret, type_id args[], size_t size)
{
	if (obj == NULL || key == NULL)
	{
		return NULL;
	}

	return class_method(obj->cls, key, ret, args, size);
}

const char *object_name(struct object_type *obj)
{
	if (obj != NULL)
	{
		return obj->name;
	}

	return NULL;
}

struct value_type *object_metadata_name(struct object_type *obj)
{
	static const char object_str[] = "name";

	struct value_type *name = value_create_array(NULL, 2);

	struct value_type **name_array;

	if (name == NULL)
	{
		return NULL;
	}

	name_array = value_to_array(name);

	name_array[0] = value_create_string(object_str, sizeof(object_str) - 1);

	if (name_array[0] == NULL)
	{
		value_type_destroy(name);

		return NULL;
	}

	name_array[1] = value_create_string(obj->name, strlen(obj->name));

	if (name_array[1] == NULL)
	{
		value_type_destroy(name);

		return NULL;
	}

	return name;
}

struct value_type *object_metadata(struct object_type *obj)
{
	struct value_type *name, *f;

	struct value_type **f_map;

	/* Create object name array */
	name = object_metadata_name(obj);

	if (name == NULL)
	{
		return NULL;
	}

	/* Create object map (name) */
	f = value_create_map(NULL, 1);

	if (f == NULL)
	{
		value_type_destroy(name);

		return NULL;
	}

	f_map = value_to_map(f);

	f_map[0] = name;

	return f;
}

struct value_type *object_get(struct object_type *obj, const char *key)
{
	if (obj != NULL && obj->interface != NULL && obj->interface->get != NULL)
	{
		struct accessor_type accessor;
		struct attribute_type *attr = class_attribute(obj->cls, key);

		if (attr == NULL)
		{
			switch (obj->accessor)
			{
				case ACCESSOR_TYPE_STATIC: {
					log_write("metacall", LOG_LEVEL_ERROR, "Attribute %s in object %s is not defined", key, obj->name);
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

		struct value_type *v = obj->interface->get(obj, obj->impl, &accessor);

		if (v == NULL)
		{
			log_write("metacall", LOG_LEVEL_ERROR, "Invalid object %s get of attribute %s", obj->name, key);
		}

		return v;
	}

	return NULL;
}

int object_set(struct object_type *obj, const char *key, struct value_type *v)
{
	if (obj != NULL && obj->interface != NULL && obj->interface->set != NULL)
	{
		struct accessor_type accessor;
		struct attribute_type *attr = class_attribute(obj->cls, key);

		if (attr == NULL)
		{
			switch (obj->accessor)
			{
				case ACCESSOR_TYPE_STATIC: {
					log_write("metacall", LOG_LEVEL_ERROR, "Attribute %s in object %s is not defined", key, obj->name);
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

		if (obj->interface->set(obj, obj->impl, &accessor, v) != 0)
		{
			log_write("metacall", LOG_LEVEL_ERROR, "Invalid class %s set of static attribute %s", obj->name, key);
			return 2;
		}

		return 0;
	}

	return 1;
}

struct value_type *object_call(struct object_type *obj, struct method_type *m, struct value_type *args[], size_t argc)
{
	if (obj != NULL && obj->interface != NULL && obj->interface->method_invoke != NULL)
	{
		struct value_type *v = obj->interface->method_invoke(obj, obj->impl, m, args, argc);

		if (v == NULL)
		{
			log_write("metacall", LOG_LEVEL_ERROR, "Invalid object %s invoke of method %s", obj->name, method_name(m));
			return NULL;
		}

		return v;
	}

	return NULL;
}

struct value_type *object_await(struct object_type *obj, struct method_type *m, struct value_type *args[], size_t size, object_resolve_callback resolve_callback, object_reject_callback reject_callback, void *context)
{
	if (obj != NULL && obj->interface != NULL && obj->interface->method_await != NULL)
	{
		struct value_type *v = obj->interface->method_await(obj, obj->impl, m, args, size, resolve_callback, reject_callback, context);

		if (v == NULL)
		{
			log_write("metacall", LOG_LEVEL_ERROR, "Invalid object %s await of method %s", obj->name, method_name(m));

			return NULL;
		}

		return v;
	}

	return NULL;
}

int object_delete(struct object_type *obj)
{
	if (obj != NULL && obj->interface != NULL && obj->interface->destructor != NULL)
	{
		int result = obj->interface->destructor(obj, obj->impl);

		if (result != 0)
		{
			log_write("metacall", LOG_LEVEL_ERROR, "Invalid object destructor %d: %d", obj->name, result);
		}

		return result;
	}

	return 1;
}

void object_stats_debug(void)
{
	reflect_memory_tracker_print(object_stats, "OBJECTS");
}

void object_destroy(struct object_type *obj)
{
	if (obj != NULL)
	{
		if (object_decrement_reference(obj) != 0)
		{
			log_write("metacall", LOG_LEVEL_ERROR, "Invalid reference counter in object: %s", obj->name ? obj->name : "<anonymous>");
		}

		if (threading_atomic_ref_count_load(&obj->ref) == 0)
		{
			/* TODO: Disable logs here until log is completely thread safe and async signal safe */

			/*
			if (obj->name == NULL)
			{
				log_write("metacall", LOG_LEVEL_DEBUG, "Destroy anonymous object <%p>", (void *)obj);
			}
			else
			{
				log_write("metacall", LOG_LEVEL_DEBUG, "Destroy object %s <%p>", obj->name, (void *)obj);
			}
			*/

			if (obj->interface != NULL && obj->interface->destroy != NULL)
			{
				obj->interface->destroy(obj, obj->impl);
			}

			/* Release the class after the object implementation, it may need the class during its destruction */
			if (obj->cls != NULL)
			{
				class_destroy(obj->cls);
			}

			if (obj->name != NULL)
			{
				free(obj->name);
			}

			threading_atomic_ref_count_destroy(&obj->ref);

			free(obj);

			reflect_memory_tracker_deallocation(object_stats);
		}
	}
}
