#!/usr/bin/env sh

#
#	MetaCall Configuration Environment Shell Script by Parra Studios
#	Configure and install MetaCall environment script utility.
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

set -euxo

ROOT_DIR=$(pwd)

APT_CACHE=0
APT_CACHE_CMD=""
BUILD_TYPE=Release
INSTALL_BASE=1
INSTALL_PYTHON=0
INSTALL_RUBY=0
INSTALL_NETCORE=0
INSTALL_NETCORE2=0
INSTALL_NETCORE5=0
INSTALL_NETCORE7=0
INSTALL_NETCORE8=0
INSTALL_V8=0
INSTALL_V8REPO=0
INSTALL_V8REPO58=0
INSTALL_V8REPO57=0
INSTALL_V8REPO54=0
INSTALL_V8REPO52=0
INSTALL_V8REPO51=0
INSTALL_NODEJS=0
INSTALL_TYPESCRIPT=0
INSTALL_FILE=0
INSTALL_RPC=0
INSTALL_WASM=0
INSTALL_JAVA=0
INSTALL_C=0
INSTALL_COBOL=0
INSTALL_GO=0
INSTALL_RUST=0
INSTALL_LUA=0
INSTALL_PACK=0
INSTALL_COVERAGE=0
INSTALL_MEMCHECK=0
INSTALL_ADDRESS_SANITIZER=0
INSTALL_THREAD_SANITIZER=0
INSTALL_MEMORY_SANITIZER=0
INSTALL_CLANG=0
INSTALL_CLANG_MSAN=0
INSTALL_CLANG_FORMAT=0
INSTALL_BACKTRACE=0
INSTALL_SANDBOX=0
INSTALL_ANDROID=0
SHOW_HELP=0
PROGNAME=$(basename $0)

# Operative System detection
case "$(uname -s)" in
	Linux*)		OPERATIVE_SYSTEM=Linux;;
	Darwin*)	OPERATIVE_SYSTEM=Darwin;;
	CYGWIN*)	OPERATIVE_SYSTEM=Cygwin;;
	MINGW*)		OPERATIVE_SYSTEM=MinGW;;
	FreeBSD*)	OPERATIVE_SYSTEM=FreeBSD;;
	Haiku*)		OPERATIVE_SYSTEM=Haiku;;
	*)			OPERATIVE_SYSTEM="Unknown"
esac

# Architecture detection
case "$(uname -m)" in
	x86_64)
		if [ "$(getconf LONG_BIT)" = "32" ]; then
			ARCHITECTURE="386"
		else
			ARCHITECTURE="amd64"
		fi
		;;
	amd64) ARCHITECTURE="amd64";;
	armv6*) ARCHITECTURE="armv6";;
	armv7*|armhf|armel)
		if grep -q "vfpv3" /proc/cpuinfo; then
			ARCHITECTURE="armhf"
		else
			# TODO: ARMv6 detection not working properly
			ARCHITECTURE="armv6"
		fi
		;;
	aarch64|arm64)	ARCHITECTURE="arm64";;
	riscv64)		ARCHITECTURE="riscv64";;
	i386|i686)		ARCHITECTURE="386";;
	s390x)			ARCHITECTURE="s390x";;
	ppc64le)		ARCHITECTURE="ppc64le";;
	*)				ARCHITECTURE="Unknown";;
esac

# Check out for sudo
if [ "`id -u`" = '0' ]; then
	SUDO_CMD=""
else
	SUDO_CMD=sudo
fi

# Linux Distro detection
if [ -f /etc/os-release ]; then # Either Debian or Ubuntu
	# Cat file | Get the ID field | Remove 'ID=' | Remove leading and trailing spaces | Remove quotes
	LINUX_DISTRO=$(cat /etc/os-release | grep "^ID=" | cut -f2- -d= | sed -e 's/^[[:space:]]*//' -e 's/[[:space:]]*$//' | tr -d '"')
	# Cat file | Get the ID field | Remove 'ID=' | Remove leading and trailing spaces | Remove quotes
	LINUX_VERSION_ID=$(cat /etc/os-release | grep "^VERSION_ID=" | cut -f2- -d= | sed -e 's/^[[:space:]]*//' -e 's/[[:space:]]*$//' | tr -d '"')
else
	# TODO: Implement more distros or better detection
	LINUX_DISTRO=unknown
	LINUX_VERSION_ID=unknown
fi

# Disable warnings from apt
if [ "${LINUX_DISTRO}" = "debian" ] || [ "${LINUX_DISTRO}" = "ubuntu" ]; then
	export DEBIAN_FRONTEND="noninteractive"
fi

