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

$PSDefaultParameterValues['*:Encoding'] = 'utf8'

$Global:ROOT_DIR = "$(Get-Location)"
$Global:SHOW_HELP = 0
$Global:PROGNAME = $(Get-Item $PSCommandPath).Basename
$Global:Arguments = $args

function Set-Python {
	Write-Output "Install Python"
	Set-Location $ROOT_DIR

	$PythonVersion = '3.10.2'
	$Version = [version]$PythonVersion
	$MajorMinor = "$($Version.Major)$($Version.Minor)"
	$RuntimeDir = "$env:ProgramFiles\Python3"
	$DepsDir = "$ROOT_DIR\dependencies"

	mkdir -Force $DepsDir
	mkdir -Force $RuntimeDir
	Set-Location $DepsDir

	if (!(Test-Path -Path "$DepsDir\python_installer.exe")) {
		# Download installer
		Write-Output "Python installer not found downloading now..."
		(New-Object Net.WebClient).DownloadFile("https://www.python.org/ftp/python/$PythonVersion/python-$PythonVersion-amd64.exe", "$(Get-Location)\python_installer.exe")
	}

	Write-Output "Installing python $PythonVersion"

	# Install Python
	./python_installer.exe /quiet "TargetDir=$RuntimeDir" Include_debug=1 Include_symbols=1 PrependPath=1 CompileAll=1

	# Set environment variables
	Add-to-Path $RuntimeDir
	Add-to-Path "$RuntimeDir\Scripts"
	[Environment]::SetEnvironmentVariable("PIP_TARGET", "$RuntimeDir\Lib")

	# No patch, save vars for later use
	$EnvOpts = "$ROOT_DIR\build\CMakeConfig.txt"
	$PythonRuntimeDir = $RuntimeDir.Replace('\', '/')

	Write-Output "-DPython3_VERSION=$PythonVersion" >> $EnvOpts
	Write-Output "-DPython3_ROOT_DIR=""$PythonRuntimeDir""" >> $EnvOpts
	Write-Output "-DPython3_EXECUTABLE=""$PythonRuntimeDir/python.exe""" >> $EnvOpts
	Write-Output "-DPython3_INCLUDE_DIRS=""$PythonRuntimeDir/include""" >> $EnvOpts
	Write-Output "-DPython3_LIBRARIES=""$PythonRuntimeDir/libs/python${MajorMinor}_d.lib;$PythonRuntimeDir/libs/python${MajorMinor}.lib""" >> $EnvOpts
	Write-Output "-DPython3_Development_FOUND=1" >> $EnvOpts
	Write-Output "-DPython3_FIND_REGISTRY=NEVER" >> $EnvOpts

	# Install dependencies for tests
	pip3 install requests
	pip3 install setuptools
	pip3 install wheel
	pip3 install rsa
	pip3 install scipy
	pip3 install numpy
	pip3 install scikit-learn
	pip3 install joblib
}

function Set-Nodejs {
	Write-Output "Install Node.js"
	Set-Location $ROOT_DIR

	$DepsDir = "$ROOT_DIR\dependencies"
	$NodeVersion = "20.11.0"
	$DLLReleaseVer = "v0.0.6"
	$RuntimeDir = "$env:ProgramFiles\nodejs"

	Set-Location $DepsDir

	if (!(Test-Path -Path "$DepsDir\node.msi")) {
		# Download installer
		Write-Output "Nodejs MSI installer not found downloading now..."
		(New-Object Net.WebClient).DownloadFile("https://nodejs.org/download/release/v$NodeVersion/node-v$NodeVersion-x64.msi", "$DepsDir\node.msi")
	}

	if (!(Test-Path -Path "$DepsDir\node_headers.tar.gz")) {
		# Download installer
		Write-Output "Nodejs headers installer not found downloading now..."
		(New-Object Net.WebClient).DownloadFile("https://nodejs.org/download/release/v$NodeVersion/node-v$NodeVersion-headers.tar.gz", "$DepsDir\node_headers.tar.gz")
	}

	msiexec.exe /quiet /i "$DepsDir\node.msi" 

	Add-to-Path $RuntimeDir
	Add-to-Path "$RuntimeDir\include"

	cmake -E tar xzf node_headers.tar.gz

	mkdir "$RuntimeDir\include"
	Robocopy.exe /move /e "$DepsDir\node-v$NodeVersion\include" "$RuntimeDir\include" /NFL /NDL /NJH /NJS /NC /NS /NP
	Set-Location $DepsDir

	if (!(Test-Path -Path "$DepsDir\node_dll.zip")) {
		# Download installer
		Write-Output "Nodejs Custom DLLs not found downloading now..."
		(New-Object Net.WebClient).DownloadFile("https://github.com/metacall/node.dll/releases/download/$DLLReleaseVer/node-shared-v$NodeVersion-x64.zip", "$DepsDir\node_dll.zip")
	}

	# Expand-Archive breaks when Windows PowerShell loads the PowerShell 7 Archive module, use tar instead
	New-Item -ItemType Directory -Force -Path "$RuntimeDir\lib" | Out-Null
	& "$env:SystemRoot\System32\tar.exe" -xf "node_dll.zip" -C "$RuntimeDir\lib"
	if ($LASTEXITCODE -ne 0) { throw "Failed to extract node_dll.zip" }
	
	$NodeDir  = $RuntimeDir.Replace('\', '/')

	$EnvOpts = "$ROOT_DIR\build\CMakeConfig.txt"
	Write-Output "-DNodeJS_VERSION=""$NodeVersion""" >> $EnvOpts
	Write-Output "-DNodeJS_INCLUDE_DIRS=""$NodeDir/include/node""" >> $EnvOpts
	Write-Output "-DNodeJS_LIBRARY=""$NodeDir/lib/libnode.lib""" >> $EnvOpts
	Write-Output "-DNodeJS_EXECUTABLE=""$NodeDir/node.exe""" >> $EnvOpts
	Write-Output "-DNodeJS_LIBRARY_NAME=""libnode.dll""" >> $EnvOpts
	Write-Output "-DNodeJS_LIBRARY_NAME_PATH=""$NodeDir/lib/libnode.dll""" >> $EnvOpts

	if ($Arguments -contains "c") {
		# Required for test source/tests/metacall_node_port_c_lib_test
		if (!(Test-Path -Path "$DepsDir\libgit2")) {
			# Clone libgit2
			git clone --depth 1 --branch v1.8.4 https://github.com/libgit2/libgit2
		}

		$InstallDir = "$DepsDir\libgit2\build\dist"

		mkdir "$DepsDir\libgit2\build"
		mkdir "$InstallDir"
		Set-Location "$DepsDir\libgit2\build"

		cmake -DCMAKE_BUILD_TYPE=Debug -DBUILD_TESTS=OFF -DBUILD_CLI=OFF ..
		cmake --build . "-j$((Get-CimInstance Win32_ComputerSystem).NumberOfLogicalProcessors)"
		cmake --install . --prefix "$InstallDir"

		Write-Output "-DLibGit2_LIBRARY=""$InstallDir\lib\git2.lib""" >> $EnvOpts
		Write-Output "-DLibGit2_INCLUDE_DIR=""$InstallDir\include""" >> $EnvOpts
	}
}

function Set-Java {
	Write-Output "Install Java"
	$JAVA_VERSION = "17.0.5"
	$RuntimeDir = "$env:ProgramFiles\openjdk"
	$DepsDir = "$ROOT_DIR\dependencies"

	Set-Location $DepsDir

	if (!(Test-Path -Path "$DepsDir\openjdk.zip")) {
		# Download installer
		Write-Output "OpenJDK not found downloading now..."
		(New-Object Net.WebClient).DownloadFile("https://aka.ms/download-jdk/microsoft-jdk-$JAVA_VERSION-windows-x64.zip", "$DepsDir\openjdk.zip")
	}

	New-Item -ItemType Directory -Force -Path "$RuntimeDir" | Out-Null
	& "$env:SystemRoot\System32\tar.exe" -xf "openjdk.zip" -C "$RuntimeDir"
	if ($LASTEXITCODE -ne 0) { throw "Failed to extract openjdk.zip" }
	robocopy /move /e "$RuntimeDir\jdk-$JAVA_VERSION+8" "$RuntimeDir" /NFL /NDL /NJH /NJS /NC /NS /NP

	Add-to-Path "JAVA_HOME=$RuntimeDir"
	Add-to-Path "$RuntimeDir\bin"
	Add-to-Path "$RuntimeDir\bin\server"
}

function Set-Ruby {
	Write-Output "Install Ruby"

	Set-Location $ROOT_DIR
	$RuntimeDir = "$env:ProgramFiles\ruby"
	$DepsDir = "$ROOT_DIR\dependencies"

	if (!(Test-Path -Path "$DepsDir\ruby-mswin.7z")) {
		# Download installer
		Write-Output "Ruby not found downloading now..."
		(New-Object Net.WebClient).DownloadFile("https://github.com/metacall/ruby-loco/releases/download/ruby-master/ruby-mswin.7z", "$DepsDir\ruby-mswin.7z")
	}

	mkdir "$DepsDir\ruby-mswin"
	7z x "$DepsDir\ruby-mswin.7z" -o"$DepsDir"

	robocopy /move /e "$DepsDir\ruby-mswin\" $RuntimeDir

	Add-to-Path "$RuntimeDir\bin"

	$EnvOpts = "$ROOT_DIR\build\CMakeConfig.txt"
	$RubyDir  = $RuntimeDir.Replace('\', '/')

	Write-Output "-DRuby_VERSION_STRING=""3.5.0""" >> $EnvOpts
	Write-Output "-DRuby_INCLUDE_DIR=""$RubyDir/include/ruby-3.5.0+0""" >> $EnvOpts
	Write-Output "-DRuby_EXECUTABLE=""$RubyDir/bin/ruby.exe""" >> $EnvOpts
	Write-Output "-DRuby_LIBRARY=""$RubyDir/lib/x64-vcruntime140-ruby350.lib""" >> $EnvOpts
	Write-Output "-DRuby_LIBRARY_NAME=""$RubyDir/bin/x64-vcruntime140-ruby350.dll""" >> $EnvOpts
	Write-Output "-DRuby_LIBRARY_SEARCH_PATHS=""$RubyDir/bin/ruby_builtin_dlls""" >> $EnvOpts
}

function Set-TypeScript {
	Write-Output "Install TypeScript"
	npm i react@latest -g
	npm i react-dom@latest -g
}

function Set-Curl {
	Write-Output "Installing cURL"

	Set-Location $ROOT_DIR
	$RuntimeDir = "$env:ProgramFiles\curl"
	$DepsDir = "$ROOT_DIR\dependencies"
	$Version = "8.19.0_7"

	if (!(Test-Path -Path "$DepsDir\curl.zip")) {
		# Download installer
		Write-Output "Curl not found downloading now..."
		(New-Object Net.WebClient).DownloadFile("https://curl.se/windows/dl-$Version/curl-$Version-win64-mingw.zip", "$DepsDir\curl.zip")
	}

	Set-Location $DepsDir

	7z x "$DepsDir\curl.zip"

	robocopy /move /e "$DepsDir\curl-$Version-win64-mingw" $RuntimeDir

	Add-to-Path "$RuntimeDir\bin"

	$EnvOpts = "$ROOT_DIR\build\CMakeConfig.txt"
	$CurlDir  = $RuntimeDir.Replace('\', '/')

	$CURL_INCLUDE_DIR="$CurlDir/include"
	$CURL_LIB="$CurlDir/lib/libcurl.dll.a"
	$CURL_LIB_NAME="$CurlDir/bin/libcurl-x64.dll"

	Write-Output "-DCURL_INCLUDE_DIR=""$CURL_INCLUDE_DIR""" >> $EnvOpts
	Write-Output "-DCURL_INCLUDE_DIRS=""$CURL_INCLUDE_DIR""" >> $EnvOpts
	Write-Output "-DCURL_LIBRARY=""$CURL_LIB""" >> $EnvOpts
	Write-Output "-DCURL_LIBRARY_NAME=""$CURL_LIB_NAME""" >> $EnvOpts
}

function Set-Lua {
	Write-Output "Install Lua"

	Set-Location $ROOT_DIR

	$RuntimeDir = "$env:ProgramFiles\luajit"
	$DepsDir = "$ROOT_DIR\dependencies"
	$LuaSourceDir = "$DepsDir\luajit"

	# Download source
	if (!(Test-Path -Path $LuaSourceDir)) {
		git clone https://luajit.org/git/luajit.git $LuaSourceDir

		if ($LASTEXITCODE -ne 0) {
			throw "Failed to clone LuaJIT repository."
		}
	}

	# Build with MSVC
	Set-Location "$LuaSourceDir\src"

	& .\msvcbuild.bat

	if ($LASTEXITCODE -ne 0) {
		throw "LuaJIT MSVC build failed."
	}

	# Create runtime directory
	mkdir $RuntimeDir -Force | Out-Null
	mkdir "$RuntimeDir\lua" -Force | Out-Null
	mkdir "$RuntimeDir\lua\jit" -Force | Out-Null
	mkdir "$RuntimeDir\include" -Force | Out-Null

	# Install LuaJIT runtime
	Copy-Item ".\luajit.exe" "$RuntimeDir\luajit.exe" -Force
	Copy-Item ".\lua51.lib" "$RuntimeDir\lua51.lib" -Force
	Copy-Item ".\lua51.dll" "$RuntimeDir\lua51.dll" -Force
	Copy-Item ".\jit\*" "$RuntimeDir\lua\jit\" -Recurse -Force

	# Install LuaJIT C API headers
	$LuaHeaders = @(
		"lua.h"
		"lualib.h"
		"lauxlib.h"
		"luaconf.h"
		"lua.hpp"
		"luajit.h"
	)

	foreach ($Header in $LuaHeaders) {
		Copy-Item ".\$Header" "$RuntimeDir\include\$Header" -Force
	}

	# Add LuaJIT to PATH
	Add-to-Path $RuntimeDir

	# Configure CMake
	$EnvOpts = "$ROOT_DIR\build\CMakeConfig.txt"
	$LuaDir = $RuntimeDir.Replace('\', '/')

	Write-Output "-DLuaJIT_EXECUTABLE=""$LuaDir/luajit.exe""" >> $EnvOpts
	Write-Output "-DLuaJIT_INCLUDE_DIR=""$LuaDir/include""" >> $EnvOpts
	Write-Output "-DLuaJIT_LIBRARY=""$LuaDir/lua51.lib""" >> $EnvOpts
	Write-Output "-DLuaJIT_LIBRARY_NAME=""$LuaDir/lua51.dll""" >> $EnvOpts
	Write-Output "-DLuaJIT_LIBRARY_SEARCH_PATHS=""$LuaDir""" >> $EnvOpts
}

function Set-ClangFormat {
	Write-Output "Install clang-format"
	Set-Location $ROOT_DIR

	# Keep the major version in sync with FORMAT_CLANG_FORMAT_VERSION in cmake/Format.cmake
	$LLVMVersion = '19.1.7'
	$LLVMMajor = ([version]$LLVMVersion).Major
	$RuntimeDir = "$env:ProgramFiles\LLVM"
	$DepsDir = "$ROOT_DIR\dependencies"
	$Installer = "LLVM-$LLVMVersion-win64.exe"

	# Skip it if the required version is already installed
	$ClangFormat = "$RuntimeDir\bin\clang-format.exe"

	if (Test-Path -Path $ClangFormat) {
		$Version = & $ClangFormat --version

		if ("$Version" -match "clang-format version $LLVMMajor\.") {
			Write-Output "clang-format $LLVMMajor is already installed"
			return
		}
	}

	mkdir -Force $DepsDir
	Set-Location $DepsDir

	if (!(Test-Path -Path "$DepsDir\$Installer")) {
		# Download installer
		Write-Output "LLVM installer not found downloading now..."
		(New-Object Net.WebClient).DownloadFile("https://github.com/llvm/llvm-project/releases/download/llvmorg-$LLVMVersion/$Installer", "$DepsDir\$Installer")
	}

	# Silent installation, it installs into $RuntimeDir by default
	Start-Process -FilePath "$DepsDir\$Installer" -Args "/S" -Verb RunAs -Wait

	# cmake/FindClangFormat.cmake also searches in $RuntimeDir\bin
	Add-to-Path "$RuntimeDir\bin"
}

function Add-to-Path {
	$GivenPath = $args[0]

	$NewPath = "$GivenPath;$Env:PATH"
	setx /M PATH $NewPath
	$Env:PATH = $NewPath
	$GivenPath >> $env:GITHUB_PATH

	if ($Null -ne $Env:GITHUB_ENV) {
		Write-Output "PATH=$Env:PATH" >> $Env:GITHUB_ENV
	}

	refreshenv

	Write-Output "PATH:: " $Env:PATH
}

function Set-Base {
	$DepsDir = "$ROOT_DIR\dependencies"

	# Check if 7zip is installed
	if (!(Get-ItemProperty HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\* | ?{$_.DisplayName -like "7-Zip*"})) {
		Write-Output "Install 7zip"

		if (!(Test-Path -Path "$DepsDir\7zip.exe")) {
			# Download installer
			(New-Object Net.WebClient).DownloadFile("https://www.7-zip.org/a/7z2201-x64.exe", "$DepsDir\7zip.exe")
		}

		# https://gist.github.com/dansmith65/7dd950f183af5f5deaf9650f2ad3226c
		$installerPath = "$DepsDir\7zip.exe"
		Start-Process -FilePath $installerPath -Args "/S" -Verb RunAs -Wait
		Add-to-Path "$env:ProgramFiles\7-Zip"
	}
}

# Configure
function Configure {
	# Create option variables file 
	mkdir "$ROOT_DIR\build"
	New-Item -Path "$ROOT_DIR\build\CMakeConfig.txt"

	# Install base requirements
	Set-Base

	for ($i = 0; $i -lt $Arguments.Length; $i++) {
		$var = $Arguments[$i]
		if ("$var" -eq 'python') {
			Write-Output "python selected"
			Set-Python
		}
		if ("$var" -eq 'ruby') {
			Write-Output "ruby selected"
			Set-Ruby
		}
		if ("$var" -eq 'netcore') {
			Write-Output "netcore selected"
			# TODO
		}
		if ("$var" -eq 'netcore2') {
			Write-Output "netcore 2 selected"
			# TODO
		}
		if ("$var" -eq 'netcore5') {
			Write-Output "netcore 5 selected"
			# TODO
		}
		if (("$var" -eq 'v8') -or ("$var" -eq 'v8rep54')) {
			Write-Output "v8 selected"
			# TODO
		}
		if ("$var" -eq 'v8rep57') {
			Write-Output "v8 selected"
			# TODO
		}
		if ("$var" -eq 'v8rep58') {
			Write-Output "v8 selected"
			# TODO
		}
		if ("$var" -eq 'v8rep52') {
			Write-Output "v8 selected"
			# TODO
		}
		if ("$var" -eq 'v8rep51') {
			Write-Output "v8 selected"
			# TODO
		}
		if ("$var" -eq 'nodejs') {
			Write-Output "nodejs selected"
			Set-Nodejs
		}
		if ("$var" -eq 'typescript') {
			Write-Output "typescript selected"
			Set-TypeScript
		}
		if ("$var" -eq 'file') {
			Write-Output "file selected"
			# TODO
		}
		if ("$var" -eq 'rpc') {
			Write-Output "rpc selected"
			Set-Curl
		}
		if ("$var" -eq 'wasm') {
			Write-Output "wasm selected"
			# TODO
		}
		if ("$var" -eq 'java') {
			Write-Output "java selected"
			Set-Java
		}
		if ("$var" -eq 'c') {
			Write-Output "c selected"
			# TODO
		}
		if ("$var" -eq 'cobol') {
			Write-Output "cobol selected"
			# TODO
		}
		if ("$var" -eq 'go') {
			Write-Output "go selected"
			# TODO
		}
		if ("$var" -eq 'rust') {
			Write-Output "rust selected"
			# TODO
		}
		if ("$var" -eq 'lua') {
			Write-Output "lua selected"
			Set-Lua
		}
		if ("$var" -eq 'metacall') {
			Write-Output "metacall selected"
		}
		if ("$var" -eq 'pack') {
			Write-Output "pack selected"
		}
		if ("$var" -eq 'coverage') {
			Get-Command Microsoft.CodeCoverage.Console.exe -ErrorAction Stop | Out-Null
			python -m venv "$ROOT_DIR\build\.venv-coverage"
			if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
			& "$ROOT_DIR\build\.venv-coverage\Scripts\python.exe" -m pip install gcovr==8.9
			if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
			Write-Output "-DOPTION_COVERAGE=ON" >> "$ROOT_DIR\build\CMakeConfig.txt"
		}
		if ("$var" -eq 'clangformat') {
			Write-Output "clangformat selected"
			Set-ClangFormat
		}
	}
}

# Help
function Help {
	Write-Output "Usage: $PROGNAME list of component"
	Write-Output "Components:"
	Write-Output "	python"
	Write-Output "	ruby"
	Write-Output "	netcore"
	Write-Output "	netcore2"
	Write-Output "	netcore5"
	Write-Output "	v8"
	Write-Output "	v8rep51"
	Write-Output "	v8rep54"
	Write-Output "	v8rep57"
	Write-Output "	v8rep58"
	Write-Output "	nodejs"
	Write-Output "	typescript"
	Write-Output "	file"
	Write-Output "	rpc"
	Write-Output "	wasm"
	Write-Output "	java"
	Write-Output "	c"
	Write-Output "	cobol"
	Write-Output "	go"
	Write-Output "	rust"
	Write-Output "	lua"
	Write-Output "	metacall"
	Write-Output "	pack"
	Write-Output "	coverage"
	Write-Output "	clangformat"
	Write-Output ""
}

switch($args.length) {
	0 {
		Help
		Break
	}
	Default {
		Configure
	}
}
