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

#ifndef METACALL_DECL_H
#define METACALL_DECL_H

/* -- Type Definitions -- */

typedef struct value_type metacall_value_t;

typedef struct type_type metacall_type_t;

typedef struct function_type metacall_function_t;

typedef struct class_type metacall_class_t;

typedef struct object_type metacall_object_t;

typedef struct future_type metacall_future_t;

typedef struct exception_type metacall_exception_t;

typedef struct throwable_type metacall_throwable_t;

typedef struct template_type metacall_template_t;

typedef struct loader_impl_type metacall_loader_t;

typedef struct loader_handle_impl_type metacall_handle_t;

#endif /* METACALL_DECL_H */
