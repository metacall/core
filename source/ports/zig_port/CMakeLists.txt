# Check if this port is enabled
if(NOT OPTION_BUILD_PORTS OR NOT OPTION_BUILD_PORTS_ZIG)
	return()
endif()

#
# Port name and options
#

find_package(Zig)

if(NOT Zig_FOUND)
	message(SEND_ERROR "Zig not found")
	return()
endif()

# Target name
set(target zig_port)

# Exit here if required dependencies are not met
message(STATUS "Port ${target}")

# Generate bindings
add_custom_target(${target}_bindings
	COMMAND ${Zig_COMPILER_EXECUTABLE} translate-c -lc -I ${CMAKE_SOURCE_DIR}/source/metacall/include -I ${CMAKE_BINARY_DIR}/source/metacall/include -I ${CMAKE_BINARY_DIR}/source/include ${CMAKE_SOURCE_DIR}/source/metacall/include/metacall/metacall.h > src/metacall-bindings.zig
	WORKING_DIRECTORY ${CMAKE_CURRENT_SOURCE_DIR}
)

#
# Define test
#

add_test(NAME ${target}
	COMMAND ${Zig_COMPILER_EXECUTABLE} build test --cache-dir ${CMAKE_CURRENT_BINARY_DIR}/.zig-cache -Dmetacall-library=$<TARGET_FILE:${META_PROJECT_NAME}::metacall>
	WORKING_DIRECTORY ${CMAKE_CURRENT_SOURCE_DIR}
)

set_property(TEST ${target}
	PROPERTY LABELS ${target}
)

include(TestEnvironmentVariables)

# The test scripts are loaded by name from the tests directory
test_environment_variables(${target}
	""
	${TESTS_ENVIRONMENT_VARIABLES}
	"LOADER_SCRIPT_PATH=${CMAKE_CURRENT_SOURCE_DIR}/src/tests"
)
