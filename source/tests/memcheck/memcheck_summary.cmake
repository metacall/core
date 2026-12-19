# Pad text on the right with spaces to align table columns
function(memcheck_pad_right text width out_var)
	string(LENGTH "${text}" len)

	while(len LESS width)
		string(APPEND text " ")
		math(EXPR len "${len} + 1")
	endwhile()

	set(${out_var} "${text}" PARENT_SCOPE)
endfunction()

# Insert thousands separators into an integer (e.g. 1234567 -> 1,234,567)
function(memcheck_format_number value out_var)
	set(formatted "${value}")
	set(previous "")

	while(NOT formatted STREQUAL previous)
		set(previous "${formatted}")
		string(REGEX REPLACE "([0-9])([0-9][0-9][0-9])(,|$)" "\\1,\\2\\3" formatted "${formatted}")
	endwhile()

	set(${out_var} "${formatted}" PARENT_SCOPE)
endfunction()

# Parse a Valgrind log file and aggregate leak and error totals.
# Because Valgrind runs with --trace-children=yes, a single log may contain
# summary blocks from multiple processes (parent + children), so all matching
# blocks are summed rather than keeping only the last one.
function(memcheck_parse_log log_path out_definitely_lost out_possibly_lost out_error_summary)
	set(definitely_lost "N/A")
	set(possibly_lost "N/A")
	set(error_summary "N/A")

	if(EXISTS "${log_path}")
		file(STRINGS "${log_path}" summary_lines
			REGEX "(definitely lost:|possibly lost:|All heap blocks were freed|ERROR SUMMARY:)"
		)

		set(has_leak_info FALSE)
		set(has_error_info FALSE)
		set(definitely_lost_bytes 0)
		set(definitely_lost_blocks 0)
		set(possibly_lost_bytes 0)
		set(possibly_lost_blocks 0)
		set(error_count 0)
		set(error_contexts 0)
		set(suppressed_count 0)
		set(suppressed_contexts 0)

		foreach(line IN LISTS summary_lines)
			if(line MATCHES "definitely lost:[ \t]+([0-9,]+) bytes in ([0-9,]+) blocks")
				string(REPLACE "," "" bytes "${CMAKE_MATCH_1}")
				string(REPLACE "," "" blocks "${CMAKE_MATCH_2}")
				math(EXPR definitely_lost_bytes "${definitely_lost_bytes} + ${bytes}")
				math(EXPR definitely_lost_blocks "${definitely_lost_blocks} + ${blocks}")
				set(has_leak_info TRUE)
			elseif(line MATCHES "possibly lost:[ \t]+([0-9,]+) bytes in ([0-9,]+) blocks")
				string(REPLACE "," "" bytes "${CMAKE_MATCH_1}")
				string(REPLACE "," "" blocks "${CMAKE_MATCH_2}")
				math(EXPR possibly_lost_bytes "${possibly_lost_bytes} + ${bytes}")
				math(EXPR possibly_lost_blocks "${possibly_lost_blocks} + ${blocks}")
				set(has_leak_info TRUE)
			elseif(line MATCHES "All heap blocks were freed")
				# Valgrind omits the definitely/possibly lost lines when zero blocks remain
				set(has_leak_info TRUE)
			elseif(line MATCHES "ERROR SUMMARY:[ \t]+([0-9,]+) errors? from ([0-9,]+) contexts? \\(suppressed:[ \t]+([0-9,]+) from ([0-9,]+)\\)")
				string(REPLACE "," "" errors "${CMAKE_MATCH_1}")
				string(REPLACE "," "" contexts "${CMAKE_MATCH_2}")
				string(REPLACE "," "" suppressed "${CMAKE_MATCH_3}")
				string(REPLACE "," "" suppressed_ctx "${CMAKE_MATCH_4}")
				math(EXPR error_count "${error_count} + ${errors}")
				math(EXPR error_contexts "${error_contexts} + ${contexts}")
				math(EXPR suppressed_count "${suppressed_count} + ${suppressed}")
				math(EXPR suppressed_contexts "${suppressed_contexts} + ${suppressed_ctx}")
				set(has_error_info TRUE)
			elseif(line MATCHES "ERROR SUMMARY:[ \t]+([0-9,]+) errors? from ([0-9,]+) contexts?")
				string(REPLACE "," "" errors "${CMAKE_MATCH_1}")
				string(REPLACE "," "" contexts "${CMAKE_MATCH_2}")
				math(EXPR error_count "${error_count} + ${errors}")
				math(EXPR error_contexts "${error_contexts} + ${contexts}")
				set(has_error_info TRUE)
			endif()
		endforeach()

		if(has_leak_info)
			memcheck_format_number("${definitely_lost_bytes}" def_bytes_str)
			memcheck_format_number("${definitely_lost_blocks}" def_blocks_str)
			memcheck_format_number("${possibly_lost_bytes}" pos_bytes_str)
			memcheck_format_number("${possibly_lost_blocks}" pos_blocks_str)

			set(definitely_lost "${def_bytes_str} bytes in ${def_blocks_str} blocks")
			set(possibly_lost "${pos_bytes_str} bytes in ${pos_blocks_str} blocks")
		endif()

		if(has_error_info)
			set(error_summary "${error_count} errors from ${error_contexts} contexts (suppressed: ${suppressed_count} from ${suppressed_contexts})")
		endif()
	endif()

	set(${out_definitely_lost} "${definitely_lost}" PARENT_SCOPE)
	set(${out_possibly_lost} "${possibly_lost}" PARENT_SCOPE)
	set(${out_error_summary} "${error_summary}" PARENT_SCOPE)
