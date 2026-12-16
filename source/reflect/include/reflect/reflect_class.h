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

#ifndef REFLECT_CLASS_H
#define REFLECT_CLASS_H

#include <adt/adt_map.h>
#include <adt/adt_set.h>
#include <adt/adt_vector.h>

#include <reflect/reflect_accessor.h>
#include <reflect/reflect_attribute.h>
#include <reflect/reflect_class_decl.h>
#include <reflect/reflect_class_visibility.h>
#include <reflect/reflect_constructor.h>
#include <reflect/reflect_method.h>
#include <reflect/reflect_object.h>
#include <reflect/reflect_signature.h>
#include <reflect/reflect_value.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct value_type *(*class_resolve_callback)(struct value_type *, void *);

typedef struct value_type *(*class_reject_callback)(struct value_type *, void *);

typedef int (*class_impl_interface_create)(struct class_type *, class_impl);

typedef struct object_type *(*class_impl_interface_constructor)(struct class_type *, class_impl, const char *, struct constructor_type *, struct value_type *[], size_t);

typedef struct value_type *(*class_impl_interface_static_get)(struct class_type *, class_impl, struct accessor_type *);

typedef int (*class_impl_interface_static_set)(struct class_type *, class_impl, struct accessor_type *, struct value_type *);

typedef struct value_type *(*class_impl_interface_static_invoke)(struct class_type *, class_impl, struct method_type *, struct value_type *[], size_t);

typedef struct value_type *(*class_impl_interface_static_await)(struct class_type *, class_impl, struct method_type *, struct value_type *[], size_t, class_resolve_callback, class_reject_callback, void *);

typedef void (*class_impl_interface_destroy)(struct class_type *, class_impl);

struct class_interface_type
{
	class_impl_interface_create create;
	class_impl_interface_constructor constructor;
	class_impl_interface_static_get static_get;
	class_impl_interface_static_set static_set;
	class_impl_interface_static_invoke static_invoke;
	class_impl_interface_static_await static_await;
	class_impl_interface_destroy destroy;
};

typedef struct class_interface_type *(*class_impl_interface_singleton)(void);

REFLECT_API struct class_type *class_create(const char *name, enum accessor_type_id accessor, class_impl impl, class_impl_interface_singleton singleton);

REFLECT_API int class_increment_reference(struct class_type *cls);

REFLECT_API int class_decrement_reference(struct class_type *cls);

REFLECT_API class_impl class_impl_get(struct class_type *cls);

REFLECT_API struct class_interface_type *class_interface_get(struct class_type *cls);

REFLECT_API void class_attributes_begin(struct class_type *cls, struct set_iterator_type *it);

REFLECT_API void class_static_attributes_begin(struct class_type *cls, struct set_iterator_type *it);

REFLECT_API void class_methods_begin(struct class_type *cls, struct map_iterator_type *it);

REFLECT_API void class_static_methods_begin(struct class_type *cls, struct map_iterator_type *it);

REFLECT_API struct object_type *class_new(struct class_type *cls, const char *name, struct constructor_type *ctor, struct value_type *args[], size_t argc);

REFLECT_API struct value_type *class_static_get(struct class_type *cls, const char *key);

REFLECT_API int class_static_set(struct class_type *cls, const char *key, struct value_type *v);

REFLECT_API struct vector_type *class_constructors(struct class_type *cls);

REFLECT_API struct constructor_type *class_default_constructor(struct class_type *cls);

REFLECT_API struct constructor_type *class_constructor(struct class_type *cls, type_id args[], size_t size);

REFLECT_API struct vector_type *class_static_methods(struct class_type *cls, const char *key);

REFLECT_API struct vector_type *class_methods(struct class_type *cls, const char *key);

REFLECT_API struct method_type *class_static_method(struct class_type *cls, const char *key, type_id ret, type_id args[], size_t size);

REFLECT_API struct method_type *class_method(struct class_type *cls, const char *key, type_id ret, type_id args[], size_t size);

REFLECT_API struct attribute_type *class_static_attribute(struct class_type *cls, const char *key);

REFLECT_API struct attribute_type *class_attribute(struct class_type *cls, const char *key);

REFLECT_API int class_register_constructor(struct class_type *cls, struct constructor_type *ctor);

REFLECT_API int class_register_static_method(struct class_type *cls, struct method_type *m);

REFLECT_API int class_register_method(struct class_type *cls, struct method_type *m);

REFLECT_API int class_register_static_attribute(struct class_type *cls, struct attribute_type *attr);

REFLECT_API int class_register_attribute(struct class_type *cls, struct attribute_type *attr);

REFLECT_API struct value_type *class_static_call(struct class_type *cls, struct method_type *m, struct value_type *args[], size_t size);

REFLECT_API struct value_type *class_static_await(struct class_type *cls, struct method_type *m, struct value_type *args[], size_t size, class_resolve_callback resolve_callback, class_reject_callback reject_callback, void *context);

REFLECT_API const char *class_name(struct class_type *cls);

REFLECT_API struct value_type *class_metadata(struct class_type *cls);

REFLECT_API void class_stats_debug(void);

REFLECT_API void class_destroy(struct class_type *cls);

#ifdef __cplusplus
}
#endif

#endif /* REFLECT_CLASS_H */
