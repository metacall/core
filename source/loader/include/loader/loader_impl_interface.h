/*
 *	Loader Library by Parra Studios
 *	A library for loading executable code at run-time into a process.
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

#ifndef LOADER_IMPL_INTERFACE_H
#define LOADER_IMPL_INTERFACE_H

#include <loader/loader_api.h>

#include <loader/loader_handle.h>
#include <loader/loader_impl_data.h>
#include <loader/loader_naming.h>

#include <reflect/reflect_context.h>

#include <configuration/configuration.h>

#ifdef __cplusplus
extern "C" {
#endif

struct loader_impl_type;

struct loader_handle_impl_type;

typedef loader_impl_data (*loader_impl_interface_initialize)(struct loader_impl_type *, struct configuration_type *);

typedef int (*loader_impl_interface_execution_path)(struct loader_impl_type *, const loader_path);

typedef loader_handle (*loader_impl_interface_load_from_file)(struct loader_impl_type *, const loader_path[], size_t, struct value_type *);

typedef loader_handle (*loader_impl_interface_load_from_memory)(struct loader_impl_type *, const loader_name, const char *, size_t, struct value_type *);

typedef loader_handle (*loader_impl_interface_load_from_package)(struct loader_impl_type *, const loader_path, struct value_type *);

typedef int (*loader_impl_interface_clear)(struct loader_impl_type *, loader_handle);

typedef int (*loader_impl_interface_discover)(struct loader_impl_type *, loader_handle, struct context_type *);

typedef int (*loader_impl_interface_destroy)(struct loader_impl_type *);

struct loader_impl_interface_type
{
	loader_impl_interface_initialize initialize;
	loader_impl_interface_execution_path execution_path;
	loader_impl_interface_load_from_file load_from_file;
	loader_impl_interface_load_from_memory load_from_memory;
	loader_impl_interface_load_from_package load_from_package;
	loader_impl_interface_clear clear;
	loader_impl_interface_discover discover;
	loader_impl_interface_destroy destroy;
};

typedef struct loader_impl_interface_type *(*loader_impl_interface_singleton)(void);

#ifdef __cplusplus
}
#endif

#endif /* LOADER_IMPL_INTERFACE_H */
