/*
 *	Loader Library by Parra Studios
 *	A plugin for loading TypeScript code at run-time into a process.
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

#ifndef TS_LOADER_IMPL_H
#define TS_LOADER_IMPL_H

#include <ts_loader/ts_loader_api.h>

#include <loader/loader_impl_interface.h>

#include <configuration/configuration.h>

#ifdef __cplusplus
extern "C" {
#endif

TS_LOADER_API loader_impl_data ts_loader_impl_initialize(struct loader_impl_type *impl, struct configuration_type *config);

TS_LOADER_API int ts_loader_impl_execution_path(struct loader_impl_type *impl, const loader_path path);

TS_LOADER_API loader_handle ts_loader_impl_load_from_file(struct loader_impl_type *impl, const loader_path paths[], size_t size, struct value_type *data);

TS_LOADER_API loader_handle ts_loader_impl_load_from_memory(struct loader_impl_type *impl, const loader_name name, const char *buffer, size_t size, struct value_type *data);

TS_LOADER_API loader_handle ts_loader_impl_load_from_package(struct loader_impl_type *impl, const loader_path path, struct value_type *data);

TS_LOADER_API int ts_loader_impl_clear(struct loader_impl_type *impl, loader_handle handle);

TS_LOADER_API int ts_loader_impl_discover(struct loader_impl_type *impl, loader_handle handle, struct context_type *ctx);

TS_LOADER_API int ts_loader_impl_destroy(struct loader_impl_type *impl);

#ifdef __cplusplus
}
#endif

#endif /* TS_LOADER_IMPL_H */
