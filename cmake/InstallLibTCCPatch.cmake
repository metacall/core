#
#	CMake Install Tiny C Compiler by Parra Studios
#	CMake script to patch TCC library sources before building it.
#
#	Copyright (C) 2016 - 2026 Vicente Eduardo Ferrer Garcia <vic798@gmail.com>
#
#	Licensed under the Apache License, Version 2.0 (the "License");
#	you may not use this file except in compliance with the License.
#	You may obtain a copy of the License at
#
#		http://www.apache.org/licenses/LICENSE-2.0
#
#	Unless required by applicable law or agreed to in writing, software
#	distributed under the License is distributed on an "AS IS" BASIS,
#	WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
#	See the License for the specific language governing permissions and
#	limitations under the License.
#

# Usage: cmake -DLIBTCC_SOURCE_DIR=<path> -P InstallLibTCCPatch.cmake

if(NOT LIBTCC_SOURCE_DIR)
	message(FATAL_ERROR "LIBTCC_SOURCE_DIR is not defined")
endif()

set(LIBTCC_DEFS_FILE "${LIBTCC_SOURCE_DIR}/include/tccdefs.h")

file(READ "${LIBTCC_DEFS_FILE}" LIBTCC_DEFS)

# Newer Linux UAPI headers (asm/sigcontext.h in aarch64) use __u128 and __s128, which
# linux/types.h only defines when __SIZEOF_INT128__ is set, and TCC does not define it
if(NOT LIBTCC_DEFS MATCHES "__u128")
	set(LIBTCC_DEFS_ANCHOR "    #define __uint128_t long double\n")

	string(FIND "${LIBTCC_DEFS}" "${LIBTCC_DEFS_ANCHOR}" LIBTCC_DEFS_ANCHOR_POSITION)

	if(LIBTCC_DEFS_ANCHOR_POSITION EQUAL -1)
		message(FATAL_ERROR "Failed to patch ${LIBTCC_DEFS_FILE}, __uint128_t definition not found")
	endif()

	string(REPLACE "${LIBTCC_DEFS_ANCHOR}" "${LIBTCC_DEFS_ANCHOR}    #define __u128 long double\n    #define __s128 long double\n" LIBTCC_DEFS "${LIBTCC_DEFS}")

	file(WRITE "${LIBTCC_DEFS_FILE}" "${LIBTCC_DEFS}")
endif()
