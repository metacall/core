/*
 *	Loader Library by Parra Studios
 *	A plugin for loading nodejs code at run-time into a process.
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

#ifndef NODE_LOADER_IMPL_H
#define NODE_LOADER_IMPL_H

#include <node_loader/node_loader_api.h>

#include <configuration/configuration.h>
#include <loader/loader_impl_interface.h>

#include <node_api.h>

#ifdef __cplusplus
extern "C" {
#endif

struct loader_impl_node_type;
struct loader_impl_node_type;

typedef napi_value (*function_resolve_trampoline)(struct loader_impl_node_type *, napi_env, function_resolve_callback, napi_value, napi_value, void *);
typedef napi_value (*function_reject_trampoline)(struct loader_impl_node_type *, napi_env, function_reject_callback, napi_value, napi_value, void *);

struct loader_impl_async_func_await_trampoline_type
{
	struct loader_impl_node_type *node_impl;
	function_resolve_trampoline resolve_trampoline;
	function_reject_trampoline reject_trampoline;
	function_resolve_callback resolve_callback;
	function_resolve_callback reject_callback;
	void *context;
};

NODE_LOADER_API loader_impl_data node_loader_impl_initialize(struct loader_impl_type *impl, struct configuration_type *config);

NODE_LOADER_API int node_loader_impl_execution_path(struct loader_impl_type *impl, const loader_path path);

NODE_LOADER_API loader_handle node_loader_impl_load_from_file(struct loader_impl_type *impl, const loader_path paths[], size_t size, struct value_type *data);

NODE_LOADER_API loader_handle node_loader_impl_load_from_memory(struct loader_impl_type *impl, const loader_name name, const char *buffer, size_t size, struct value_type *data);

NODE_LOADER_API loader_handle node_loader_impl_load_from_package(struct loader_impl_type *impl, const loader_path path, struct value_type *data);

NODE_LOADER_API int node_loader_impl_clear(struct loader_impl_type *impl, loader_handle handle);

NODE_LOADER_API int node_loader_impl_discover(struct loader_impl_type *impl, loader_handle handle, struct context_type *ctx);

NODE_LOADER_API int node_loader_impl_destroy(struct loader_impl_type *impl);

NODE_LOADER_NO_EXPORT void node_loader_impl_exception(napi_env env, napi_status status);

NODE_LOADER_NO_EXPORT void node_loader_impl_finalizer(napi_env env, napi_value v, struct value_type *data);

NODE_LOADER_NO_EXPORT napi_value node_loader_impl_promise_await(struct loader_impl_node_type *node_impl, napi_env env, const char *name, struct value_type **args, size_t size);

NODE_LOADER_NO_EXPORT struct value_type *node_loader_impl_napi_to_value(struct loader_impl_node_type *node_impl, napi_env env, napi_value recv, napi_value v);

NODE_LOADER_NO_EXPORT napi_value node_loader_impl_value_to_napi(struct loader_impl_node_type *node_impl, napi_env env, struct value_type *arg);

NODE_LOADER_NO_EXPORT void node_loader_impl_env(struct loader_impl_node_type *node_impl, napi_env env);

NODE_LOADER_NO_EXPORT void node_loader_impl_destroy_safe_impl(struct loader_impl_node_type *node_impl, napi_env env);

NODE_LOADER_NO_EXPORT int node_loader_impl_destroy_host(struct loader_impl_node_type *node_impl, napi_env env);

NODE_LOADER_NO_EXPORT void node_loader_impl_print_handles(struct loader_impl_node_type *node_impl);

NODE_LOADER_NO_EXPORT uint64_t node_loader_impl_user_async_handles_count(struct loader_impl_node_type *node_impl);

NODE_LOADER_NO_EXPORT napi_value node_loader_impl_register_bootstrap_startup(struct loader_impl_node_type *node_impl, napi_env env);

#ifdef __cplusplus
}
#endif

#endif /* NODE_LOADER_IMPL_H */
