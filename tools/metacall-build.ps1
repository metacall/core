<#
#	MetaCall Build PowerShell Script by Parra Studios
#	Build and install powershell script utility for MetaCall.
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
#>

$Global:BUILD_TYPE       = 'Release'
$Global:BUILD_TESTS      = 0
$Global:BUILD_BENCHMARKS = 0
$Global:BUILD_COVERAGE   = 0
$Global:BUILD_INSTALL    = 0

$Global:PROGNAME = $(Get-Item $PSCommandPath).Basename
$Global:Arguments = $args

function Sub-Options {
	for ($i = 0; $i -lt $Arguments.Length; $i++) {
		$option = $Arguments[$i]
		if ("$option" -eq "debug") {
			echo "Build all scripts in debug mode"
			$Global:BUILD_TYPE = 'Debug'
		}
		if ("$option" -eq "release") {
			echo "Build all scripts in release mode"
			$Global:BUILD_TYPE = 'Release'
		}
		if ("$option" -eq "relwithdebinfo") {
			echo "Build all scripts in release mode with debug symbols"
			$Global:BUILD_TYPE = 'RelWithDebInfo'
		}
		if ("$option" -eq "tests") {
			echo "Build and run all tests"
			$Global:BUILD_TESTS = 1
		}
		if ("$option" -eq "coverage") {
			$Global:BUILD_COVERAGE = 1
		}
		if ("$option" -eq "benchmarks") {
			echo "Build and run all benchmarks"
			$Global:BUILD_BENCHMARKS = 1
		}
		if ("$option" -eq "install") {
			echo "Install all libraries"
			$Global:BUILD_INSTALL = 1
		}
	}
}

function Invoke-Coverage($TestArgs) {
	$ErrorActionPreference = 'Stop'
	if ($BUILD_TYPE -ne 'Debug') { throw 'MSVC coverage requires debug' }
	$CoverageDir = [System.Security.SecurityElement]::Escape((Resolve-Path $BUILD_TYPE).Path)
	@"
<Configuration>
	<CodeCoverage>
		<ModulePaths>
			<IncludeDirectories>
				<Directory Recursive="true">$CoverageDir</Directory>
			</IncludeDirectories>
		</ModulePaths>
		<CollectFromChildProcesses>True</CollectFromChildProcesses>
		<EnableDynamicNativeInstrumentation>False</EnableDynamicNativeInstrumentation>
		<EnableStaticNativeInstrumentation>True</EnableStaticNativeInstrumentation>
	</CodeCoverage>
</Configuration>
"@ | Set-Content coverage.config -Encoding UTF8
	Remove-Item -Path @('coverage.xml', 'coverage-tests.xml') -ErrorAction SilentlyContinue
	$TestArgs += @("--no-tests=error", "--output-junit", "coverage-tests.xml")
	#Debug
	ctest.exe -C Debug -R "^metacall-node-extension-test$" --output-on-failure --no-tests=error
	Write-Output "Node extension test without instrumentation: $LASTEXITCODE"
	Microsoft.CodeCoverage.Console.exe collect --settings coverage.config --output-format cobertura --output node-coverage.xml ctest.exe -C Debug -R "^metacall-node-extension-test$" --output-on-failure --no-tests=error
	Write-Output "Node extension test with instrumentation: $LASTEXITCODE"
	#End Debug
	Microsoft.CodeCoverage.Console.exe collect --settings coverage.config --output-format cobertura --output coverage.xml ctest.exe @TestArgs
	if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
	$Suite = ([xml](Get-Content coverage-tests.xml -Raw)).testsuite
	if ([int]$Suite.tests -eq 0 -or [int]$Suite.failures -gt 0 -or [int]$Suite.errors -gt 0) {
		throw 'CTest failed or did not run any tests'
	}
	# gcovr requires a source root even when the collector emits absolute filenames.
	$Report = [xml](Get-Content coverage.xml -Raw -Encoding UTF8)
	if (!$Report.SelectSingleNode('/coverage/sources/source')) {
		$Sources = $Report.SelectSingleNode('/coverage/sources')
		if (!$Sources) { $Sources = $Report.coverage.AppendChild($Report.CreateElement('sources')) }
		$Sources.AppendChild($Report.CreateElement('source')).InnerText = (Resolve-Path ..).Path
		$Report.Save("$PWD\coverage.xml")
	}
	& .\.venv-coverage\Scripts\gcovr.exe -r ../source --cobertura-add-tracefile coverage.xml --merge-lines `
		--html-details coverage.html --json coverage.json --print-summary
	if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
	$Files = (Get-Content coverage.json -Raw | ConvertFrom-Json).files
	$Covered = $Files | Where-Object { ($_.lines | Where-Object { $_.count -gt 0 } | Select-Object -First 1) }
	if (!$Covered) {
		throw 'No executed source lines in MSVC coverage'
	}
	@($Covered.file) -match '^loaders[\\/]' | ForEach-Object { Write-Output "Covered loader source: $_" }
}

function Sub-Build {
	$Global:ExitCode = 0

	# Build the project
	echo "Building MetaCall..."
	cmake --build . "-j$((Get-CimInstance Win32_ComputerSystem).NumberOfLogicalProcessors)" --config $BUILD_TYPE

	if (-not $?) {
		$RecentExitCode = $LASTEXITCODE
		echo "Failure in build with exit code: $RecentExitCode"

		$Global:ExitCode = $RecentExitCode
		Exit $ExitCode
	}

	# Tests
	if (($BUILD_TESTS -eq 1) -or ($BUILD_BENCHMARKS -eq 1) -or ($BUILD_COVERAGE -eq 1)) {
		echo "Running the tests..."
		$TestArgs = @("-j$((Get-CimInstance Win32_ComputerSystem).NumberOfLogicalProcessors)", "--timeout", "5400", "--output-on-failure", "-C", $BUILD_TYPE)
		if ($BUILD_COVERAGE -eq 1) {
			Invoke-Coverage $TestArgs
		} else {
			ctest @TestArgs
		}

		if (-not $?) {
			$RecentExitCode = $LASTEXITCODE
			echo "Failure in tests with exit code: $RecentExitCode"

			$Global:ExitCode = $RecentExitCode
			Exit $ExitCode
		}
	}

	# Install
	if ($BUILD_INSTALL -eq 1) {
		echo "Building and installing MetaCall..."
		cmake --build . --target install --config $BUILD_TYPE

		if (-not $?) {
			$RecentExitCode = $LASTEXITCODE
			echo "Failure in install with exit code: $RecentExitCode"

			$Global:ExitCode = $RecentExitCode
			Exit $ExitCode
		}
	}

	Exit $ExitCode
}

function Sub-Help {
	echo "Usage: $PROGNAME list of options"
	echo "Options:"
	echo "	debug | release | relwithdebinfo: build type"
	echo "	tests: build and run all tests"
	echo "	coverage: collect native MSVC coverage in Debug mode"
	echo "	install: install all libraries"
	echo ""
}

switch($args.length) {
	0 {
		Sub-Help
		Break
	}
	Default {
		Sub-Options
		Sub-Build
	}
}
