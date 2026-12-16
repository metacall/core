/*
 *	File System Library by Parra Studios
 *	Copyright (C) 2016 - 2026 Vicente Eduardo Ferrer Garcia <vic798@gmail.com>
 *
 *	A cross-platform library for managing file system, paths and files.
 *
 */

/* -- Headers -- */

#include <metacall/metacall_version.h>

#include <filesystem/filesystem.h>

#include <adt/adt_trie.h>

#include <log/log.h>

#include <stdlib.h>

/* -- Member Data -- */

struct filesystem_type
{
	enum filesystem_flags_id flags; /**< File system configuration flags */
	const char *root;				/**< Root path where file system will be mounted */
	struct trie_type *storage;		/**< Trie containing whole file system directories and files */
};

/* -- Methods -- */

struct filesystem_type *filesystem_create(const char *root, enum filesystem_flags_id flags)
{
	if (root != NULL)
	{
		struct filesystem_type *fs = malloc(sizeof(struct filesystem_type));

		if (fs == NULL)
		{
			log_write("metacall", LOG_LEVEL_ERROR, "File system invalid allocation");

			return NULL;
		}

		fs->storage = trie_create(&hash_callback_str, &comparable_callback_str);

		if (fs->storage == NULL)
		{
			log_write("metacall", LOG_LEVEL_ERROR, "File system invalid storage allocation");

			free(fs);

			return NULL;
		}

		fs->root = root;

		fs->flags = flags;

		return fs;
	}

	return NULL;
}

int filesystem_add_file(struct filesystem_type *fs, const char *file_path)
{
	(void)fs;
	(void)file_path;

	return 1;
}

int filesystem_add_directory(struct filesystem_type *fs, const char *directory_path)
{
	(void)fs;
	(void)directory_path;

	return 1;
}

int filesystem_remove_file(struct filesystem_type *fs, const char *file_path)
{
	(void)fs;
	(void)file_path;

	return 1;
}

int filesystem_remove_directory(struct filesystem_type *fs, const char *directory_path)
{
	(void)fs;
	(void)directory_path;

	return 1;
}

int filesystem_list_files(struct filesystem_type *fs, struct vector_type *files)
{
	(void)fs;
	(void)files;

	return 1;
}

int filesystem_list_files_by_extension(struct filesystem_type *fs, struct set_type *files)
{
	(void)fs;
	(void)files;

	return 1;
}

int filesystem_list_directories(struct filesystem_type *fs, struct vector_type *directories)
{
	(void)fs;
	(void)directories;

	return 1;
}

int filesystem_cannonical_path_from_file(struct filesystem_type *fs, struct file_type *f, struct vector_type *path)
{
	(void)fs;
	(void)f;
	(void)path;

	return 1;
}

int filesystem_cannonical_path_from_directory(struct filesystem_type *fs, struct directory_type *d, struct vector_type *path)
{
	(void)fs;
	(void)d;
	(void)path;

	return 1;
}

void filesystem_destroy(struct filesystem_type *fs)
{
	if (fs != NULL)
	{
		if (fs->storage != NULL)
		{
			trie_destroy(fs->storage);
		}

		free(fs);
	}
}

const char *filesystem_print_info(void)
{
	static const char filesystem_info[] =
		"File System Library " METACALL_VERSION "\n"
		"Copyright (C) 2016 - 2026 Vicente Eduardo Ferrer Garcia <vic798@gmail.com>\n"

#ifdef FILESYSTEM_STATIC_DEFINE
		"Compiled as static library type"
#else
		"Compiled as shared library type"
#endif

		"\n";

	return filesystem_info;
}
