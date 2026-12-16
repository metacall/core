/*
 *	Loader Library by Parra Studios
 *	A plugin for loading file code at run-time into a process.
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

#ifndef FILE_LOADER_IMPL_H
#define FILE_LOADER_IMPL_H

#include <file_loader/file_loader_api.h>

#include <loader/loader_impl_interface.h>

#include <configuration/configuration.h>

#ifdef __cplusplus
extern "C" {
#endif

FILE_LOADER_API loader_impl_data file_loader_impl_initialize(struct loader_impl_type *impl, struct configuration_type *config);

FILE_LOADER_API int file_loader_impl_execution_path(struct loader_impl_type *impl, const loader_path path);

FILE_LOADER_API loader_handle file_loader_impl_load_from_file(struct loader_impl_type *impl, const loader_path paths[], size_t size, struct value_type *data);

FILE_LOADER_API loader_handle file_loader_impl_load_from_memory(struct loader_impl_type *impl, const loader_name name, const char *buffer, size_t size, struct value_type *data);

FILE_LOADER_API loader_handle file_loader_impl_load_from_package(struct loader_impl_type *impl, const loader_path path, struct value_type *data);

FILE_LOADER_API int file_loader_impl_clear(struct loader_impl_type *impl, loader_handle handle);

FILE_LOADER_API int file_loader_impl_discover(struct loader_impl_type *impl, loader_handle handle, struct context_type *ctx);

FILE_LOADER_API int file_loader_impl_destroy(struct loader_impl_type *impl);

#ifdef __cplusplus
}
#endif

#endif /* FILE_LOADER_IMPL_H */