# Base packages
sub_base(){
	echo "configure base packages"
	cd $ROOT_DIR

	if [ "${OPERATIVE_SYSTEM}" = "Linux" ]; then
		if [ "${LINUX_DISTRO}" = "debian" ] || [ "${LINUX_DISTRO}" = "ubuntu" ]; then
			if [ $INSTALL_MEMCHECK = 1 ] || [ $INSTALL_ADDRESS_SANITIZER = 1 ] || [ $INSTALL_THREAD_SANITIZER = 1 ] || [ $INSTALL_MEMORY_SANITIZER = 1 ]; then
				# Enable deb-src for both formats
				for f in /etc/apt/sources.list /etc/apt/sources.list.d/*.list /etc/apt/sources.list.d/*.sources; do
					[ -e "$f" ] || continue

					# Old-style .list files
					if grep -qE '^#?deb ' "$f"; then
						$SUDO_CMD sed -i 's/^# *deb-src/deb-src/' "$f" 2>/dev/null || true
						$SUDO_CMD sed -i 's/^# *deb /deb/' "$f" 2>/dev/null || true
					fi

					# New-style .sources files (Debian 12+, Ubuntu 22.04+)
					if grep -q '^Types:' "$f"; then
						$SUDO_CMD sed -i 's/^Types: deb$/Types: deb deb-src/' "$f"
						$SUDO_CMD sed -i 's/^Types: deb /Types: deb deb-src /' "$f"
					fi
				done
			fi

			$SUDO_CMD apt-get update
			$SUDO_CMD apt-get $APT_CACHE_CMD install -y --no-install-recommends build-essential git cmake wget apt-utils apt-transport-https gnupg dirmngr ca-certificates
		elif [ "${LINUX_DISTRO}" = "alpine" ]; then
			$SUDO_CMD apk update
			$SUDO_CMD apk add --no-cache g++ make git cmake wget gnupg ca-certificates
		fi
	elif [ "${OPERATIVE_SYSTEM}" = "Darwin" ]; then
		brew install llvm cmake git wget gnupg ca-certificates
	elif [ "${OPERATIVE_SYSTEM}" = "FreeBSD" ]; then
		$SUDO_CMD pkg install -y cmake-core git gmake wget gnupg ca_root_nss

		# Install libc debug symbols
		if [ "${BUILD_TYPE}" = "Debug" ]; then
			VERSION=$(freebsd-version -u | cut -d- -f1)
			wget -qO- "http://ftp-archive.freebsd.org/pub/FreeBSD-Archive/old-releases/${ARCHITECTURE}/${VERSION}-RELEASE/base-dbg.txz" | $SUDO_CMD tar -zxvf - -C /
		fi
	elif [ "${OPERATIVE_SYSTEM}" = "Haiku" ]; then
		pkgman install -y cmake git make wget getconf gcc_syslibs_devel

		# Enable debug crash reports
		mkdir -p ~/config/settings/system/debug_server
		printf 'default_action report\n' > ~/config/settings/system/debug_server/settings
	fi
}

# Python
sub_python(){
	echo "configure python"
	cd $ROOT_DIR

	if [ "${OPERATIVE_SYSTEM}" = "Linux" ]; then
		if [ "${LINUX_DISTRO}" = "debian" ] || [ "${LINUX_DISTRO}" = "ubuntu" ]; then
			if [ $INSTALL_MEMCHECK = 1 ] || [ $INSTALL_ADDRESS_SANITIZER = 1 ] || [ $INSTALL_THREAD_SANITIZER = 1 ] || [ $INSTALL_MEMORY_SANITIZER = 1 ]; then
				# Download Python build dependencies and source
				PYTHON_PKG=$(apt-cache show python3 | grep ^Depends | head -n 1 | awk '{print $2}' | cut -d',' -f1)
				$SUDO_CMD apt-get build-dep -y "${PYTHON_PKG}"
				PYTHON_VERSION="${PYTHON_PKG#python}"
				git clone --depth=1 --single-branch --branch "${PYTHON_VERSION}" https://github.com/python/cpython.git
				cd cpython
				PYTHON_EXE="${PYTHON_PKG}d"
				BUILD_CFLAGS=""
				PYTHON_DISABLED_MODULES=""

				# Define Python instrumentation
				if [ $INSTALL_MEMCHECK = 1 ]; then
					sed -i 's|\/\* #define Py_USING_MEMORY_DEBUGGER \*\/|#define Py_USING_MEMORY_DEBUGGER|' Objects/obmalloc.c
					BUILD_FLAGS="--with-valgrind --with-pydebug --without-pymalloc"
					BUILD_LDFLAGS=""
					PYTHON_EXE="${PYTHON_PKG}"
				elif [ $INSTALL_ADDRESS_SANITIZER = 1 ]; then
					printf "leak:*libpython*" &> ./asan.supp
					export ASAN_OPTIONS="halt_on_error=0:use_sigaltstack=0:detect_leaks=0:suppressions=$(pwd)/asan.supp"
					# Disable the symbolizer of UBSan, the reports of CPython (i.e function type mismatch in the GC traverse functions) spawn
					# llvm-symbolizer in the multiprocessing forkserver of compileall (make altinstall), and the workers forked from it inherit
					# its pipes, so the concurrent requests of the workers get mixed and all of them block forever reading the symbolizer
					export UBSAN_OPTIONS="halt_on_error=0:use_sigaltstack=0:symbolize=0"
					BUILD_FLAGS="--with-address-sanitizer --with-undefined-behavior-sanitizer --with-pydebug"
					BUILD_LDFLAGS="-fsanitize=address -fsanitize=undefined"
					if [ $INSTALL_CLANG = 1 ]; then
						# Link the C++ part of the sanitizer runtime (clang only links it with clang++), required by C++ libraries instrumented with UBSan (i.e: __ubsan_vptr_type_cache)
						BUILD_LDFLAGS="${BUILD_LDFLAGS} -fsanitize-link-c++-runtime -lstdc++"
					fi
				elif [ $INSTALL_THREAD_SANITIZER = 1 ]; then
					export TSAN_OPTIONS="halt_on_error=0:use_sigaltstack=0"
					# Disable mimalloc, it is not used as allocator (pymalloc is disabled, so it uses malloc) but its constructor
					# registers a thread exit destructor in the thread that loads libpython, which sets itself again on each call,
					# so it runs on the last destructor iteration after TSan has destroyed the thread state and it segfaults when
					# libpython is loaded from a thread that exits, like NodeJS thread: https://github.com/metacall/core/issues/848
					# This is only valid without --disable-gil, the free-threaded build requires mimalloc
					BUILD_FLAGS="--with-thread-sanitizer --without-mimalloc" # --disable-gil
					# Use -O1 (overrides -O0), with Clang and -O0 the frame of _PyEval_EvalFrameDefault in Python 3.12 is around 50KB,
					# so the NodeJS <-> Python recursion of node_port test overflows the V8 stack size (8MB) of NodeJS thread
					BUILD_CFLAGS="-O1"
					BUILD_LDFLAGS="-fsanitize=thread"
					# PYTHON_EXE="${PYTHON_PKG}t"
					PYTHON_EXE="${PYTHON_PKG}"
				elif [ $INSTALL_MEMORY_SANITIZER = 1 ]; then
					export MSAN_OPTIONS="use_sigaltstack=0:poison_in_dtor=0"

					# OpenSSL must be instrumented, otherwise MSan reports false positives in libcrypto (_ssl, _hashlib, _asyncio)
					OPENSSL_VERSION=$(find /usr/include -path "*/openssl/opensslv.h" | head -n 1 | xargs sed -n 's/^# *define OPENSSL_VERSION_STR "\(.*\)"/\1/p')
					git clone --depth=1 --single-branch --branch "openssl-${OPENSSL_VERSION}" https://github.com/openssl/openssl.git
					cd openssl
					CC="${CC}" CFLAGS="-fsanitize=memory -fsanitize-recover=memory -fsanitize-memory-track-origins=2 -fno-omit-frame-pointer -g -O1" LDFLAGS="-fsanitize=memory" \
						./Configure enable-msan no-asm no-tests \
							--prefix=/usr/local/msan \
							--libdir=lib \
							--openssldir=/usr/lib/ssl \
							-Wl,-rpath,/usr/local/msan/lib
					make -j$(nproc)
					$SUDO_CMD make install_sw
					cd ..
					rm -rf ./openssl

					# Disable modules that depend on uninstrumented libraries and are not used by MetaCall
					PYTHON_DISABLED_MODULES="readline _curses _curses_panel _dbm _gdbm _tkinter _sqlite3 _bz2 _lzma _uuid _crypt nis"
					for module in ${PYTHON_DISABLED_MODULES}; do
						export "py_cv_module_${module}=n/a"
					done

					BUILD_FLAGS="--with-memory-sanitizer --with-pydebug --with-openssl=/usr/local/msan --with-openssl-rpath=auto"
					BUILD_CFLAGS="-fsanitize-recover=memory"
					BUILD_LDFLAGS="-fsanitize=memory -fsanitize-recover=memory"
				fi

				# Configure
				export CFLAGS="-O0 -g3 -fno-omit-frame-pointer -fno-stack-protector -U_FORTIFY_SOURCE ${BUILD_CFLAGS}"
				export LDFLAGS="-Wl,-rpath,/usr/local/lib ${BUILD_LDFLAGS}"
				./configure \
					--prefix=/usr/local \
					--enable-shared \
					--without-pymalloc \
					--without-static-libpython \
					--without-ensurepip \
					--with-system-expat \
					--with-system-ffi \
					--with-dbmliborder=bdb:gdbm \
					${BUILD_FLAGS}

				# Build and install
				make -j$(nproc)
				$SUDO_CMD make altinstall

				# Unset environment variables
				unset ASAN_OPTIONS
				unset UBSAN_OPTIONS
				unset TSAN_OPTIONS
				unset MSAN_OPTIONS
				unset CFLAGS
				unset LDFLAGS
				for module in ${PYTHON_DISABLED_MODULES}; do
					unset "py_cv_module_${module}"
				done

				# Define python as the default one
				$SUDO_CMD ln -sf "/usr/local/bin/${PYTHON_EXE}" /usr/bin/python3

				# Install Pip
				wget -qO- https://bootstrap.pypa.io/get-pip.py | python3

				# Bootstrap pip and install python test dependencies
				$SUDO_CMD python3 -m pip install --upgrade \
					requests \
					setuptools \
					wheel \
					rsa
				cd ..
				rm -rf ./cpython
			else
				if [ "${BUILD_TYPE}" = "Debug" ]; then
					PYTHON3_PKG=python3-dbg
				else
					PYTHON3_PKG=python3
				fi

				$SUDO_CMD apt-get $APT_CACHE_CMD install -y --no-install-recommends $PYTHON3_PKG python3-dev python3-pip

				# Python test dependencies
				$SUDO_CMD apt-get $APT_CACHE_CMD install -y --no-install-recommends \
					python3-requests \
					python3-setuptools \
					python3-wheel \
					python3-rsa \
					python3-scipy \
					python3-numpy \
					python3-sklearn \
					python3-joblib
			fi
		elif [ "${LINUX_DISTRO}" = "alpine" ]; then
			# Fix to a lower Python version (3.9) in order avoid conflicts with Python dependency of Clang from C Loader
			$SUDO_CMD apk add --no-cache --repository=https://dl-cdn.alpinelinux.org/alpine/v3.15/main python3=3.9.16-r0 python3-dev=3.9.16-r0

			# Python test dependencies
			$SUDO_CMD apk add --no-cache --repository=https://dl-cdn.alpinelinux.org/alpine/v3.15/community \
				py3-pip=20.3.4-r1 \
				py3-rsa=4.7.2-r0 \
				py3-scipy=1.7.2-r0 \
				py3-numpy=1.21.4-r0 \
				py3-scikit-learn=0.24.0-r1 \
				py3-joblib=1.0.1-r1

			$SUDO_CMD apk add --no-cache --repository=https://dl-cdn.alpinelinux.org/alpine/v3.15/main \
				py3-requests=2.26.0-r1 \
				py3-setuptools=52.0.0-r4 \
				py3-wheel=0.36.2-r2
		fi
	elif [ "${OPERATIVE_SYSTEM}" = "Darwin" ]; then
		brew install pyenv openssl
		export PKG_CONFIG_PATH=$(brew --prefix openssl)/lib/pkgconfig
		export PYTHON_CONFIGURE_OPTS="--enable-shared"
		PYTHON_VERSION_SMALL="3.13"
		PYTHON_VERSION="${PYTHON_VERSION_SMALL}.0"
		pyenv install ${PYTHON_VERSION}
		pyenv global ${PYTHON_VERSION}
		pyenv rehash
		mkdir -p "$ROOT_DIR/build"
		CMAKE_CONFIG_PATH="$ROOT_DIR/build/CMakeConfig.txt"
		ENV_FILE="$ROOT_DIR/build/.env"

		echo eval "$(pyenv init -)" >> $ENV_FILE
		. $ENV_FILE

		echo "-DPython3_INCLUDE_DIRS=$HOME/.pyenv/versions/${PYTHON_VERSION}/include/python${PYTHON_VERSION_SMALL}" >> $CMAKE_CONFIG_PATH
		echo "-DPython3_LIBRARY=$HOME/.pyenv/versions/${PYTHON_VERSION}/lib/libpython${PYTHON_VERSION_SMALL}.dylib" >> $CMAKE_CONFIG_PATH
		echo "-DPython3_EXECUTABLE=$HOME/.pyenv/versions/${PYTHON_VERSION}/bin/python${PYTHON_VERSION_SMALL}" >> $CMAKE_CONFIG_PATH
		echo "-DPython3_ROOT=$HOME/.pyenv/versions/${PYTHON_VERSION}" >> $CMAKE_CONFIG_PATH
		echo "-DPython3_VERSION=${PYTHON_VERSION}" >> $CMAKE_CONFIG_PATH
		echo "-DPython3_FIND_FRAMEWORK=NEVER" >> $CMAKE_CONFIG_PATH

		pip3 install requests
		pip3 install setuptools
		pip3 install wheel
		pip3 install rsa
		pip3 install scipy
		pip3 install numpy
		pip3 install joblib
		pip3 install scikit-learn
	elif [ "${OPERATIVE_SYSTEM}" = "FreeBSD" ]; then
		# TODO: Implement other sanitizers instrumentation
		# if [ $INSTALL_MEMCHECK = 1 ] || [ $INSTALL_ADDRESS_SANITIZER = 1 ] || [ $INSTALL_THREAD_SANITIZER = 1 ] || [ $INSTALL_MEMORY_SANITIZER = 1 ]; then
		if [ $INSTALL_THREAD_SANITIZER = 1 ]; then
			# Use the default Python version of FreeBSD (the dependency of the python3 metapackage, i.e python312-3.12.15),
			# the same one installed without sanitizers, instead of the latest one which can be a pre-release
			PYTHON_PKG=$(pkg rquery '%dn-%dv' python3 | grep -E '^python3[0-9]+-' | head -n 1)
			$SUDO_CMD pkg install -y git pkgconf openssl readline sqlite3 libffi bzip2 gdbm expat

			# Get the Python version: python312-3.12.15_1 -> 3.12.15_1
			PYTHON_PKG_VERSION="${PYTHON_PKG#*-}"

			# Convert the FreeBSD version into the CPython tag: remove the port revision and epoch (3.12.15_1,1 -> 3.12.15),
			# and the pre-release names (3.15.0.a1 -> 3.15.0a1, 3.15.0.b2 -> 3.15.0b2, 3.15.0.r2 -> 3.15.0rc2)
			PYTHON_VERSION=$(printf '%s\n' "$PYTHON_PKG_VERSION" | sed -E \
				-e 's/[_,].*$//' \
				-e 's/^([0-9]+\.[0-9]+\.[0-9]+)\.r([0-9]+)$/\1rc\2/' \
				-e 's/^([0-9]+\.[0-9]+\.[0-9]+)\.([ab][0-9]+)$/\1\2/')

			# Get major and minor version: 3.15.0b2 -> python3.15
			PYTHON_EXE=$(printf '%s\n' "$PYTHON_VERSION" | sed -E 's/^([0-9]+\.[0-9]+).*/python\1/')

			git clone --depth=1 --single-branch --branch "v${PYTHON_VERSION}" https://github.com/python/cpython.git
			cd cpython
	
			# Define Python instrumentation
			if [ $INSTALL_MEMCHECK = 1 ]; then
				sed -i '' 's|\/\* #define Py_USING_MEMORY_DEBUGGER \*\/|#define Py_USING_MEMORY_DEBUGGER|' Objects/obmalloc.c
				BUILD_FLAGS="--with-valgrind --with-pydebug --without-pymalloc"
				BUILD_LDFLAGS=""
			elif [ $INSTALL_ADDRESS_SANITIZER = 1 ]; then
				printf "leak:*libpython*" > ./asan.supp
				export ASAN_OPTIONS="halt_on_error=0:use_sigaltstack=0:detect_leaks=0:suppressions=$(pwd)/asan.supp"
				export UBSAN_OPTIONS="halt_on_error=0:use_sigaltstack=0"
				BUILD_FLAGS="--with-address-sanitizer --with-undefined-behavior-sanitizer --with-pydebug"
				BUILD_LDFLAGS="-fsanitize=address -fsanitize=undefined"
			elif [ $INSTALL_THREAD_SANITIZER = 1 ]; then
				export TSAN_OPTIONS="halt_on_error=0:use_sigaltstack=0"
				BUILD_FLAGS="--with-thread-sanitizer" # --disable-gil
				BUILD_LDFLAGS="-fsanitize=thread"
				# PYTHON_EXE="${PYTHON_EXE}t"
			elif [ $INSTALL_MEMORY_SANITIZER = 1 ]; then
				export MSAN_OPTIONS="halt_on_error=0:use_sigaltstack=0:poison_in_dtor=0"
				BUILD_FLAGS="--with-memory-sanitizer --with-pydebug"
				BUILD_LDFLAGS="-fsanitize=memory"
			fi
	
			# Configure
			export CFLAGS="-O0 -g3 -fno-omit-frame-pointer -fno-stack-protector -U_FORTIFY_SOURCE $(pkg-config --cflags expat)"
			export LDFLAGS="-Wl,-rpath,/usr/local/lib ${BUILD_LDFLAGS} $(pkg-config --libs-only-L expat)"

			./configure \
				--prefix=/usr/local \
				--enable-shared \
				--without-pymalloc \
				--without-static-libpython \
				--without-ensurepip \
				--with-system-expat \
				--with-system-ffi \
				--with-dbmliborder=bdb:gdbm \
				${BUILD_FLAGS}
	
			# Build and install
			gmake -j$(sysctl -n hw.ncpu)
			$SUDO_CMD gmake altinstall
	
			# Unset environment variables
			unset ASAN_OPTIONS
			unset UBSAN_OPTIONS
			unset TSAN_OPTIONS
			unset MSAN_OPTIONS
			unset CFLAGS
			unset LDFLAGS
	
			# Define python as the default one
			$SUDO_CMD ln -sf "/usr/local/bin/${PYTHON_EXE}" /usr/bin/python3
	
			# Install Pip
			# fetch https://bootstrap.pypa.io/get-pip.py
			# python3 get-pip.py --user --break-system-packages
			# export PATH="$(python3 -m site --user-base)/bin:$PATH"
	
			# Bootstrap pip and install python test dependencies
			# $SUDO_CMD python3 -m pip install --upgrade \
			#	requests \
			#	setuptools \
			#	wheel \
			#	rsa
			cd ..
			$SUDO_CMD rm -rf ./cpython
		else
			$SUDO_CMD pkg install -y python3
		fi
	fi
}

