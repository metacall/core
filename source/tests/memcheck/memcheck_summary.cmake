function(memcheck_pad_right text width out_var)
	string(LENGTH "${text}" len)
	math(EXPR pad "${width} - ${len}")
	string(REPEAT " " ${pad} spaces)
	set(${out_var} "${text}${spaces}" PARENT_SCOPE)
endfunction()

# A log can hold one summary per process (--trace-children=yes), and a forked
# child re-reports what it inherited, so show the worst process instead of a sum.
function(memcheck_worst lines label out_var)
	set(worst "N/A")
	set(max -1)

	foreach(line IN LISTS lines)
		if(line MATCHES "${label}: +(([0-9,]+) .*)")
			set(text "${CMAKE_MATCH_1}")
			string(REPLACE "," "" count "${CMAKE_MATCH_2}")

			if(count GREATER max)
				set(max "${count}")
				set(worst "${text}")
			endif()
		endif()
	endforeach()

	set(${out_var} "${worst}" PARENT_SCOPE)
endfunction()

function(memcheck_parse_log log_path out_definitely_lost out_still_reachable out_error_summary)
	file(STRINGS "${log_path}" lines
		REGEX "(definitely lost:|still reachable:|All heap blocks were freed|ERROR SUMMARY:)"
	)

	# Valgrind prints no LEAK SUMMARY for a process that freed everything
	if(lines MATCHES "All heap blocks were freed")
		list(APPEND lines "definitely lost: 0 bytes in 0 blocks" "still reachable: 0 bytes in 0 blocks")
	endif()

	memcheck_worst("${lines}" "definitely lost" definitely_lost)
	memcheck_worst("${lines}" "still reachable" still_reachable)
	memcheck_worst("${lines}" "ERROR SUMMARY" error_summary)

	set(${out_definitely_lost} "${definitely_lost}" PARENT_SCOPE)
	set(${out_still_reachable} "${still_reachable}" PARENT_SCOPE)
	set(${out_error_summary} "${error_summary}" PARENT_SCOPE)
endfunction()

# Uses `ctest -N` instead of DynamicAnalysis.xml because DynamicAnalysis.xml
# omits passing tests with zero defects, whereas MemoryChecker.<N>.log exists for all.
function(memcheck_print_summary_table)
	execute_process(
		COMMAND ${CMAKE_CTEST_COMMAND}
			-N
		OUTPUT_VARIABLE ctest_list_output
	)

	string(REGEX MATCHALL "#[0-9]+: [^\r\n]+" ctest_tests "${ctest_list_output}")

	set(test_names)
	set(definitely_lost_col)
	set(still_reachable_col)
	set(error_summary_col)

	set(name_width 4)
	set(def_width 15)
	set(reach_width 15)
	set(err_width 13)

	foreach(ctest_test IN LISTS ctest_tests)
		string(REGEX MATCH "^#([0-9]+): (.+)$" match "${ctest_test}")
		set(test_number "${CMAKE_MATCH_1}")
		set(test_name "${CMAKE_MATCH_2}")
		set(log_path "${CMAKE_BINARY_DIR}/Testing/Temporary/MemoryChecker.${test_number}.log")

		if(NOT EXISTS "${log_path}")
			continue()
		endif()

		memcheck_parse_log("${log_path}" def_val reach_val err_val)

		list(APPEND test_names "${test_name}")
		list(APPEND definitely_lost_col "${def_val}")
		list(APPEND still_reachable_col "${reach_val}")
		list(APPEND error_summary_col "${err_val}")

		string(LENGTH "${test_name}" len)
		if(len GREATER name_width)
			set(name_width ${len})
		endif()

		string(LENGTH "${def_val}" len)
		if(len GREATER def_width)
			set(def_width ${len})
		endif()

		string(LENGTH "${reach_val}" len)
		if(len GREATER reach_width)
			set(reach_width ${len})
		endif()

		string(LENGTH "${err_val}" len)
		if(len GREATER err_width)
			set(err_width ${len})
		endif()
	endforeach()

	if(NOT test_names)
		return()
	endif()

	memcheck_pad_right("TEST" ${name_width} header_name)
	memcheck_pad_right("DEFINITELY LOST" ${def_width} header_def)
	memcheck_pad_right("STILL REACHABLE" ${reach_width} header_reach)

	math(EXPR separator_len "${name_width} + ${def_width} + ${reach_width} + ${err_width} + 9")
	string(REPEAT "-" ${separator_len} separator_line)

	message("")
	message("Memcheck summary:")
	message("${header_name} | ${header_def} | ${header_reach} | ERROR SUMMARY")
	message("${separator_line}")

	list(LENGTH test_names row_count)
	math(EXPR last_index "${row_count} - 1")

	foreach(idx RANGE 0 ${last_index})
		list(GET test_names ${idx} row_name)
		list(GET definitely_lost_col ${idx} row_def)
		list(GET still_reachable_col ${idx} row_reach)
		list(GET error_summary_col ${idx} row_err)

		memcheck_pad_right("${row_name}" ${name_width} padded_name)
		memcheck_pad_right("${row_def}" ${def_width} padded_def)
		memcheck_pad_right("${row_reach}" ${reach_width} padded_reach)

		message("${padded_name} | ${padded_def} | ${padded_reach} | ${row_err}")
	endforeach()
endfunction()
