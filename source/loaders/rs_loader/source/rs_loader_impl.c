/*
 *	Loader Library by Parra Studios
 *	A plugin for loading rust code at run-time into a process.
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

#include <rs_loader/rs_loader_impl.h>

/* Implemented in Rust, the paths are a contiguous array of fixed size strings (loader_path) */
loader_handle rs_loader_impl_load_from_file_path(struct loader_impl_type *impl, const loader_path paths[], size_t path_size, size_t size, void *data);

loader_handle rs_loader_impl_load_from_file(struct loader_impl_type *impl, const loader_path paths[], size_t size, struct value_type *data)
{
	return rs_loader_impl_load_from_file_path(impl, paths, LOADER_PATH_SIZE, size, data);
}