# Ruby
sub_ruby(){
	echo "configure ruby"
	cd $ROOT_DIR

	if [ "${OPERATIVE_SYSTEM}" = "Linux" ]; then
		if [ "${LINUX_DISTRO}" = "debian" ] || [ "${LINUX_DISTRO}" = "ubuntu" ]; then
			# TODO: Enable when Ruby supports other sanitizers
			# if [ $INSTALL_CLANG = 1 ] && { [ $INSTALL_MEMCHECK = 1 ] || [ $INSTALL_ADDRESS_SANITIZER = 1 ] || [ $INSTALL_THREAD_SANITIZER = 1 ] || [ $INSTALL_MEMORY_SANITIZER = 1 ]; }; then
			if [ $INSTALL_CLANG = 1 ] && { [ $INSTALL_MEMCHECK = 1 ] || [ $INSTALL_ADDRESS_SANITIZER = 1 ]; }; then
				# Download Ruby build dependencies
				RUBY_PKG=$(apt-cache show ruby | grep ^Depends | head -n 1 | awk '{print $2}' | cut -d',' -f1)
				$SUDO_CMD apt-get build-dep -y "${RUBY_PKG}"
				$SUDO_CMD apt-get $APT_CACHE_CMD install -y --no-install-recommends ruby

				# https://docs.ruby-lang.org/en/3.4/contributing/building_ruby_md.html#label-Building+with+Address+Sanitizer
				# ASAN will not work properly on any currently released version of Ruby;
				# the necessary support is currently only present on Ruby’s master branch
				# (and the whole test suite passes only as of commit Revision 9d0a5148).
				git clone --depth=1 --single-branch --branch master https://github.com/ruby/ruby.git
				cd ruby
				git fetch --depth=1 origin 9d0a5148ae062a0481a4a18fbeb9cfd01dc10428
				git checkout 9d0a5148ae062a0481a4a18fbeb9cfd01dc10428

				# Build Ruby with instrumentation
				if [ $INSTALL_MEMCHECK = 1 ]; then
					BUILD_FLAGS="--with-valgrind"
					BUILD_CFLAGS=""
					BUILD_LDFLAGS=""
				elif [ $INSTALL_ADDRESS_SANITIZER = 1 ]; then
					export ASAN_OPTIONS="halt_on_error=0:use_sigaltstack=0:detect_leaks=0"
					export UBSAN_OPTIONS="halt_on_error=0:use_sigaltstack=0"
					BUILD_FLAGS=""
					BUILD_CFLAGS="-fsanitize=address -fsanitize=undefined"
					# Link the C++ part of the sanitizer runtime (clang only links it with clang++), required by C++ libraries instrumented with UBSan (i.e: __ubsan_vptr_type_cache)
					BUILD_LDFLAGS="-fsanitize=address -fsanitize=undefined -fsanitize-link-c++-runtime -lstdc++"
				elif [ $INSTALL_THREAD_SANITIZER = 1 ]; then
					export TSAN_OPTIONS="halt_on_error=0:use_sigaltstack=0"
					BUILD_FLAGS=""
					BUILD_CFLAGS="-fsanitize=thread"
					BUILD_LDFLAGS="-fsanitize=thread"
				elif [ $INSTALL_MEMORY_SANITIZER = 1 ]; then
					export MSAN_OPTIONS="halt_on_error=0:use_sigaltstack=0"
					BUILD_FLAGS=""
					BUILD_CFLAGS="-fsanitize=memory"
					BUILD_LDFLAGS="-fsanitize=memory"
				fi

				./autogen.sh
				mkdir build && cd build
				../configure \
					${BUILD_FLAGS} \
					--enable-shared \
					--enable-debug-env \
					--disable-yjit \
					--disable-install-doc \
					cflags="${BUILD_CFLAGS} -fno-omit-frame-pointer -DUSE_MN_THREADS=0 -DUSE_RUBY_DEBUG_LOG=1" \
					LDFLAGS="${BUILD_LDFLAGS} -fno-omit-frame-pointer" \
					optflags="-O0" \
					debugflags="-ggdb3" \
					--prefix=/usr/local

				export MAKEFLAGS="--jobs $(nproc)"
				make -j$(nproc)
				$SUDO_CMD make -j$(nproc) install

				# Ruby master builds power_assert from a git revision with a dev version (2.0.4dev) that
				# does not match bundled_gems (2.0.3), so make install skips it and test-unit fails to load
				$SUDO_CMD /usr/local/bin/gem install --local ../gems/power_assert-*.gem

				cd ../../..
				rm -rf ./ruby
			else
				$SUDO_CMD apt-get $APT_CACHE_CMD install -y --no-install-recommends ruby ruby-dev

				# TODO: Review conflict with NodeJS (currently rails test is disabled)
				#wget https://deb.nodesource.com/setup_4.x | $SUDO_CMD bash -
				#$SUDO_CMD apt-get -y --no-install-recommends install nodejs
				#$SUDO_CMD gem install rails
			fi
		elif [ "${LINUX_DISTRO}" = "alpine" ]; then
			$SUDO_CMD apk add --no-cache ruby ruby-dev
		fi
	elif [ "${OPERATIVE_SYSTEM}" = "Darwin" ]; then
		brew install ruby@3.2
		brew link ruby@3.2 --force --overwrite
		mkdir -p "$ROOT_DIR/build"
		CMAKE_CONFIG_PATH="$ROOT_DIR/build/CMakeConfig.txt"
		RUBY_PREFIX="$(brew --prefix ruby@3.2)"
		RUBY_VERSION="$(ruby -e 'puts RUBY_VERSION')"
		echo "-DRuby_INCLUDE_DIR=$RUBY_PREFIX/include/ruby-3.2.0" >> $CMAKE_CONFIG_PATH
		echo "-DRuby_LIBRARY=$RUBY_PREFIX/lib/libruby.3.2.dylib" >> $CMAKE_CONFIG_PATH
		echo "-DRuby_EXECUTABLE=$RUBY_PREFIX/bin/ruby" >> $CMAKE_CONFIG_PATH
		echo "-DRuby_VERSION=$RUBY_VERSION" >> $CMAKE_CONFIG_PATH
	elif [ "${OPERATIVE_SYSTEM}" = "FreeBSD" ]; then
		# TODO: Enable when Ruby supports other sanitizers
		# if [ $INSTALL_CLANG = 1 ] && { [ $INSTALL_MEMCHECK = 1 ] || [ $INSTALL_ADDRESS_SANITIZER = 1 ] || [ $INSTALL_THREAD_SANITIZER = 1 ] || [ $INSTALL_MEMORY_SANITIZER = 1 ]; }; then
		if [ $INSTALL_CLANG = 1 ] && { [ $INSTALL_MEMCHECK = 1 ] || [ $INSTALL_ADDRESS_SANITIZER = 1 ]; }; then
			# Download Ruby build dependencies
			$SUDO_CMD pkg install -y ruby git gmake bison autoconf automake libyaml gmp openssl

			# Download Ruby source
			git clone --depth 1 --single-branch --branch ruby_3_4 https://github.com/ruby/ruby.git
			cd ruby

			# Build Ruby with instrumentation
			if [ $INSTALL_MEMCHECK = 1 ]; then
				BUILD_FLAGS="--with-valgrind"
				BUILD_CFLAGS=""
				BUILD_LDFLAGS=""
			elif [ $INSTALL_ADDRESS_SANITIZER = 1 ]; then
				export ASAN_OPTIONS="halt_on_error=0:use_sigaltstack=0:detect_leaks=0"
				export UBSAN_OPTIONS="halt_on_error=0:use_sigaltstack=0"
				BUILD_FLAGS=""
				BUILD_CFLAGS="-fsanitize=address -fsanitize=undefined"
				BUILD_LDFLAGS="-fsanitize=address -fsanitize=undefined"
			elif [ $INSTALL_THREAD_SANITIZER = 1 ]; then
				export TSAN_OPTIONS="halt_on_error=0:use_sigaltstack=0"
				BUILD_FLAGS=""
				BUILD_CFLAGS="-fsanitize=thread"
				BUILD_LDFLAGS="-fsanitize=thread"
			elif [ $INSTALL_MEMORY_SANITIZER = 1 ]; then
				export MSAN_OPTIONS="halt_on_error=0:use_sigaltstack=0"
				BUILD_FLAGS=""
				BUILD_CFLAGS="-fsanitize=memory"
				BUILD_LDFLAGS="-fsanitize=memory"
			fi

			./autogen.sh
			mkdir build && cd build
			../configure \
				${BUILD_FLAGS} \
				--enable-shared \
				--enable-debug-env \
				--disable-yjit \
				--disable-install-doc \
				--with-coroutine=${ARCHITECTURE} \
				cflags="${BUILD_CFLAGS} -fno-omit-frame-pointer -DUSE_MN_THREADS=0 -DUSE_RUBY_DEBUG_LOG=1" \
				LDFLAGS="${BUILD_LDFLAGS} -fno-omit-frame-pointer" \
				optflags="-O0" \
				debugflags="-ggdb3" \
				--prefix=/usr/local

			export MAKEFLAGS="--jobs $(sysctl -n hw.ncpu)"
			gmake -j$(sysctl -n hw.ncpu)
			$SUDO_CMD gmake -j$(sysctl -n hw.ncpu) install

			cd ../../..
			rm -rf ./ruby
		else
			$SUDO_CMD pkg install -y ruby
		fi
	fi
}

