/*
 *	Loader Library by Parra Studios
 *	A plugin for loading LLVM code at run-time into a process.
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

#include <llvm_loader/llvm_loader_impl.h>

#include <loader/loader.h>
#include <loader/loader_impl.h>

#include <portability/portability_path.h>

#include <reflect/reflect_context.h>
#include <reflect/reflect_function.h>
#include <reflect/reflect_scope.h>
#include <reflect/reflect_type.h>

#include <log/log.h>

/* Disable warnings from LLVM */
#if defined(_MSC_VER)
	#pragma warning(push)
// TODO
#elif defined(__clang__)
	#pragma clang diagnostic push
	#pragma clang diagnostic ignored "-Wunused-parameter"
	#pragma clang diagnostic ignored "-Wredundant-decls"
#elif defined(__GNUC__)
	#pragma GCC diagnostic push
	#pragma GCC diagnostic ignored "-Wunused-parameter"
	#pragma GCC diagnostic ignored "-Wredundant-decls"
#endif

// LLVM
#include <llvm/ExecutionEngine/ExecutionEngine.h>
#include <llvm/ExecutionEngine/GenericValue.h>
#include <llvm/ExecutionEngine/Orc/CompileUtils.h>
#include <llvm/ExecutionEngine/SectionMemoryManager.h>
#include <llvm/IR/IRBuilder.h>
#include <llvm/IR/LLVMContext.h>
#include <llvm/IR/Module.h>
#include <llvm/IR/Verifier.h>
#include <llvm/IRReader/IRReader.h>
#include <llvm/Support/SourceMgr.h>
#include <llvm/Support/TargetSelect.h>

// Optimizations
#include <llvm/Analysis/BasicAliasAnalysis.h>
#include <llvm/Transforms/Scalar.h>

/* Disable warnings from LLVM */
#if defined(_MSC_VER)
	#pragma warning(pop)
#elif defined(__clang__)
	#pragma clang diagnostic pop
#elif defined(__GNUC__)
	#pragma GCC diagnostic pop
#endif

struct loader_impl_llvm_function_type
{
	// TODO: The reference to LLVM function must be stored here
	void *todo;
};

struct loader_impl_llvm_handle_type
{
	// TODO: The references to LLVM modules must be stored here
	// This should contain a vector with all LLVM modules loaded (input.ll)
	void *todo;
};

struct loader_impl_llvm_type
{
	// TODO: The reference to LLVM interpreter must be stored here (Is this correct?)
	llvm::LLVMContext context;
	llvm::SMDiagnostic error;
};

int type_llvm_interface_create(struct type_type *t, type_impl impl)
{
	/* TODO */

	(void)t;
	(void)impl;

	return 0;
}

void type_llvm_interface_destroy(struct type_type *t, type_impl impl)
{
	/* TODO */

	(void)t;
	(void)impl;
}

struct type_interface_type *type_llvm_singleton(void)
{
	static struct type_interface_type llvm_type_interface = {
		&type_llvm_interface_create,
		&type_llvm_interface_destroy
	};

	return &llvm_type_interface;
}

int function_llvm_interface_create(struct function_type *func, function_impl impl)
{
	/* TODO */

	(void)func;
	(void)impl;

	return 0;
}

struct value_type *function_llvm_interface_invoke(struct function_type *func, function_impl impl, struct value_type *args[], size_t size)
{
	/* TODO */

	(void)func;
	(void)impl;
	(void)args;
	(void)size;

	return NULL;
}

struct value_type *function_llvm_interface_await(struct function_type *func, function_impl impl, struct value_type *args[], size_t size, function_resolve_callback resolve_callback, function_reject_callback reject_callback, void *context)
{
	/* TODO */

	(void)func;
	(void)impl;
	(void)args;
	(void)size;
	(void)resolve_callback;
	(void)reject_callback;
	(void)context;

	return NULL;
}

void function_llvm_interface_destroy(struct function_type *func, function_impl impl)
{
	/* TODO */

	(void)func;
	(void)impl;
}

struct function_interface_type *function_llvm_singleton(void)
{
	static struct function_interface_type llvm_function_interface = {
		&function_llvm_interface_create,
		&function_llvm_interface_invoke,
		&function_llvm_interface_await,
		&function_llvm_interface_destroy
	};

	return &llvm_function_interface;
}

int llvm_loader_impl_register_types(struct loader_impl_type *impl)
{
	static struct
	{
		type_id id;
		const char *name;
	} type_id_name_pair[] = {
		{ TYPE_BOOL, "i1" },
		{ TYPE_CHAR, "i8" },
		{ TYPE_SHORT, "i16" },
		{ TYPE_INT, "i32" },
		{ TYPE_LONG, "i64" },
		{ TYPE_FLOAT, "float" },
		{ TYPE_DOUBLE, "double" },
		{ TYPE_STRING, "i8*" },

		// TODO: Implement the rest of the types (Buffer and pointer remaining)
		{ TYPE_BUFFER, "Buffer" }, // TODO
		{ TYPE_PTR, "Ptr" }		   // TODO

	};

	for (auto &pair : type_id_name_pair)
	{
		// TODO: Do we need to pass the builtin?
		struct type_type *builtin_type = type_create(pair.id, pair.name, /* builtin */ NULL, &type_llvm_singleton);

		if (builtin_type == NULL)
		{
			// TODO: Emit exception when exception handling is implemented
			return 1;
		}

		if (loader_impl_type_define(impl, type_name(builtin_type), builtin_type) != 0)
		{
			// TODO: Emit exception when exception handling is implemented
			type_destroy(builtin_type);
			return 1;
		}
	}

	return 0;
}

