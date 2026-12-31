#!/usr/bin/env bash

#
#	MetaCall Rust Port Deploy Script by Parra Studios
#	Script utility for deploying MetaCall Rust Port to Crates.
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

set -euo pipefail

function publish() {
    local crate_name="$1"
    local crate_version
    crate_version="$(cargo search --quiet "${crate_name}" | grep -E "^${crate_name} = " | head -n 1 | awk '{ print $3 }' || true)"
    local project_version
    project_version="$(cargo metadata --format-version=1 --no-deps | jq ".packages[] | select(.name == \"${crate_name}\") | .version")"

    # Check if versions do not match, and if so, publish them
    if [ "${crate_version}" != "${project_version}" ]; then
        echo "Publishing ${crate_name}: ${crate_version:-<unpublished>} -> ${project_version}"
        # cargo reads CARGO_REGISTRY_TOKEN from the environment without exposing it on argv
        cargo publish --verbose --no-verify
    fi
}

# Publish sys crate
pushd sys
publish metacall-sys
popd

# Publish inline crate
pushd inline
publish metacall-inline
popd

# Publish metacall crate
publish metacall