# NetCore
sub_netcore(){
	echo "configure netcore"
	cd $ROOT_DIR

	if [ "${OPERATIVE_SYSTEM}" = "Linux" ]; then
		if [ "${LINUX_DISTRO}" = "debian" ] || [ "${LINUX_DISTRO}" = "ubuntu" ]; then
			# Debian Stretch
			$SUDO_CMD apt-get update && $SUDO_CMD apt-get $APT_CACHE_CMD install -y --no-install-recommends \
				libc6 libcurl3 libgcc1 libgssapi-krb5-2 libicu57 liblttng-ust0 libssl1.0.2 libstdc++6 libunwind8 libuuid1 zlib1g

			# Install .NET Sdk
			DOTNET_SDK_VERSION=1.1.11
			DOTNET_SDK_DOWNLOAD_URL=https://dotnetcli.blob.core.windows.net/dotnet/Sdk/$DOTNET_SDK_VERSION/dotnet-dev-debian.9-x64.$DOTNET_SDK_VERSION.tar.gz

			wget $DOTNET_SDK_DOWNLOAD_URL -O dotnet.tar.gz
			mkdir -p /usr/share/dotnet
			tar -zxf dotnet.tar.gz -C /usr/share/dotnet
			rm dotnet.tar.gz
			ln -s /usr/share/dotnet/dotnet /usr/bin/dotnet

			# Trigger the population of the local package cache
			mkdir warmup
			cd warmup
			dotnet new
			cd ..
			rm -rf warmup
			rm -rf /tmp/NuGetScratch
		fi
	fi
}

# NetCore 2
sub_netcore2(){
	echo "configure netcore 2"
	cd $ROOT_DIR

	if [ "${OPERATIVE_SYSTEM}" = "Linux" ]; then
		if [ "${LINUX_DISTRO}" = "debian" ] || [ "${LINUX_DISTRO}" = "ubuntu" ]; then
			# Set up repository
			wget https://packages.microsoft.com/config/debian/10/packages-microsoft-prod.deb -O packages-microsoft-prod.deb
			$SUDO_CMD dpkg -i packages-microsoft-prod.deb
			rm packages-microsoft-prod.deb

			# Install .NET Core Sdk
			$SUDO_CMD apt-get update
			$SUDO_CMD apt-get $APT_CACHE_CMD install -y --no-install-recommends apt-transport-https
			$SUDO_CMD apt-get update
			$SUDO_CMD apt-get $APT_CACHE_CMD install -y --no-install-recommends dotnet-sdk-2.2
		fi
	fi
}

# NetCore 5
sub_netcore5(){
	echo "configure netcore 5"
	cd $ROOT_DIR

	if [ "${OPERATIVE_SYSTEM}" = "Linux" ]; then
		if [ "${LINUX_DISTRO}" = "debian" ] || [ "${LINUX_DISTRO}" = "ubuntu" ]; then
			# Set up repository
			wget https://packages.microsoft.com/config/debian/10/packages-microsoft-prod.deb -O packages-microsoft-prod.deb
			$SUDO_CMD dpkg -i packages-microsoft-prod.deb
			rm packages-microsoft-prod.deb

			# Install .NET Core Sdk
			$SUDO_CMD apt-get update
			$SUDO_CMD apt-get $APT_CACHE_CMD install -y --no-install-recommends apt-transport-https
			$SUDO_CMD apt-get update
			$SUDO_CMD apt-get $APT_CACHE_CMD install -y --no-install-recommends dotnet-sdk-5.0
		fi
	fi
}

# NetCore 7
sub_netcore7(){
	echo "configure netcore 7"
	cd $ROOT_DIR

	if [ "${OPERATIVE_SYSTEM}" = "Linux" ]; then
		if [ "${LINUX_DISTRO}" = "debian" ]; then
			# Set up repository
			wget https://packages.microsoft.com/config/debian/11/packages-microsoft-prod.deb -O packages-microsoft-prod.deb
			$SUDO_CMD dpkg -i packages-microsoft-prod.deb
			rm packages-microsoft-prod.deb

			# Install .NET Core Sdk
			$SUDO_CMD apt-get update
			$SUDO_CMD apt-get $APT_CACHE_CMD install -y --no-install-recommends apt-transport-https
			$SUDO_CMD apt-get update
			$SUDO_CMD apt-get $APT_CACHE_CMD install -y --no-install-recommends dotnet-sdk-7.0
		elif [ "${LINUX_DISTRO}" = "ubuntu" ]; then
			UBUNTU_CODENAME=""
			CODENAME_FROM_ARGUMENTS=""

			# Obtain VERSION_CODENAME and UBUNTU_CODENAME (for Ubuntu and its derivatives)
			. /etc/os-release

			case ${LINUX_DISTRO} in
				debian)
					if [ "${VERSION:-}" = "unstable" ] || [ "${VERSION:-}" = "testing" ]; then
						CODENAME="unstable"
					else
						CODENAME="${VERSION_CODENAME}"
					fi
					;;
				*)
					# Ubuntu and its derivatives
					if [ -n "${UBUNTU_CODENAME}" ]; then
						CODENAME="${UBUNTU_CODENAME}"
					fi
					;;
			esac

			if [ "${CODENAME}" = "noble" ]; then
				$SUDO_CMD apt-get install -y --no-install-recommends software-properties-common
				$SUDO_CMD add-apt-repository ppa:dotnet/backports
			fi

			$SUDO_CMD apt-get $APT_CACHE_CMD install -y --no-install-recommends dotnet-sdk-7.0
		elif [ "${LINUX_DISTRO}" = "alpine" ]; then
			$SUDO_CMD apk add --no-cache dotnet7-sdk
		fi
	fi
}

# NetCore 8
sub_netcore8(){
	echo "configure netcore 8"
	cd $ROOT_DIR

	if [ "${OPERATIVE_SYSTEM}" = "Linux" ]; then
		if [ "${ARCHITECTURE}" = "riscv64" ] || [ "${ARCHITECTURE}" = "386" ] || [ "${ARCHITECTURE}" = "armhf" ]; then
			echo "netcore8 has no support for ${ARCHITECTURE}"
			return
		fi
		if [ "${LINUX_DISTRO}" = "debian" ] || [ "${LINUX_DISTRO}" = "ubuntu" ]; then
			wget -O - https://dot.net/v1/dotnet-install.sh | $SUDO_CMD bash -s -- --version 8.0.408 --install-dir /usr/local/bin
		elif [ "${LINUX_DISTRO}" = "alpine" ]; then
			$SUDO_CMD apk add --no-cache dotnet8-sdk
		fi
	fi
}

# V8 Repository
sub_v8repo(){
	echo "configure v8 from repository"
	cd $ROOT_DIR

	if [ "${OPERATIVE_SYSTEM}" = "Linux" ]; then
		$SUDO_CMD apt-get $APT_CACHE_CMD install -y --no-install-recommends software-properties-common

		# V8 5.1
		if [ $INSTALL_V8REPO51 = 1 ]; then
			$SUDO_CMD sh -c "echo \"deb http://ppa.launchpad.net/pinepain/libv8-archived/ubuntu trusty main\" > /etc/apt/sources.list.d/libv851.list"
			$SUDO_CMD sh -c "echo \"deb http://archive.ubuntu.com/ubuntu trusty main\" > /etc/apt/sources.list.d/libicu52.list"
			$SUDO_CMD apt-get update
			$SUDO_CMD apt-get $APT_CACHE_CMD install -y --no-install-recommends --allow-unauthenticated libicu52 libv8-5.1.117 libv8-5.1-dev
		fi

		# V8 5.4
		if [ $INSTALL_V8REPO54 = 1 ]; then
			$SUDO_CMD sh -c "echo \"deb http://ppa.launchpad.net/pinepain/libv8-5.4/ubuntu xenial main\" > /etc/apt/sources.list.d/libv854.list"
			wget http://launchpadlibrarian.net/234847357/libicu55_55.1-7_amd64.deb
			$SUDO_CMD dpkg -i libicu55_55.1-7_amd64.deb
			$SUDO_CMD apt-get update
			$SUDO_CMD apt-get $APT_CACHE_CMD install -y --no-install-recommends --allow-unauthenticated libicu55 libv8-5.4-dev
			$SUDO_CMD rm libicu55_55.1-7_amd64.deb
		fi

		# V8 5.2
		if [ $INSTALL_V8REPO52 = 1 ]; then
			$SUDO_CMD add-apt-repository -y ppa:pinepain/libv8-5.2
			$SUDO_CMD apt-get update
			$SUDO_CMD apt-get $APT_CACHE_CMD install -y --no-install-recommends libicu55 libv8-5.2-dev
		fi

		# V8 5.7
		if [ $INSTALL_V8REPO57 = 1 ]; then
			$SUDO_CMD add-apt-repository -y ppa:pinepain/libv8-5.7
			$SUDO_CMD apt-get update
			$SUDO_CMD apt-get $APT_CACHE_CMD install -y --no-install-recommends libicu55 libv8-5.7-dev
		fi

		# V8 5.8
		if [ $INSTALL_V8REPO58 = 1 ]; then
			$SUDO_CMD sh -c "echo \"deb http://ppa.launchpad.net/pinepain/libv8-archived/ubuntu trusty main\" > /etc/apt/sources.list.d/libv8-archived.list"
			$SUDO_CMD apt-get update
			$SUDO_CMD apt-get $APT_CACHE_CMD -y --no-install-recommends libicu57 libv8-5.8.283 libv8-5.8-dev
		fi
	fi
}

# V8
sub_v8(){
	echo "configure v8"
	cd $ROOT_DIR

	if [ "${OPERATIVE_SYSTEM}" = "Linux" ]; then
		$SUDO_CMD apt-get $APT_CACHE_CMD install -y --no-install-recommends python
		git clone https://chromium.googlesource.com/chromium/tools/depot_tools.git
		export PATH=`pwd`/depot_tools:"$PATH"

		export GYP_DEFINES="snapshot=on linux_use_bundled_gold=0 linux_use_gold_flags=0 component=shared_library"

		fetch v8
		cd v8
		git checkout 5.1-lkgr
		gclient sync

		patch build/all.gyp $ROOT_DIR/nobuildtest.patch
		GYP_DEFINES="snapshot=on linux_use_bundled_gold=0 linux_use_gold_flags=0 component=shared_library" make -j$(getconf _NPROCESSORS_ONLN) library=shared native
	fi
}

