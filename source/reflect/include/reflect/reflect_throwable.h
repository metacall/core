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

#ifndef REFLECT_THROWABLE_H
#define REFLECT_THROWABLE_H

#include <reflect/reflect_api.h>

#include <reflect/reflect_value.h>

#ifdef __cplusplus
extern "C" {
#endif

struct throwable_type;

REFLECT_API struct throwable_type *throwable_create(struct value_type *v);

REFLECT_API struct value_type *throwable_value(struct throwable_type *th);

REFLECT_API void throwable_destroy(struct throwable_type *th);

#ifdef __cplusplus
}
#endif

#endif /* REFLECT_THROWABLE_H */