endfunction()

# Print an aligned summary table of all tests that produced a Valgrind log.
# Any extra arguments (ARGN) are forwarded to `ctest -N` (e.g. --tests-regex).
function(memcheck_print_summary_table)
	# Use `ctest -N` to map test numbers to names in test order; DynamicAnalysis.xml
	# omits passing tests that have zero defects, whereas MemoryChecker.<N>.log exists for all.
	execute_process(
		COMMAND ${CMAKE_CTEST_COMMAND}
			-N
			--label-exclude MEMCHECK_IGNORE
			${ARGN}
		OUTPUT_VARIABLE ctest_list_output
		OUTPUT_STRIP_TRAILING_WHITESPACE
	)

	string(REPLACE "\r\n" "\n" ctest_list_output "${ctest_list_output}")
	string(REPLACE "\n" ";" ctest_lines "${ctest_list_output}")

	set(test_names)
	set(definitely_lost_col)
	set(possibly_lost_col)
	set(error_summary_col)

	# Track widest value per column, starting from the header label lengths
	set(name_width 4)  # "TEST"
	set(def_width 15)  # "DEFINITELY LOST"
	set(pos_width 13)  # "POSSIBLY LOST"
	set(err_width 13)  # "ERROR SUMMARY"

	foreach(line IN LISTS ctest_lines)
		if(line MATCHES "Test[ \t]+#([0-9]+):[ \t]+(.+)$")
			set(test_number "${CMAKE_MATCH_1}")
			string(STRIP "${CMAKE_MATCH_2}" test_name)
			set(log_path "${CMAKE_BINARY_DIR}/Testing/Temporary/MemoryChecker.${test_number}.log")

			if(EXISTS "${log_path}")
				memcheck_parse_log("${log_path}" def_val pos_val err_val)

				list(APPEND test_names "${test_name}")
				list(APPEND definitely_lost_col "${def_val}")
				list(APPEND possibly_lost_col "${pos_val}")
				list(APPEND error_summary_col "${err_val}")

				string(LENGTH "${test_name}" len)
				if(len GREATER name_width)
					set(name_width ${len})
				endif()

				string(LENGTH "${def_val}" len)
				if(len GREATER def_width)
					set(def_width ${len})
				endif()

				string(LENGTH "${pos_val}" len)
				if(len GREATER pos_width)
					set(pos_width ${len})
				endif()

				string(LENGTH "${err_val}" len)
				if(len GREATER err_width)
					set(err_width ${len})
				endif()
			endif()
		endif()
	endforeach()

	if(NOT test_names)
		return()
	endif()

	memcheck_pad_right("TEST" ${name_width} header_name)
	memcheck_pad_right("DEFINITELY LOST" ${def_width} header_def)
	memcheck_pad_right("POSSIBLY LOST" ${pos_width} header_pos)

	# 9 accounts for the three " | " column separators
	math(EXPR separator_len "${name_width} + ${def_width} + ${pos_width} + ${err_width} + 9")
	memcheck_pad_right("" ${separator_len} separator_line)
	string(REPLACE " " "-" separator_line "${separator_line}")

	message("")
	message("Memcheck summary:")
	message("${header_name} | ${header_def} | ${header_pos} | ERROR SUMMARY")
	message("${separator_line}")

	list(LENGTH test_names row_count)
	math(EXPR last_index "${row_count} - 1")

	foreach(idx RANGE 0 ${last_index})
		list(GET test_names ${idx} row_name)
		list(GET definitely_lost_col ${idx} row_def)
		list(GET possibly_lost_col ${idx} row_pos)
		list(GET error_summary_col ${idx} row_err)

		memcheck_pad_right("${row_name}" ${name_width} padded_name)
		memcheck_pad_right("${row_def}" ${def_width} padded_def)
		memcheck_pad_right("${row_pos}" ${pos_width} padded_pos)

		message("${padded_name} | ${padded_def} | ${padded_pos} | ${row_err}")
	endforeach()
endfunction()
