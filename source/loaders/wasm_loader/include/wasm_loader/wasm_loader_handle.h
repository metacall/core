/*
 *	Loader Library by Parra Studios
 *	A plugin for loading WebAssembly code at run-time into a process.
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

#ifndef WASM_LOADER_HANDLE_H
#define WASM_LOADER_HANDLE_H

#include <loader/loader.h>

#include <wasm_loader/wasm_loader_api.h>

#include <adt/adt_vector.h>

#if defined(WASMTIME) && defined(_WIN32) && defined(_MSC_VER)
	#define WASM_API_EXTERN
#endif
#include <wasm.h>

#ifdef __cplusplus
extern "C" {
#endif

struct loader_impl_wasm_handle_type;

WASM_LOADER_API struct loader_impl_wasm_handle_type *wasm_loader_handle_create(size_t num_modules);
WASM_LOADER_API void wasm_loader_handle_destroy(struct loader_impl_wasm_handle_type *handle);
WASM_LOADER_API int wasm_loader_handle_add_module(struct loader_impl_wasm_handle_type *handle, const loader_name name, wasm_store_t *store, const wasm_byte_vec_t *binary);
WASM_LOADER_API int wasm_loader_handle_discover(struct loader_impl_type *impl, struct loader_impl_wasm_handle_type *handle, struct scope_type *scp);

#ifdef __cplusplus
}
#endif

#endif /* WASM_LOADER_HANDLE_H */
