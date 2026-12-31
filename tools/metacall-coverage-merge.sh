#!/usr/bin/env sh

#
#	MetaCall Coverage Merge Shell Script by Parra Studios
#	Merge gcovr JSON reports and check the combined line coverage.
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

set -eu

if [ "$#" -lt 2 ]; then
	echo "Usage: ${0##*/} OUTPUT_DIR REPORT.json ..." >&2
	exit 1
fi

output=$1
shift
# Replace each report argument with a separate gcovr tracefile option.
for report do
	[ -s "$report" ] || { echo "Missing or empty report: $report" >&2; exit 1; }
	shift
	set -- "$@" --add-tracefile "$report"
done
mkdir -p "$output"
exec gcovr -r "$(dirname "$0")/../source" "$@" --merge-mode-functions separate --merge-lines \
	--html-details "$output/coverage.html" --json "$output/coverage.json" \
	--print-summary --fail-under-line "${COVERAGE_MIN_LINE:-60}"
