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

#ifndef REFLECT_TEMPLATE_H
#define REFLECT_TEMPLATE_H

#include <reflect/reflect_api.h>

#include <reflect/reflect_class.h>
#include <reflect/reflect_function.h>
#include <reflect/reflect_type.h>

#ifdef __cplusplus
extern "C" {
#endif

struct template_type;

typedef void *template_impl;

/* The argument is a value of any type:
 *   1) a type (TYPE_TYPE),
 *   2) a class (TYPE_CLASS),
 *   3) a template (TYPE_TEMPLATE),
 *   4) or a constant (TYPE_INT, TYPE_STRING...)
 */
struct template_argument_type
{
	const char *name;
	struct value_type *v;
};

typedef int (*template_impl_interface_create)(struct template_type *, template_impl);

/* Returns a value of the type of the template (function, class...), which
holds the reference to the instance, the template owns the value afterwards */
typedef struct value_type *(*template_impl_interface_instantiate)(struct template_type *, template_impl, struct template_argument_type[], size_t);

typedef void (*template_impl_interface_destroy)(struct template_type *, template_impl);

struct template_interface_type
{
	template_impl_interface_create create;
	template_impl_interface_instantiate instantiate;
	template_impl_interface_destroy destroy;
};

typedef struct template_interface_type *(*template_impl_interface_singleton)(void);

REFLECT_API struct template_type *template_create(const char *name, type_id kind, template_impl impl, template_impl_interface_singleton singleton);

REFLECT_API int template_increment_reference(struct template_type *tpl);

REFLECT_API int template_decrement_reference(struct template_type *tpl);

REFLECT_API const char *template_name(struct template_type *tpl);

REFLECT_API type_id template_type(struct template_type *tpl);

REFLECT_API int template_add_parameter(struct template_type *tpl, const char *parameter);

REFLECT_API size_t template_parameter_count(struct template_type *tpl);

REFLECT_API const char *template_parameter(struct template_type *tpl, size_t index);

/**
 *  @brief
 *    Instantiate the template @tpl with the arguments @args,
 *    the instantiations are cached in the template, so instantiating
 *    it again with the same arguments returns the same value
 *
 *  @param[in] tpl
 *    Pointer to the template
 *
 *  @param[in] args
 *    Array of arguments, one per parameter, in the same order, they are
 *    borrowed, the template keeps a copy of the values of each instance
 *
 *  @param[in] size
 *    Number of arguments
 *
 *  @return
 *    Value of the type of the template (template_type), owned by the
 *    template (it holds a reference until the template is destroyed),
 *    or NULL on error
 */
REFLECT_API struct value_type *template_instantiate(struct template_type *tpl, struct template_argument_type args[], size_t size);

/**
 *  @brief
 *    Print debug statistics about template allocations and usage
 *
 *  @note
 *    Only produces output when the memory tracker is enabled
 *    (OPTION_MEMORY_TRACKER=ON at build time)
 */
REFLECT_API void template_stats_debug(void);

REFLECT_API void template_destroy(struct template_type *tpl);

#ifdef __cplusplus
}
#endif

#endif
