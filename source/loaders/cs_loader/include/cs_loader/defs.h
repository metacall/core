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

#ifndef _DEFS_H_
#define _DEFS_H_

#ifndef MAX_LONGPATH
	#define MAX_LONGPATH 255
#endif
#include <stdlib.h>
struct parameters_type
{
	short type;
	void *ptr;
};

struct execution_result_type
{
	short type;
	char failed;
	void *ptr;
};

struct reflect_param_type
{
	short type;
	char name[100];
};

struct reflect_function_type
{
	short return_type;
	int param_count;
	char name[100];
	struct reflect_param_type pars[10];
};

typedef char(execution_path_w)(const wchar_t *source);
typedef char(execution_path_c)(const char *source);

typedef char(load_from_source_w)(const wchar_t *source);
typedef char(load_from_source_c)(const char *source);

typedef char(load_from_files_w)(const wchar_t **source, size_t size);
typedef char(load_from_files_c)(const char **source, size_t size);

typedef char(load_from_assembly_w)(const wchar_t *source);
typedef char(load_from_assembly_c)(const char *source);

typedef void(corefunction_destroy_execution_result)(struct execution_result_type *er);
typedef struct execution_result_type *(execute_function_c)(const char *function);
typedef struct execution_result_type *(execute_function_w)(const wchar_t *function);
typedef struct execution_result_type *(execute_function_with_params_w)(const wchar_t *function, struct parameters_type *);
typedef struct execution_result_type *(execute_function_with_params_c)(const char *function, struct parameters_type *);
typedef void(get_loaded_functions)(int *, struct reflect_function_type *);

typedef void(destroy_clr)(void);

#if defined(__linux) || defined(linux) || defined(__APPLE__) || defined(__MACH__)
	/* On Linux and macOS, CoreCLR uses narrow char APIs (const char *).
	* Only Windows uses wide char (wchar_t) for its CLR host API. */
	#define W(str) str
typedef char CHARSTRING;
#else
	#define W(str) L##str
typedef wchar_t CHARSTRING;
#endif

#endif