loader_impl_data llvm_loader_impl_initialize(struct loader_impl_type *impl, struct configuration_type *config)
{
	struct loader_impl_llvm_type *llvm_impl = new loader_impl_llvm_type();

	if (llvm_impl == nullptr)
	{
		// TODO: Emit exception when exception handling is implemented
		return NULL;
	}

	/* TODO */
	// Initialize here all the fields of llvm_impl if any is required,
	// it is possible to initialize it in the constructor of the struct loader_impl_llvm_type,
	// or class if you refactor it

	/* Register the types */
	if (llvm_loader_impl_register_types(impl) != 0)
	{
		// TODO: Emit exception when exception handling is implemented
		delete llvm_impl;
		return NULL;
	}

	// TODO: Handle something with the configuration?
	(void)config;

	/* Register initialization */
	loader_initialization_register(impl);

	return llvm_impl;
}

int llvm_loader_impl_execution_path(struct loader_impl_type *impl, const loader_path path)
{
	struct loader_impl_llvm_type *llvm_impl = static_cast<struct loader_impl_llvm_type *>(loader_impl_get(impl));
	struct loader_impl_llvm_handle_type *llvm_handle = new loader_impl_llvm_handle_type();

	if (llvm_handle == nullptr)
	{
		// TODO: Emit exception when exception handling is implemented
		return 1;
	}

	/* TODO */

	(void)llvm_impl;
	(void)path;

	return 0;
}

loader_handle llvm_loader_impl_load_from_file(struct loader_impl_type *impl, const loader_path paths[], size_t size, struct value_type *data)
{
	struct loader_impl_llvm_type *llvm_impl = static_cast<struct loader_impl_llvm_type *>(loader_impl_get(impl));
	struct loader_impl_llvm_handle_type *llvm_handle = new loader_impl_llvm_handle_type();

	if (llvm_handle == nullptr)
	{
		// TODO: Emit exception when exception handling is implemented
		return NULL;
	}

	/* TODO */
	// Load here the list of paths using modules to store them into loader_impl_llvm_handle_type

	(void)llvm_impl;
	(void)paths;
	(void)size;
	(void)data;

	// TODO: Return here the pointer to loader_impl_llvm_handle_type
	return static_cast<loader_handle>(llvm_handle);
}

loader_handle llvm_loader_impl_load_from_memory(struct loader_impl_type *impl, const loader_name name, const char *buffer, size_t size, struct value_type *data)
{
	struct loader_impl_llvm_type *llvm_impl = static_cast<struct loader_impl_llvm_type *>(loader_impl_get(impl));
	struct loader_impl_llvm_handle_type *llvm_handle = new loader_impl_llvm_handle_type();

	if (llvm_handle == nullptr)
	{
		// TODO: Emit exception when exception handling is implemented
		return NULL;
	}

	/* TODO */
	// The same as previous module but you have to load from the string buffer instead of from file

	(void)llvm_impl;
	(void)name;
	(void)buffer;
	(void)size;
	(void)data;

	// TODO: Return here the pointer to loader_impl_llvm_handle_type
	return static_cast<loader_handle>(llvm_handle);
}

loader_handle llvm_loader_impl_load_from_package(struct loader_impl_type *impl, const loader_path path, struct value_type *data)
{
	struct loader_impl_llvm_type *llvm_impl = static_cast<struct loader_impl_llvm_type *>(loader_impl_get(impl));
	struct loader_impl_llvm_handle_type *llvm_handle = new loader_impl_llvm_handle_type();

	if (llvm_handle == nullptr)
	{
		// TODO: Emit exception when exception handling is implemented
		return NULL;
	}

	/* TODO */
	// The same as load_from_file but this should load from binary format instead of readable format (input.ll)

	(void)llvm_impl;
	(void)path;
	(void)data;

	// TODO: Return here the pointer to loader_impl_llvm_handle_type
	return static_cast<loader_handle>(llvm_handle);
}

int llvm_loader_impl_clear(struct loader_impl_type *impl, loader_handle handle)
{
	struct loader_impl_llvm_type *llvm_impl = static_cast<struct loader_impl_llvm_type *>(loader_impl_get(impl));
	struct loader_impl_llvm_handle_type *llvm_handle = static_cast<struct loader_impl_llvm_handle_type *>(handle);

	/* TODO */
	// Clear the array of modules from the llvm_handle and free all the memory related to it
	(void)llvm_impl;

	// Then delete the LLVM handle itself
	delete llvm_handle;

	return 0;
}

int llvm_loader_impl_discover(struct loader_impl_type *impl, loader_handle handle, struct context_type *ctx)
{
	struct loader_impl_llvm_type *llvm_impl = static_cast<struct loader_impl_llvm_type *>(loader_impl_get(impl));
	struct loader_impl_llvm_handle_type *llvm_handle = static_cast<struct loader_impl_llvm_handle_type *>(handle);

	/* TODO */
	// Iterate all the modules loaded by this llvm_handle,
	// introspect the functions and structs and store them in ctx

	(void)llvm_impl;
	(void)llvm_handle;
	(void)ctx;

	return 0;
}

int llvm_loader_impl_destroy(struct loader_impl_type *impl)
{
	struct loader_impl_llvm_type *llvm_impl = static_cast<struct loader_impl_llvm_type *>(loader_impl_get(impl));

	/* Destroy children loaders */
	loader_unload_children(impl);

	/* TODO */
	// Clear here the resources, it must free all memory related to llvm_impl.
	// The destruction of the llvm_impl contents (the bytecode interpreter for example),
	// must be done always after loader_unload_children

	// Then delete the LLVM loader itself
	delete llvm_impl;

	return 0;
}
