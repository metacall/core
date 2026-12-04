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

#ifndef REFLECT_OBJECT_H
#define REFLECT_OBJECT_H

#include <adt/adt_vector.h>

#include <reflect/reflect_accessor.h>
#include <reflect/reflect_attribute.h>
#include <reflect/reflect_class_decl.h>
#include <reflect/reflect_method.h>
#include <reflect/reflect_value.h>

#ifdef __cplusplus
extern "C" {
#endif

struct object_type;

typedef void *object_impl;

typedef struct value_type *(*object_resolve_callback)(struct value_type *, void *);

typedef struct value_type *(*object_reject_callback)(struct value_type *, void *);

typedef int (*object_impl_interface_create)(struct object_type *, object_impl);

typedef struct value_type *(*object_impl_interface_get)(struct object_type *, object_impl, struct accessor_type *);

typedef int (*object_impl_interface_set)(struct object_type *, object_impl, struct accessor_type *, struct value_type *);

typedef struct value_type *(*object_impl_interface_method_invoke)(struct object_type *, object_impl, struct method_type *, struct value_type *[], size_t);

typedef struct value_type *(*object_impl_interface_method_await)(struct object_type *, object_impl, struct method_type *, struct value_type *[], size_t, object_resolve_callback, object_reject_callback, void *);

typedef int (*object_impl_interface_destructor)(struct object_type *, object_impl);

typedef void (*object_impl_interface_destroy)(struct object_type *, object_impl);

struct object_interface_type
{
	object_impl_interface_create create;
	object_impl_interface_get get;
	object_impl_interface_set set;
	object_impl_interface_method_invoke method_invoke;
	object_impl_interface_method_await method_await;
	object_impl_interface_destructor destructor;
	object_impl_interface_destroy destroy;
};

typedef struct object_interface_type *(*object_impl_interface_singleton)(void);

REFLECT_API struct object_type *object_create(const char *name, enum accessor_type_id accessor, object_impl impl, object_impl_interface_singleton singleton, struct class_type *cls);

REFLECT_API int object_increment_reference(struct object_type *obj);

REFLECT_API int object_decrement_reference(struct object_type *obj);

REFLECT_API object_impl object_impl_get(struct object_type *obj);

REFLECT_API struct object_interface_type *object_interface_get(struct object_type *obj);

REFLECT_API struct class_type *object_class_get(struct object_type *obj);

REFLECT_API int object_set(struct object_type *obj, const char *key, struct value_type *v);

REFLECT_API struct value_type *object_get(struct object_type *obj, const char *key);

REFLECT_API struct value_type *object_call(struct object_type *obj, struct method_type *m, struct value_type *args[], size_t size);

REFLECT_API struct value_type *object_await(struct object_type *obj, struct method_type *m, struct value_type *args[], size_t size, object_resolve_callback resolve_callback, object_reject_callback reject_callback, void *context);

REFLECT_API struct vector_type *object_methods(struct object_type *obj, const char *key);

REFLECT_API struct method_type *object_method(struct object_type *obj, const char *key, type_id ret, type_id args[], size_t size);

REFLECT_API const char *object_name(struct object_type *obj);

REFLECT_API struct value_type *object_metadata(struct object_type *obj);

REFLECT_API int object_delete(struct object_type *obj);

REFLECT_API void object_stats_debug(void);

REFLECT_API void object_destroy(struct object_type *obj);

#ifdef __cplusplus
}
#endif

#endif /* REFLECT_OBJECT_H */
