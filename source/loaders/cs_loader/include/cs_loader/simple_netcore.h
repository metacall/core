/*
 *	Loader Library by Parra Studios
 *	A plugin for loading net code at run-time into a process.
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

#ifndef _SIMPLE_NETCORE_H_
#define _SIMPLE_NETCORE_H_
#ifdef __cplusplus
extern "C" {
#endif

#include <cs_loader/defs.h>
#include <stdlib.h>

#define MAX_FILES 0xFF

struct netcore_handle_type;
struct netcore_handle_type;

typedef char source_file[512];

struct netcore_handle_type *simple_netcore_create(char *dotnet_root, char *dotnet_loader_assembly_path);

struct reflect_function_type *simple_netcore_get_functions(struct netcore_handle_type *handle, int *count);

int simple_netcore_load_script_from_files(struct netcore_handle_type *handle, const char *files[MAX_FILES], size_t size);

int simple_netcore_execution_path(struct netcore_handle_type *handle, const char *path);

int simple_netcore_load_script_from_assembly(struct netcore_handle_type *handle, const char *file);

int simple_netcore_load_script_from_memory(struct netcore_handle_type *handle, const char *buffer, size_t size);

struct execution_result_type *simple_netcore_invoke(struct netcore_handle_type *handle, const char *func);

void simple_netcore_destroy(struct netcore_handle_type *handle);

struct execution_result_type *simple_netcore_invoke_with_params(struct netcore_handle_type *handle, const char *func, struct parameters_type *params);

void simple_netcore_destroy_execution_result(struct netcore_handle_type *handle, struct execution_result_type *er);

#ifdef __cplusplus
}
#endif
#endif
