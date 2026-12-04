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

#ifndef _NETCORELINUX_H_
#define _NETCORELINUX_H_

#include <cs_loader/netcore.h>
#include <log/log.h>

#include <dynlink/dynlink.h>

#if defined __has_include
	#if __has_include(<filesystem>)
		#include <filesystem>
namespace fs = std::filesystem;
	#elif __has_include(<experimental/filesystem>)
		#include <experimental/filesystem>
namespace fs = std::experimental::filesystem;
	#else
		#error "Missing the <filesystem> header."
	#endif
#else
	#error "C++ standard too old for compiling this file."
#endif

#include <functional>
#include <string>

#include <unistd.h>

#define MAX_LONGPATH 255

// Prototype of the coreclr_initialize function from the libcoreclr.so
typedef int(coreclrInitializeFunction)(
	const char *exePath,
	const char *appDomainFriendlyName,
	int propertyCount,
	const char **propertyKeys,
	const char **propertyValues,
	void **hostHandle,
	unsigned int *domainId);

// Prototype of the coreclr_shutdown function from the libcoreclr.so
typedef int(coreclrShutdownFunction)(
	void *hostHandle,
	unsigned int domainId);

// Prototype of the coreclr_execute_assembly function from the libcoreclr.so
typedef int(coreclrCreateDelegateFunction)(
	void *hostHandle,
	unsigned int domainId,
	const char *entryPointAssemblyName,
	const char *entryPointTypeName,
	const char *entryPointMethodName,
	void **delegatea);

using namespace std;

#ifdef W
	#undef W
#endif

#define W(x) x

class netcore_linux : public netcore
{
private:
	void *hostHandle = NULL;
	std::string managedAssemblyFullName;
	char appPath[MAX_LONGPATH] = "";
	std::string runtimePath;
	std::string nativeDllSearchDirs;
	unsigned int domainId = 0;

	std::string coreClrLibName = "coreclr";

	std::string absoluteLibPath;

	coreclrInitializeFunction *coreclr_initialize;
	coreclrShutdownFunction *coreclr_shutdown;
	coreclrCreateDelegateFunction *coreclr_create_delegate;

	std::string tpaList;

	struct dynlink_type *libHandle = NULL;

	bool ConfigAssemblyName();

	bool CreateHost();

	bool create_delegate(const CHARSTRING *delegateName, void **func);

	bool LoadMain();

	bool AddFilesFromDirectoryToTpaList(std::string directory, std::string &tpaList)
	{
		// Use the error_code overload so it can't throw an uncaught filesystem_error
		std::error_code ec;
		fs::directory_iterator it(directory, ec);
		if (ec)
		{
			// Bad config directory, skip gracefully instead of std::terminate
			log_write("metacall", LOG_LEVEL_ERROR, "cs_loader: skipping unreadable TPA directory '%s' (%s)",
				directory.c_str(), ec.message().c_str());
			return false;
		}

		for (const auto &dirent : it)
		{
			std::string path = dirent.path();

			// Length guard avoids size_t underflow for names shorter than 4 chars
			if (path.length() >= 4 && path.compare(path.length() - 4, 4, ".dll") == 0)
			{
				tpaList.append(path + ":");
			}
		}

		return true;
	}

public:
	netcore_linux(char *dotnet_root, char *dotnet_loader_assembly_path);

	~netcore_linux();

	bool start();

	void stop();
};

#endif