# NodeJS
sub_nodejs(){
	echo "configure nodejs"
	cd $ROOT_DIR

	if [ "${OPERATIVE_SYSTEM}" = "Linux" ]; then
		if [ $INSTALL_C = 1 ]; then
			# Required for test source/tests/metacall_node_port_c_lib_test
			INSTALL_LIBGIT2="libgit2-dev"
		else
			INSTALL_LIBGIT2=""
		fi

		if [ "${LINUX_DISTRO}" = "debian" ] || [ "${LINUX_DISTRO}" = "ubuntu" ]; then
			# Note that Python is required for GYP
			$SUDO_CMD apt-get $APT_CACHE_CMD install -y --no-install-recommends python3 g++ make nodejs npm curl $INSTALL_LIBGIT2
		elif [ "${LINUX_DISTRO}" = "alpine" ]; then
			$SUDO_CMD apk add --no-cache python3 g++ make nodejs nodejs-dev npm curl $INSTALL_LIBGIT2

			# Build dependencies (note libexecinfo-dev is not available in Alpine 3.17)
			$SUDO_CMD apk add --no-cache --repository=https://dl-cdn.alpinelinux.org/alpine/v3.16/main linux-headers libexecinfo libexecinfo-dev

			# Build NodeJS shared library
			$SUDO_CMD apk add --no-cache --virtual .build-nodejs-deps \
				git \
				alpine-sdk \
				alpine-conf \
				ccache \
				brotli-dev \
				c-ares-dev \
				icu-dev \
				linux-headers \
				nghttp2-dev \
				openssl-dev \
				samurai \
				zlib-dev

			# Fix to a lower Python version (3.9) in order avoid conflicts with Python dependency of Clang from C Loader
			$SUDO_CMD apk add --no-cache --virtual .build-nodejs-python-deps --repository=https://dl-cdn.alpinelinux.org/alpine/v3.15/main \
				python3=3.9.16-r0 \
				py3-jinja2=3.0.1-r0

			git clone --depth 1 --branch v3.17.3 https://git.alpinelinux.org/aports
			cd aports/main/nodejs
			sed -i 's/--shared-brotli\ \\/--shared \\\n		--shared-brotli\ \\/g' APKBUILD
			if [ "$SUDO_CMD" = "" ]; then
				ABUILD_ROOT=-F
			else
				ABUILD_ROOT=
			fi
			echo "abuild-key" | abuild-keygen -a
			$SUDO_CMD cp abuild-key.pub /etc/apk/keys
			$SUDO_CMD abuild $ABUILD_ROOT checksum
			$SUDO_CMD abuild $ABUILD_ROOT || true
			cp pkg/nodejs/usr/bin/node /usr/bin/node
			cp src/node-v18.14.2/out/Release/lib/libnode.so.108 /usr/lib/.
			cd ../../..
			rm -rf aports
			$SUDO_CMD apk del .build-nodejs-deps
			$SUDO_CMD apk del .build-nodejs-python-deps
		fi
	elif [ "${OPERATIVE_SYSTEM}" = "Darwin" ]; then
		# Install NodeJS (required for source build or NPM itself)
		brew install node@22
		# Make node 22 the default
		brew link node@22 --force --overwrite
		# Execute post install scripts
		brew postinstall node@22
		# Define node location
		NODE_PREFIX=$(brew --prefix node@22)

		# Configure NodeJS paths
		mkdir -p "$ROOT_DIR/build"
		CMAKE_CONFIG_PATH="$ROOT_DIR/build/CMakeConfig.txt"

		# Configure NPM path
		echo "-DNPM_ROOT=$NODE_PREFIX/bin" >> $CMAKE_CONFIG_PATH

		# Make npm available for subsequent calls
		export PATH="$NODE_PREFIX/bin:$PATH"

		# Build either using pre-compiled binaries or building node from source
		if [ -z "${NodeJS_BUILD_FROM_SOURCE:-}" ]; then
			# Define node location
			NODE_PREFIX="$ROOT_DIR/build"
			# Install NodeJS
			wget -qO- https://github.com/metacall/libnode/releases/download/v22.9.0/libnode-${ARCHITECTURE}-macos.tar.xz | tar xvJ -C $NODE_PREFIX
			# Configure NodeJS path
			echo "-DNodeJS_EXECUTABLE=$NODE_PREFIX/node" >> $CMAKE_CONFIG_PATH
			echo "-DNodeJS_LIBRARY=$NODE_PREFIX/libnode.dylib" >> $CMAKE_CONFIG_PATH
		else
			# Include binaries into PATH
			export PATH="$NODE_PREFIX/bin:$PATH"
			# Define executable path
			echo "-DNodeJS_EXECUTABLE=$NODE_PREFIX/bin/node" >> $CMAKE_CONFIG_PATH
		fi

		if [ $INSTALL_C = 1 ]; then
			# Required for test source/tests/metacall_node_port_c_lib_test
			brew install libgit2@1.8
			brew link libgit2@1.8 --force --overwrite
		fi
	elif [ "${OPERATIVE_SYSTEM}" = "FreeBSD" ]; then
		$SUDO_CMD pkg install -y node22 npm-node22 python3 gmake
		NODE_VERSION=$(node --version | sed 's/v//')
		fetch -o /tmp/node-v${NODE_VERSION}.tar.gz https://nodejs.org/dist/v${NODE_VERSION}/node-v${NODE_VERSION}.tar.gz
		tar xzf /tmp/node-v${NODE_VERSION}.tar.gz -C /tmp
		# TODO: Dirty fix, review or delete this
		sed -i '' '/ASSERT_TRIVIALLY_COPYABLE(T);/d' /tmp/node-v${NODE_VERSION}/deps/v8/src/base/small-vector.h
		cd /tmp/node-v${NODE_VERSION}
		CC=cc CXX=c++ ./configure --shared
		gmake -j$(sysctl -n hw.ncpu)
		$SUDO_CMD cp out/Release/obj.target/libnode.so.* /usr/local/lib/
		$SUDO_CMD ln -sf libnode.so.127 /usr/local/lib/libnode.so
		cd $ROOT_DIR
		rm -rf /tmp/node-v${NODE_VERSION} /tmp/node-v${NODE_VERSION}.tar.gz
		mkdir -p "$ROOT_DIR/build"
		CMAKE_CONFIG_PATH="$ROOT_DIR/build/CMakeConfig.txt"
		echo "-DNodeJS_EXECUTABLE=/usr/local/bin/node" >> $CMAKE_CONFIG_PATH
	fi
}

# TypeScript
sub_typescript(){
	echo "configure typescript"

	if [ "${OPERATIVE_SYSTEM}" = "Linux" ]; then
		# Install React dependencies in order to run the tests
		$SUDO_CMD npm i react@latest -g
		$SUDO_CMD npm i react-dom@latest -g
	elif [ "${OPERATIVE_SYSTEM}" = "Darwin" ]; then
		# Install React dependencies in order to run the tests
		npm i react@latest -g
		npm i react-dom@latest -g
	fi
}

# File
sub_file(){
	echo "configure file"
}

# RPC
sub_rpc(){
	echo "configure rpc"
	cd $ROOT_DIR

	if [ "${OPERATIVE_SYSTEM}" = "Linux" ]; then
		if [ "${LINUX_DISTRO}" = "debian" ] || [ "${LINUX_DISTRO}" = "ubuntu" ]; then
			if [ $INSTALL_MEMORY_SANITIZER = 1 ]; then
				# cURL must be instrumented, otherwise MSan reports false positives in libcurl, tests only use plain HTTP so SSL is disabled
				CURL_VERSION=$(apt-cache show libcurl4-openssl-dev | grep ^Version | head -n 1 | awk '{print $2}' | sed -e 's/^[0-9]*://' -e 's/-.*//')
				git clone --depth=1 --single-branch --branch "curl-$(echo "${CURL_VERSION}" | tr '.' '_')" https://github.com/curl/curl.git
				cd curl
				CC="${CC}" CFLAGS="-fsanitize=memory -fsanitize-recover=memory -fsanitize-memory-track-origins=2 -fno-omit-frame-pointer -g -O1" LDFLAGS="-fsanitize=memory" \
					cmake -B build -S . \
						-DCMAKE_BUILD_TYPE=Debug \
						-DCMAKE_DEBUG_POSTFIX= \
						-DCMAKE_INSTALL_PREFIX=/usr/local/msan \
						-DCMAKE_INSTALL_LIBDIR=lib \
						-DBUILD_SHARED_LIBS=ON \
						-DBUILD_CURL_EXE=OFF \
						-DBUILD_TESTING=OFF \
						-DCURL_ENABLE_SSL=OFF \
						-DCURL_ZLIB=OFF \
						-DCURL_BROTLI=OFF \
						-DCURL_ZSTD=OFF \
						-DUSE_NGHTTP2=OFF \
						-DUSE_LIBIDN2=OFF \
						-DCURL_USE_LIBPSL=OFF \
						-DCURL_USE_LIBSSH2=OFF \
						-DCURL_DISABLE_LDAP=ON
				cmake --build build -j$(nproc)
				$SUDO_CMD cmake --install build
				cd ..
				rm -rf ./curl
			else
				# Install development files and documentation for libcurl (OpenSSL flavour)
				$SUDO_CMD apt-get $APT_CACHE_CMD install -y --no-install-recommends libcurl4-openssl-dev
			fi
		elif [ "${LINUX_DISTRO}" = "alpine" ]; then
			$SUDO_CMD apk add --no-cache curl-dev
		fi
	elif [ "${OPERATIVE_SYSTEM}" = "Darwin" ]; then
		brew install curl
	elif [ "${OPERATIVE_SYSTEM}" = "FreeBSD" ]; then
		$SUDO_CMD pkg install -y curl
	fi
}

# WebAssembly
sub_wasm(){
	echo "configure webassembly"

	if [ "${OPERATIVE_SYSTEM}" = "Linux" ]; then
		if [ "${ARCHITECTURE}" = "armhf" ] || [ "${ARCHITECTURE}" = "386" ] || [ "${ARCHITECTURE}" = "ppc64le" ] || [ "${ARCHITECTURE}" = "riscv64" ]; then
			echo "wasmtime has no support for ${ARCHITECTURE}"
			return
		fi
		if [ "${LINUX_DISTRO}" = "alpine" ]; then
			$SUDO_CMD apk add --no-cache --repository=https://dl-cdn.alpinelinux.org/alpine/edge/testing wasmtime libwasmtime
		fi
	elif [ "${OPERATIVE_SYSTEM}" = "Darwin" ]; then
		brew install wasmtime
	elif [ "${OPERATIVE_SYSTEM}" = "FreeBSD" ]; then
		$SUDO_CMD pkg install -y libwasmtime
	fi
}

# Java
sub_java(){
	echo "configure java"

	if [ "${OPERATIVE_SYSTEM}" = "Linux" ]; then
		if [ "${LINUX_DISTRO}" = "debian" ] || [ "${LINUX_DISTRO}" = "ubuntu" ]; then
			$SUDO_CMD apt-get $APT_CACHE_CMD install -y --no-install-recommends default-jdk default-jre
		elif [ "${LINUX_DISTRO}" = "alpine" ]; then
			$SUDO_CMD apk add --no-cache openjdk8 openjdk8-jre
		fi
	elif [ "${OPERATIVE_SYSTEM}" = "Darwin" ]; then
		brew install openjdk@17
		sudo ln -sfn $(brew --prefix openjdk@17)/libexec/openjdk.jdk /Library/Java/JavaVirtualMachines/openjdk-17.jdk
		JAVA_PREFIX=$(/usr/libexec/java_home -v 17)
		mkdir -p "$ROOT_DIR/build"
		CMAKE_CONFIG_PATH="$ROOT_DIR/build/CMakeConfig.txt"
		echo "-DJAVA_HOME=$JAVA_PREFIX" >> $CMAKE_CONFIG_PATH
		echo "-DJAVA_INCLUDE_PATH=$JAVA_PREFIX/include" >> $CMAKE_CONFIG_PATH
		echo "-DJAVA_INCLUDE_PATH2=$JAVA_PREFIX/include/darwin" >> $CMAKE_CONFIG_PATH
		echo "-DJAVA_AWT_INCLUDE_PATH=$JAVA_PREFIX/include" >> $CMAKE_CONFIG_PATH
	elif [ "${OPERATIVE_SYSTEM}" = "FreeBSD" ]; then
		$SUDO_CMD pkg install -y openjdk17
		mkdir -p "$ROOT_DIR/build"
		CMAKE_CONFIG_PATH="$ROOT_DIR/build/CMakeConfig.txt"
		echo "-DJAVA_HOME=/usr/local/openjdk17" >> $CMAKE_CONFIG_PATH
		echo "-DJAVA_INCLUDE_PATH=/usr/local/openjdk17/include" >> $CMAKE_CONFIG_PATH
		echo "-DJAVA_INCLUDE_PATH2=/usr/local/openjdk17/include/freebsd" >> $CMAKE_CONFIG_PATH
		echo "-DJAVA_AWT_INCLUDE_PATH=/usr/local/openjdk17/include" >> $CMAKE_CONFIG_PATH
	fi
}

