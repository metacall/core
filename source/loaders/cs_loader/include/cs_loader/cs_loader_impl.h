/*
 *	Loader Library by Parra Studios
 *	Copyright (C) 2016 Vicente Eduardo Ferrer Garcia <vic798@gmail.com>
 *
 *	A plugin for loading net code at run-time into a process.
 *
 */

#ifndef CS_LOADER_IMPL_H
#define CS_LOADER_IMPL_H

#include <cs_loader/cs_loader_api.h>

#include <loader/loader_impl_interface.h>

#include <configuration/configuration.h>

#include <string.h>

#ifdef __cplusplus
extern "C" {
#endif

CS_LOADER_API loader_impl_data cs_loader_impl_initialize(struct loader_impl_type *impl, struct configuration_type *config);

CS_LOADER_API int cs_loader_impl_execution_path(struct loader_impl_type *impl, const loader_path path);

CS_LOADER_API loader_handle cs_loader_impl_load_from_file(struct loader_impl_type *impl, const loader_path paths[], size_t size, struct value_type *data);

CS_LOADER_API loader_handle cs_loader_impl_load_from_package(struct loader_impl_type *impl, const loader_path path, struct value_type *data);

CS_LOADER_API loader_handle cs_loader_impl_load_from_memory(struct loader_impl_type *impl, const loader_name name, const char *buffer, size_t size, struct value_type *data);

CS_LOADER_API int cs_loader_impl_clear(struct loader_impl_type *impl, loader_handle handle);

CS_LOADER_API int cs_loader_impl_discover(struct loader_impl_type *impl, loader_handle handle, struct context_type *ctx);

CS_LOADER_API int cs_loader_impl_destroy(struct loader_impl_type *impl);

#ifdef __cplusplus
}
#endif

#endif /* CS_LOADER_IMPL_H */
