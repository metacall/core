/*
 *	File System Library by Parra Studios
 *	A cross-platform library for managing file system, paths and files.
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

#ifndef FILESYSTEM_DIRECTORY_DESCRIPTOR_H
#define FILESYSTEM_DIRECTORY_DESCRIPTOR_H

/* -- Headers -- */

#include <filesystem/filesystem_api.h>

#include <adt/adt_vector.h>

#ifdef __cplusplus
extern "C" {
#endif

/* -- Definitions -- */

#define DIRECTORY_DESCRIPTOR_PATH_SIZE 0x0200

/* -- Forward Declarations -- */

struct directory_descriptor_type;

/* -- Methods -- */

/**
*  @brief
*    Create a directory descriptor from specified path
*
*  @param[in] parent
*    Parent directory if any
*
*  @param[in] path
*    The path of the directory
*
*  @return
*    A pointer to the directory descriptor if success, null pointer otherwhise
*/
FILESYSTEM_API struct directory_descriptor_type *directory_descriptor_create(struct directory_descriptor_type *parent, const char *path);

/**
*  @brief
*    Get the parent directory
*
*  @param[in] d
*    Directory descriptor pointer
*
*  @return
*    A pointer to the parent directory descriptor
*/
FILESYSTEM_API struct directory_descriptor_type *directory_descriptor_parent(struct directory_descriptor_type *d);

/**
*  @brief
*    Get the path where directory points
*
*  @param[in] d
*    Directory descriptor pointer
*
*  @return
*    A constant string pointer to the path of @d
*/
FILESYSTEM_API const char *directory_descriptor_path(struct directory_descriptor_type *d);

/**
*  @brief
*    Get the files contained in a directory
*
*  @param[in] d
*    Directory descriptor pointer
*
*  @return
*    A vector of files contained in directory
*/
FILESYSTEM_API struct vector_type *directory_descriptor_files(struct directory_descriptor_type *d);

/**
*  @brief
*    Destroy a directory from memory
*
*  @param[in] d
*    Directory descriptor pointer
*/
FILESYSTEM_API void directory_descriptor_destroy(struct directory_descriptor_type *d);

#ifdef __cplusplus
}
#endif

#endif /* FILESYSTEM_DIRECTORY_DESCRIPTOR_H */