# C
sub_c(){
	echo "configure c"
	cd $ROOT_DIR

	if [ "${OPERATIVE_SYSTEM}" = "Linux" ]; then
		if [ "${LINUX_DISTRO}" = "debian" ] || [ "${LINUX_DISTRO}" = "ubuntu" ]; then
			$SUDO_CMD apt-get install -y --no-install-recommends libffi-dev libclang-dev
		elif [ "${LINUX_DISTRO}" = "alpine" ]; then
			$SUDO_CMD apk add --no-cache libffi-dev
			$SUDO_CMD apk add --no-cache --repository=https://dl-cdn.alpinelinux.org/alpine/v3.16/main clang-libs=13.0.1-r1 clang-dev=13.0.1-r1
		fi
	elif [ "${OPERATIVE_SYSTEM}" = "Darwin" ]; then
		LLVM_VERSION_STRING=17
		brew install libffi
		brew install llvm@$LLVM_VERSION_STRING
		brew link llvm@$LLVM_VERSION_STRING --force --overwrite
		mkdir -p "$ROOT_DIR/build"
		CMAKE_CONFIG_PATH="$ROOT_DIR/build/CMakeConfig.txt"
		LIBCLANG_PREFIX=$(brew --prefix llvm@$LLVM_VERSION_STRING)
		echo "-DLibClang_INCLUDE_DIR=${LIBCLANG_PREFIX}/include" >> $CMAKE_CONFIG_PATH
		echo "-DLibClang_LIBRARY=${LIBCLANG_PREFIX}/lib/libclang.dylib" >> $CMAKE_CONFIG_PATH
		echo "-DLibClang_CMAKE_DEBUG=ON" >> $CMAKE_CONFIG_PATH
	elif [ "${OPERATIVE_SYSTEM}" = "FreeBSD" ]; then
		LLVM_VERSION_STRING=19
		$SUDO_CMD pkg install -y libffi llvm${LLVM_VERSION_STRING} gcc
		mkdir -p "$ROOT_DIR/build"
		CMAKE_CONFIG_PATH="$ROOT_DIR/build/CMakeConfig.txt"
		echo "-DLibClang_INCLUDE_DIR=/usr/local/llvm${LLVM_VERSION_STRING}/include" >> $CMAKE_CONFIG_PATH
		echo "-DLibClang_LIBRARY=/usr/local/llvm${LLVM_VERSION_STRING}/lib/libclang.so" >> $CMAKE_CONFIG_PATH
	fi
}

# Cobol
sub_cobol(){
	echo "configure cobol"

	if [ "${OPERATIVE_SYSTEM}" = "Linux" ]; then
		if [ "${LINUX_DISTRO}" = "debian" ]; then
			$SUDO_CMD apt-get $APT_CACHE_CMD install -y --no-install-recommends gnucobol
		elif [ "${LINUX_DISTRO}" = "ubuntu" ]; then
			$SUDO_CMD apt-get $APT_CACHE_CMD install -y --no-install-recommends gnucobol4
		elif [ "${LINUX_DISTRO}" = "alpine" ]; then
			$SUDO_CMD apk add --no-cache --virtual .build-cobol-deps build-base tar libaio libnsl libc6-compat binutils abuild make gcc gmp-dev db-dev libxml2-dev ncurses-dev

			# Install gnucobol
			wget https://sourceforge.net/projects/gnucobol/files/gnucobol/3.1/gnucobol-3.1-rc1.tar.gz/download -O gnucobol-3.1-rc1.tar.gz
			tar xvfz gnucobol-3.1-rc1.tar.gz
			cd gnucobol-3.1-rc1
			./configure
			make -j$(getconf _NPROCESSORS_ONLN)
			make install
			cd ..
			rm -rf gnucobol-3.1-rc1 gnucobol-3.1-rc1.tar.gz

			# Clean build deps
			$SUDO_CMD apk del .build-cobol-deps

			# Runtime deps
			$SUDO_CMD apk add --no-cache db ncurses
		fi
	elif [ "${OPERATIVE_SYSTEM}" = "Darwin" ]; then
		brew install gnucobol
		mkdir -p "$ROOT_DIR/build"
		CMAKE_CONFIG_PATH="$ROOT_DIR/build/CMakeConfig.txt"
		COBOL_PREFIX=$(brew --prefix gnucobol)
		echo "-DCOBOL_EXECUTABLE=${COBOL_PREFIX}/bin/cobc" >> $CMAKE_CONFIG_PATH
		echo "-DCOBOL_INCLUDE_DIR=${COBOL_PREFIX}/include" >> $CMAKE_CONFIG_PATH
		echo "-DCOBOL_LIBRARY=${COBOL_PREFIX}/lib/libcob.dylib" >> $CMAKE_CONFIG_PATH
	elif [ "${OPERATIVE_SYSTEM}" = "FreeBSD" ]; then
		$SUDO_CMD pkg install -y gnucobol
		mkdir -p "$ROOT_DIR/build"
		CMAKE_CONFIG_PATH="$ROOT_DIR/build/CMakeConfig.txt"
		echo "-DCOBOL_EXECUTABLE=/usr/local/bin/cobc" >> $CMAKE_CONFIG_PATH
		echo "-DCOBOL_INCLUDE_DIR=/usr/local/include" >> $CMAKE_CONFIG_PATH
		echo "-DCOBOL_LIBRARY=/usr/local/lib/libcob.so" >> $CMAKE_CONFIG_PATH
	fi
}

# Go
sub_go(){
	echo "configure go"
	cd $ROOT_DIR

	if [ "${OPERATIVE_SYSTEM}" = "Linux" ]; then
		if [ "${LINUX_DISTRO}" = "debian" ] || [ "${LINUX_DISTRO}" = "ubuntu" ]; then
			$SUDO_CMD apt-get $APT_CACHE_CMD install -y --no-install-recommends golang
		elif [ "${LINUX_DISTRO}" = "alpine" ]; then
			$SUDO_CMD apk add --no-cache go
		fi
	elif [ "${OPERATIVE_SYSTEM}" = "Darwin" ]; then
		brew install go
	elif [ "${OPERATIVE_SYSTEM}" = "FreeBSD" ]; then
		$SUDO_CMD pkg install -y go
	fi
}

# Rust
sub_rust(){
	echo "configure rust"
	cd $ROOT_DIR

	if [ "${OPERATIVE_SYSTEM}" = "Linux" ]; then
		if [ "${LINUX_DISTRO}" = "debian" ] || [ "${LINUX_DISTRO}" = "ubuntu" ]; then
			if [ "${ARCHITECTURE}" != "amd64" ]; then
				# TODO: Implement more architectures
				echo "rust has no support for ${ARCHITECTURE}"
				return
			fi

			# TODO: Review this
			# if [ "${LINUX_DISTRO}" = "debian" ] || [ "${LINUX_DISTRO}" = "ubuntu" ]; then
			# 	$SUDO_CMD apt-get $APT_CACHE_CMD install -y --no-install-recommends curl autoconf automake
			# elif [ "${LINUX_DISTRO}" = "alpine" ]; then
			# 	$SUDO_CMD apk add --no-cache curl musl-dev linux-headers libgcc
			# fi

			. /etc/os-release

			RUST_DISTRO="${VERSION_CODENAME}"
			DEV_PACKAGE="rust-toolchain-dev-${RUST_DISTRO}-${ARCHITECTURE}.tar.gz"
			RUST_RELEASE_URL="https://github.com/metacall/rust-toolchain/releases/download/v0.0.5"

			wget -qO- "${RUST_RELEASE_URL}/${DEV_PACKAGE}" | $SUDO_CMD tar -xzf - -C /

			rustc -Vv
			cargo -V
			cargo clippy --version
			rustfmt --version
		elif [ "${LINUX_DISTRO}" = "alpine" ]; then
			# TODO:
			echo "alpine not implemented"
			return
		fi
	elif [ "${OPERATIVE_SYSTEM}" = "Darwin" ]; then
		# TODO:
		echo "darwin not implemented"
		return
	elif [ "${OPERATIVE_SYSTEM}" = "FreeBSD" ]; then
		# TODO:
		echo "freebsd not implemented"
		return
	fi
}

# Lua
sub_lua(){
	echo "configure lua"
	cd $ROOT_DIR

	if [ "${OPERATIVE_SYSTEM}" = "Linux" ]; then
		if [ "${LINUX_DISTRO}" = "debian" ] || [ "${LINUX_DISTRO}" = "ubuntu" ]; then
			$SUDO_CMD apt-get $APT_CACHE_CMD install -y --no-install-recommends libluajit-5.1-dev
		elif [ "${LINUX_DISTRO}" = "alpine" ]; then
			$SUDO_CMD apk add --no-cache luajit-dev
		fi
	elif [ "${OPERATIVE_SYSTEM}" = "Darwin" ]; then
		brew install luajit
	elif [ "${OPERATIVE_SYSTEM}" = "FreeBSD" ]; then
		$SUDO_CMD pkg install -y luajit
	fi
}

# Pack
sub_pack(){
	echo "configure pack"
	cd $ROOT_DIR

	if [ "${OPERATIVE_SYSTEM}" = "Linux" ]; then
		if [ "${LINUX_DISTRO}" = "debian" ] || [ "${LINUX_DISTRO}" = "ubuntu" ]; then
			$SUDO_CMD apt-get $APT_CACHE_CMD install -y --no-install-recommends rpm
		elif [ "${LINUX_DISTRO}" = "alpine" ]; then
			$SUDO_CMD apk add --no-cache rpm
		fi
	fi
}

