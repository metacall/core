#!/usr/bin/env sh

#
#	MetaCall Build Shell Script by Parra Studios
#	Build and install shell script utility for MetaCall.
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

BUILD_TYPE=Release
BUILD_TESTS=0
BUILD_BENCHMARKS=0
BUILD_COVERAGE=0
BUILD_MEMCHECK=0
BUILD_INSTALL=0
BUILD_NOBUILD=0

# Check out for sudo
if [ "`id -u`" = '0' ]; then
	SUDO_CMD=""
else
	SUDO_CMD=sudo
fi

sub_options() {
	for option in "$@"
	do
		if [ "$option" = 'debug' ]; then
			echo "Build all scripts in debug mode"
			BUILD_TYPE=Debug
		fi
		if [ "$option" = 'release' ]; then
			echo "Build all scripts in release mode"
			BUILD_TYPE=Release
		fi
		if [ "$option" = 'relwithdebinfo' ]; then
			echo "Build all scripts in release mode with debug symbols"
			BUILD_TYPE=RelWithDebInfo
		fi
		if [ "$option" = 'tests' ]; then
			echo "Build and run all tests"
			BUILD_TESTS=1
		fi
		if [ "$option" = 'benchmarks' ]; then
			echo "Build and run all benchmarks"
			BUILD_BENCHMARKS=1
		fi
		if [ "$option" = 'coverage' ]; then
			echo "Build coverage reports"
			BUILD_COVERAGE=1
		fi
		if [ "$option" = 'memcheck' ]; then
			echo "Build and run all tests with memcheck"
			BUILD_MEMCHECK=1
		fi
		if [ "$option" = 'install' ]; then
			echo "Install all libraries"
			BUILD_INSTALL=1
		fi
		if [ "$option" = 'nobuild' ]; then
			echo "Skip the build and use the existing binaries"
			BUILD_NOBUILD=1
		fi
	done
}

sub_build() {

	# Build the project
	if [ $BUILD_NOBUILD = 0 ]; then
		cmake --build . -j$(getconf _NPROCESSORS_ONLN)
	fi

	# Memcheck
	if [ $BUILD_MEMCHECK = 1 ]; then
		cmake --build . -j$(getconf _NPROCESSORS_ONLN) --target memcheck
	else
		# Tests (coverage needs to run the tests)
		if [ $BUILD_TESTS = 1 ] || [ $BUILD_BENCHMARKS = 1 ] || [ $BUILD_COVERAGE = 1 ]; then
			ctest -j$(getconf _NPROCESSORS_ONLN) --timeout 5400 --output-on-failure --test-output-size-failed 2147483647 -C $BUILD_TYPE
		fi

		# Coverage
		if [ $BUILD_COVERAGE = 1 ]; then
			if [ "$(uname -s)" = "Darwin" ]; then
				# Use the same llvm-cov wrapper as CTest.
				export PATH="$PWD/coverage-tools:$PATH"
			fi
			ctest -j$(getconf _NPROCESSORS_ONLN) --timeout 5400 -T Coverage
			# set-small-bench performs about 15 billion comparisons across three repetitions.
			gcovr -r ../source/ . --merge-lines --gcov-suspicious-hits-threshold 20000000000 \
				--html-details coverage.html --json coverage.json
			test -s coverage.html
			test -s coverage.json
		fi
	fi

	# Install
	if [ $BUILD_INSTALL = 1 ]; then
		if [ "$SUDO_CMD" = "" ]; then
			cmake --build . --target install
		else
			# Needed for rustup in order to install rust loader properly
			$SUDO_CMD HOME="$HOME" cmake --build . --target install
		fi
	fi
}

sub_help() {
	echo "Usage: `basename "$0"` list of options"
	echo "Options:"
	echo "	debug | release | relwithdebinfo: build type"
	echo "	tests: build and run all tests"
	echo "	coverage: build coverage reports"
	echo "	coverage-merge OUTPUT_DIR REPORT.json ...: merge existing coverage reports"
	echo "	memcheck: build and run all tests with memcheck"
	echo "	install: install all libraries"
	echo "	nobuild: skip the build and use the existing binaries (i.e: run the tests of a prebuilt build directory)"
	echo ""
}

if [ "${1:-}" = coverage-merge ]; then
	[ "$#" -ge 3 ] || { sub_help; exit 1; }
	output=$2
	shift 2
	for report do
		[ -s "$report" ] || { echo "Missing or empty report: $report" >&2; exit 1; }
		shift
		set -- "$@" --add-tracefile "$report"
	done
	mkdir -p "$output"
	exec gcovr -r "$(dirname "$0")/../source" "$@" --merge-mode-functions separate --merge-lines \
		--html-details "$output/coverage.html" --json "$output/coverage.json" \
		--print-summary --fail-under-line "${COVERAGE_MIN_LINE:-60}"
fi

case "$#" in
	0)
		sub_help
		;;
	*)
		sub_options $@
		sub_build
		;;
esac