# Coverage
sub_coverage(){
	echo "configure coverage"
	cd $ROOT_DIR

	if [ "${OPERATIVE_SYSTEM}" = "Linux" ]; then
		if [ "${LINUX_DISTRO}" = "debian" ] || [ "${LINUX_DISTRO}" = "ubuntu" ]; then
			$SUDO_CMD apt-get install -y --no-install-recommends lcov python3 python3-pip
		elif [ "${LINUX_DISTRO}" = "alpine" ]; then
			$SUDO_CMD apk add --no-cache lcov python3 py3-pip
		fi

		PIP_BREAK_SYSTEM_PACKAGES=`python3 -c 'import sys; sys.version_info.major >= 3 and sys.version_info.minor >= 11 and print("--break-system-packages", end="")'`

		# Use the same gcovr JSON format as Homebrew and MSYS2.
		pip3 install ${PIP_BREAK_SYSTEM_PACKAGES} gcovr==8.9
	elif [ "${OPERATIVE_SYSTEM}" = "Darwin" ]; then
		brew install gcovr

		# CTest expects gcov's wording for files with no executable lines.
		mkdir -p "$ROOT_DIR/build/coverage-tools"
		cat > "$ROOT_DIR/build/coverage-tools/gcov" <<-'EOF'
		#!/usr/bin/env bash
		set -o pipefail
		xcrun llvm-cov gcov "$@" | sed 's/^Lines executed:nan% of 0$/No executable lines/'
		EOF
		chmod +x "$ROOT_DIR/build/coverage-tools/gcov"
		echo 'export GCOV="$PWD/coverage-tools/gcov"' >> "$ROOT_DIR/build/.env"
		CMAKE_CONFIG_PATH="$ROOT_DIR/build/CMakeConfig.txt"
		echo "-DCOVERAGE_COMMAND=$ROOT_DIR/build/coverage-tools/gcov" >> "$CMAKE_CONFIG_PATH"
		echo "-DCOVERAGE_EXTRA_FLAGS=-x" >> "$CMAKE_CONFIG_PATH"
	elif [ "${OPERATIVE_SYSTEM}" = "MinGW" ]; then
		pacman -S --needed --noconfirm "${MINGW_PACKAGE_PREFIX}-gcovr"

		mkdir -p "$ROOT_DIR/build"
		CMAKE_CONFIG_PATH="$ROOT_DIR/build/CMakeConfig.txt"
		echo "-DCOVERAGE_EXTRA_FLAGS=-x" >> "$CMAKE_CONFIG_PATH"
	fi
}

# Memcheck
sub_memcheck(){
	echo "configure memcheck"
	cd $ROOT_DIR

	if [ "${OPERATIVE_SYSTEM}" = "Linux" ]; then
		if [ "${LINUX_DISTRO}" = "debian" ] || [ "${LINUX_DISTRO}" = "ubuntu" ]; then
			$SUDO_CMD apt-get $APT_CACHE_CMD install -y --no-install-recommends valgrind
		fi
	fi
}

# Clang Compiler
sub_clang(){
	echo "configure clang"
	cd $ROOT_DIR

	if [ "${OPERATIVE_SYSTEM}" = 'Linux' ]; then
		if [ "${LINUX_DISTRO}" = "debian" ] || [ "${LINUX_DISTRO}" = "ubuntu" ]; then
			$SUDO_CMD apt-get $APT_CACHE_CMD install -y --no-install-recommends clang libclang-rt-dev llvm

			# Set Clang as default compiler
			export CC="/usr/bin/clang"
			export CXX="/usr/bin/clang++"
			$SUDO_CMD update-alternatives --install /usr/bin/cc cc $CC 100
			$SUDO_CMD update-alternatives --install /usr/bin/c++ c++ $CXX 100
		fi
	elif [ "${OPERATIVE_SYSTEM}" = "FreeBSD" ]; then
		# Set Clang as default compiler (it comes preinstalled by default)
		export CC="/usr/bin/clang"
		export CXX="/usr/bin/clang++"
	fi
}

# Clang Compiler with Memory Sanitizer
sub_clang_msan(){
	echo "configure clang msan"
	cd $ROOT_DIR

	if [ "${OPERATIVE_SYSTEM}" = 'Linux' ]; then
		if [ "${LINUX_DISTRO}" = "debian" ] || [ "${LINUX_DISTRO}" = "ubuntu" ]; then
			$SUDO_CMD apt-get $APT_CACHE_CMD install -y --no-install-recommends \
				clang lld libclang-rt-dev llvm-dev \
				build-essential cmake ninja-build git ca-certificates \
				python3 python3-dev
		fi

		# Compile clang with memory sanitizer
		mkdir -p /tmp/msan

		# Detect installed clang major.minor.patch version from apt package
		CLANG_VERSION="$(clang --version | sed -n 's/.*clang version \([0-9.]*\).*/\1/p' | head -n1)"

		# Download matching LLVM source tree
		git clone --depth=1 -b "llvmorg-${CLANG_VERSION}" https://github.com/llvm/llvm-project /tmp/msan/llvm-project

		# Newer linux-libc-dev does not ship linux/scc.h anymore, remove it from compiler-rt (the scc sizes are unused)
		sed -i -e '/#include <linux\/scc.h>/d' -e '/struct_scc_/d' \
			/tmp/msan/llvm-project/compiler-rt/lib/sanitizer_common/sanitizer_platform_limits_posix.cpp \
			/tmp/msan/llvm-project/compiler-rt/lib/sanitizer_common/sanitizer_platform_limits_posix.h

		# Stage 1: rebuild clang matching distro version
		# Install into /usr to override existing system clang
		cmake \
			-G Ninja \
			-B /tmp/msan/clang_build/ \
			-S /tmp/msan/llvm-project/llvm \
			-DLLVM_ENABLE_PROJECTS="clang;compiler-rt" \
			-DCMAKE_BUILD_TYPE=Release \
			-DLLVM_TARGETS_TO_BUILD=Native \
			-DCMAKE_INSTALL_PREFIX=/usr

		ninja -C /tmp/msan/clang_build/ -j$(nproc)
		$SUDO_CMD ninja -C /tmp/msan/clang_build/ install

		# Stage 2: build libc++ with MSan using rebuilt clang
		cmake \
			-G Ninja \
			-B /tmp/msan/cxx_build/ \
			-S /tmp/msan/llvm-project/runtimes \
			-DLLVM_ENABLE_RUNTIMES="libcxx;libcxxabi;libunwind" \
			-DCMAKE_BUILD_TYPE=Release \
			-DLLVM_USE_SANITIZER=MemoryWithOrigins \
			-DCMAKE_C_COMPILER=/usr/bin/clang \
			-DCMAKE_CXX_COMPILER=/usr/bin/clang++ \
			-DLLVM_TARGETS_TO_BUILD=Native \
			-DLLVM_ENABLE_PER_TARGET_RUNTIME_DIR=OFF \
			-DLIBCXXABI_USE_LLVM_UNWINDER=OFF \
			-DLLVM_INCLUDE_TESTS=OFF \
			-DCMAKE_INSTALL_PREFIX=/usr

		ninja -C /tmp/msan/cxx_build/ -j$(nproc)
		$SUDO_CMD ninja -C /tmp/msan/cxx_build/ install

		rm -rf /tmp/msan

		# Set Clang as default compiler
		export CC="/usr/bin/clang"
		export CXX="/usr/bin/clang++"

		if [ "${LINUX_DISTRO}" = "debian" ] || [ "${LINUX_DISTRO}" = "ubuntu" ]; then
			$SUDO_CMD update-alternatives --install /usr/bin/cc cc $CC 100
			$SUDO_CMD update-alternatives --install /usr/bin/c++ c++ $CXX 100
		fi
	fi
}

# Clang format
sub_clang_format(){
	echo "configure clang format"
	cd $ROOT_DIR

	# Keep it in sync with FORMAT_CLANG_FORMAT_VERSION in cmake/Format.cmake
	LLVM_VERSION_STRING=21

	if [ "${OPERATIVE_SYSTEM}" = "Linux" ]; then
		if [ "${LINUX_DISTRO}" = "debian" ] || [ "${LINUX_DISTRO}" = "ubuntu" ]; then
			$SUDO_CMD apt-get update

			# Use the package of the distribution if available, otherwise add the LLVM repository
			# (i.e: Debian bookworm, trixie or Ubuntu jammy, noble do not provide this version)
			if ! apt-cache policy clang-format-${LLVM_VERSION_STRING} 2>/dev/null | grep "Candidate:" | grep -qv "(none)"; then
				UBUNTU_CODENAME=""
				VERSION_ID=""

				# Obtain VERSION_ID, VERSION_CODENAME and UBUNTU_CODENAME (for Ubuntu and its derivatives)
				. /etc/os-release

				case ${LINUX_DISTRO} in
					debian)
						if [ -z "${VERSION_ID}" ]; then
							# Debian testing and unstable do not define VERSION_ID, they do not provide this
							# version and the LLVM repository builds for unstable are not installable anymore
							echo "Error: clang-format ${LLVM_VERSION_STRING} is not available in this Debian version, use docker or podman instead (see cmake/Format.cmake)"
							exit 1
						fi

						# Debian stable release
						CODENAME="${VERSION_CODENAME}"
						LINKNAME="-${CODENAME}"
						;;
					*)
						# Ubuntu and its derivatives
						CODENAME="${UBUNTU_CODENAME:-${VERSION_CODENAME}}"
						LINKNAME="-${CODENAME}"
						;;
				esac

				$SUDO_CMD apt-get $APT_CACHE_CMD install -y --no-install-recommends wget ca-certificates
				wget -qO- https://apt.llvm.org/llvm-snapshot.gpg.key | $SUDO_CMD tee /etc/apt/trusted.gpg.d/apt.llvm.org.asc > /dev/null
				echo "deb http://apt.llvm.org/${CODENAME}/ llvm-toolchain${LINKNAME}-${LLVM_VERSION_STRING} main" | $SUDO_CMD tee /etc/apt/sources.list.d/llvm-toolchain-${LLVM_VERSION_STRING}.list > /dev/null
				$SUDO_CMD apt-get update
			fi

			# It is installed as clang-format-<version>, cmake/FindClangFormat.cmake searches it by that name
			if ! $SUDO_CMD apt-get $APT_CACHE_CMD install -y --no-install-recommends clang-format-${LLVM_VERSION_STRING}; then
				echo "Error: clang-format ${LLVM_VERSION_STRING} could not be installed, use docker or podman instead (see cmake/Format.cmake)"
				exit 1
			fi
		elif [ "${LINUX_DISTRO}" = "alpine" ]; then
			# Available since Alpine 3.23, it is installed in /usr/lib/llvm<version>/bin
			if ! $SUDO_CMD apk add --no-cache clang${LLVM_VERSION_STRING}-extra-tools; then
				echo "Error: clang-format ${LLVM_VERSION_STRING} is not available in this Alpine version, use docker or podman instead (see cmake/Format.cmake)"
				exit 1
			fi
		fi
	elif [ "${OPERATIVE_SYSTEM}" = "FreeBSD" ]; then
		# It is installed in /usr/local/llvm<version>/bin
		$SUDO_CMD pkg install -y llvm${LLVM_VERSION_STRING}
	fi
}

# Backtrace (this only improves stack traces verbosity but backtracing is enabled by default)
sub_backtrace(){
	echo "configure backtrace"
	cd $ROOT_DIR

	if [ "${OPERATIVE_SYSTEM}" = "Linux" ]; then
		if [ "${LINUX_DISTRO}" = "debian" ] || [ "${LINUX_DISTRO}" = "ubuntu" ]; then
			$SUDO_CMD apt-get install -y --no-install-recommends libdw-dev
		elif [ "${LINUX_DISTRO}" = "alpine" ]; then
			$SUDO_CMD apk add --no-cache binutils-dev
		fi
	elif [ "${OPERATIVE_SYSTEM}" = "Darwin" ]; then
		brew install dwarfutils
		brew install libelf
		mkdir -p "$ROOT_DIR/build"
		CMAKE_CONFIG_PATH="$ROOT_DIR/build/CMakeConfig.txt"
		LIBDWARD_PREFIX=$(brew --prefix dwarfutils)
		LIBELF_PREFIX=$(brew --prefix libelf)
		echo "-DLIBDWARF_INCLUDE_DIR=${LIBDWARD_PREFIX}/include" >> $CMAKE_CONFIG_PATH
		echo "-DLIBELF_LIBRARY=${LIBELF_PREFIX}/lib/libelf.a" >> $CMAKE_CONFIG_PATH
		echo "-DLIBELF_INCLUDE_DIR=${LIBELF_PREFIX}/include" >> $CMAKE_CONFIG_PATH
	elif [ "${OPERATIVE_SYSTEM}" = "FreeBSD" ]; then
		# TODO: Apparently backward-cpp does not support FreeBSD
		$SUDO_CMD pkg install -y libdwarf libelf libunwind
	fi
}

# Sandbox (this provides sandboxing features in Linux through BFS filters with libseccomp)
sub_sandbox(){
	echo "configure sandbox"
	cd $ROOT_DIR

	if [ "${OPERATIVE_SYSTEM}" = "Linux" ]; then
		if [ "${LINUX_DISTRO}" = "debian" ] || [ "${LINUX_DISTRO}" = "ubuntu" ]; then
			$SUDO_CMD apt-get install -y --no-install-recommends libseccomp-dev
		elif [ "${LINUX_DISTRO}" = "alpine" ]; then
			$SUDO_CMD apk add --no-cache libseccomp-dev
		fi
	fi
}

# Android (dependencies for cross-compiling for Android)
sub_android(){
	echo "configure android"
	cd $ROOT_DIR

	if [ "${OPERATIVE_SYSTEM}" = "Linux" ]; then
		if [ "${LINUX_DISTRO}" = "debian" ] || [ "${LINUX_DISTRO}" = "ubuntu" ]; then
			# TODO: We should install Android NDK and Java but it's done through GitHub Actions
			$SUDO_CMD apt-get install -y --no-install-recommends ninja-build
		fi
	fi
}

# Install
sub_install(){
	if [ $APT_CACHE = 1 ]; then
		if [ "${OPERATIVE_SYSTEM}" = "Linux" ]; then
			APT_CACHE_CMD=-o dir::cache::archives="$APT_CACHE_DIR"
		fi
	fi

	# Install build dependencies first
	if [ $INSTALL_BASE = 1 ]; then
		sub_base
	fi
	if [ $INSTALL_CLANG = 1 ]; then
		sub_clang
	fi
	if [ $INSTALL_CLANG_MSAN = 1 ]; then
		sub_clang_msan
	fi
	if [ $INSTALL_MEMCHECK = 1 ]; then
		sub_memcheck
	fi
	if [ $INSTALL_ANDROID = 1 ]; then
		sub_android
	fi

	# Install runtime dependencies
	if [ $INSTALL_PYTHON = 1 ]; then
		sub_python
	fi
	if [ $INSTALL_RUBY = 1 ]; then
		sub_ruby
	fi
	if [ $INSTALL_NETCORE = 1 ]; then
		sub_netcore
	fi
	if [ $INSTALL_NETCORE2 = 1 ]; then
		sub_netcore2
	fi
	if [ $INSTALL_NETCORE5 = 1 ]; then
		sub_netcore5
	fi
	if [ $INSTALL_NETCORE7 = 1 ]; then
		sub_netcore7
	fi
	if [ $INSTALL_NETCORE8 = 1 ]; then
		sub_netcore8
	fi
	if [ $INSTALL_V8 = 1 ]; then
		sub_v8
	fi
	if [ $INSTALL_V8REPO = 1 ]; then
		sub_v8repo
	fi
	if [ $INSTALL_NODEJS = 1 ]; then
		sub_nodejs
	fi
	if [ $INSTALL_TYPESCRIPT = 1 ]; then
		sub_typescript
	fi
	if [ $INSTALL_FILE = 1 ]; then
		sub_file
	fi
	if [ $INSTALL_RPC = 1 ]; then
		sub_rpc
	fi
	if [ $INSTALL_WASM = 1 ]; then
		sub_wasm
	fi
	if [ $INSTALL_JAVA = 1 ]; then
		sub_java
	fi
	if [ $INSTALL_C = 1 ]; then
		sub_c
	fi
	if [ $INSTALL_COBOL = 1 ]; then
		sub_cobol
	fi
	if [ $INSTALL_GO = 1 ]; then
		sub_go
	fi
	if [ $INSTALL_RUST = 1 ]; then
		sub_rust
	fi
	if [ $INSTALL_LUA = 1 ]; then
		sub_lua
	fi
	if [ $INSTALL_PACK = 1 ]; then
		sub_pack
	fi
	if [ $INSTALL_COVERAGE = 1 ]; then
		sub_coverage
	fi
	if [ $INSTALL_CLANG_FORMAT = 1 ]; then
		sub_clang_format
	fi
	if [ $INSTALL_BACKTRACE = 1 ]; then
		sub_backtrace
	fi
	if [ $INSTALL_SANDBOX = 1 ]; then
		sub_sandbox
	fi
	echo "install finished in workspace $ROOT_DIR"
}

# Configuration
sub_options(){
	for option in "$@"
	do
		if [ "$option" = 'cache' ]; then
			if [ "${OPERATIVE_SYSTEM}" = "Linux" ]; then
				echo "apt caching selected"
				APT_CACHE=1
			fi
		fi
		if [ "$option" = 'debug' ]; then
			echo "Install dependencies in debug mode"
			BUILD_TYPE=Debug
		fi
		if [ "$option" = 'release' ] || [ "$option" = 'relwithdebinfo' ]; then
			echo "Install dependencies release mode"
			BUILD_TYPE=Release
		fi
		if [ "$option" = 'base' ]; then
			echo "apt selected"
			INSTALL_BASE=1
		fi
		if [ "$option" = 'python' ]; then
			echo "python selected"
			INSTALL_PYTHON=1
		fi
		if [ "$option" = 'ruby' ]; then
			echo "ruby selected"
			INSTALL_RUBY=1
		fi
		if [ "$option" = 'netcore' ]; then
			echo "netcore selected"
			INSTALL_NETCORE=1
		fi
		if [ "$option" = 'netcore2' ]; then
			echo "netcore 2 selected"
			INSTALL_NETCORE2=1
		fi
		if [ "$option" = 'netcore5' ]; then
			echo "netcore 5 selected"
			INSTALL_NETCORE5=1
		fi
		if [ "$option" = 'netcore7' ]; then
			echo "netcore 7 selected"
			INSTALL_NETCORE7=1
		fi
		if [ "$option" = 'netcore8' ]; then
			echo "netcore 8 selected"
			INSTALL_NETCORE8=1
		fi
		if [ "$option" = 'v8' ] || [ "$option" = 'v8rep54' ]; then
			echo "v8 selected"
			INSTALL_V8REPO=1
			INSTALL_V8REPO54=1
		fi
		if [ "$option" = 'v8rep57' ]; then
			echo "v8 selected"
			INSTALL_V8REPO=1
			INSTALL_V8REPO57=1
		fi
		if [ "$option" = 'v8rep58' ]; then
			echo "v8 selected"
			INSTALL_V8REPO=1
			INSTALL_V8REPO58=1
		fi
		if [ "$option" = 'v8rep52' ]; then
			echo "v8 selected"
			INSTALL_V8REPO=1
			INSTALL_V8REPO52=1
		fi
		if [ "$option" = 'v8rep51' ]; then
			echo "v8 selected"
			INSTALL_V8REPO=1
			INSTALL_V8REPO51=1
		fi
		if [ "$option" = 'nodejs' ]; then
			echo "nodejs selected"
			INSTALL_NODEJS=1
		fi
		if [ "$option" = 'typescript' ]; then
			echo "typescript selected"
			INSTALL_TYPESCRIPT=1
		fi
		if [ "$option" = 'file' ]; then
			echo "file selected"
			INSTALL_FILE=1
		fi
		if [ "$option" = 'rpc' ]; then
			echo "rpc selected"
			INSTALL_RPC=1
		fi
		if [ "$option" = 'wasm' ]; then
			echo "wasm selected"
			INSTALL_WASM=1
		fi
		if [ "$option" = 'java' ]; then
			echo "java selected"
			INSTALL_JAVA=1
		fi
		if [ "$option" = 'c' ]; then
			echo "c selected"
			INSTALL_C=1
		fi
		if [ "$option" = 'cobol' ]; then
			echo "cobol selected"
			INSTALL_COBOL=1
		fi
		if [ "$option" = 'go' ]; then
			echo "go selected"
			INSTALL_GO=1
		fi
		if [ "$option" = 'rust' ]; then
			echo "rust selected"
			INSTALL_RUST=1
		fi
		if [ "$option" = 'lua' ]; then
			echo "lua selected"
			INSTALL_LUA=1
		fi
		if [ "$option" = 'pack' ]; then
			echo "pack selected"
			INSTALL_PACK=1
		fi
		if [ "$option" = 'coverage' ]; then
			echo "coverage selected"
			INSTALL_COVERAGE=1
		fi
		if [ "$option" = 'memcheck' ]; then
			echo "memcheck selected"
			INSTALL_MEMCHECK=1
		fi
		if [ "$option" = 'address-sanitizer' ]; then
			echo "address sanitizer selected"
			INSTALL_ADDRESS_SANITIZER=1
		fi
		if [ "$option" = 'thread-sanitizer' ]; then
			echo "thread sanitizer selected"
			INSTALL_THREAD_SANITIZER=1
		fi
		if [ "$option" = 'memory-sanitizer' ]; then
			echo "memory sanitizer selected"
			INSTALL_MEMORY_SANITIZER=1
		fi
		if [ "$option" = 'clang' ]; then
			echo "clang selected"
			INSTALL_CLANG=1
		fi
		if [ "$option" = 'clang-msan' ]; then
			echo "clang memory sanitizer selected"
			INSTALL_CLANG_MSAN=1
		fi
		if [ "$option" = 'clangformat' ]; then
			echo "clangformat selected"
			INSTALL_CLANG_FORMAT=1
		fi
		if [ "$option" = 'backtrace' ]; then
			echo "backtrace selected"
			INSTALL_BACKTRACE=1
		fi
		if [ "$option" = 'sandbox' ]; then
			echo "sandbox selected"
			INSTALL_SANDBOX=1
		fi
		if [ "$option" = 'android' ]; then
			echo "android selected"
			INSTALL_ANDROID=1
		fi
	done
}

# Help
sub_help() {
	echo "Usage: `basename "$0"` list of component"
	echo "Components:"
	echo "	debug | release | relwithdebinfo"
	echo "	cache"
	echo "	base"
	echo "	python"
	echo "	ruby"
	echo "	netcore"
	echo "	netcore2"
	echo "	netcore5"
	echo "	netcore7"
	echo "	netcore8"
	echo "	v8"
	echo "	v8rep51"
	echo "	v8rep54"
	echo "	v8rep57"
	echo "	v8rep58"
	echo "	nodejs"
	echo "	typescript"
	echo "	file"
	echo "	rpc"
	echo "	wasm"
	echo "	java"
	echo "	c"
	echo "	cobol"
	echo "	go"
	echo "	rust"
	echo "	lua"
	echo "	pack"
	echo "	coverage"
	echo "	memcheck"
	echo "	address-sanitizer"
	echo "	thread-sanitizer"
	echo "	memory-sanitizer"
	echo "	clang"
	echo "	clang-msan"
	echo "	clangformat"
	echo "	backtrace"
	echo "	sandbox"
	echo "	android"
	echo ""
}

case "$#" in
	0)
		sub_help
		;;
	*)
		sub_options $@
		sub_install
		;;
esac
