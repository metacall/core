use metacall::{
    initialize, is_initialized,
    load::{self, Tag},
    metacall_no_arg,
};
use std::{
    env,
    fs::{self, File},
    io::Write,
    path::PathBuf,
};

// Two different names to avoid conflicts when testing both load_from_memory and load_from_files
// in a single test.
const SCRIPT1: &str = "function greet1() { return 'hi there!' } \nmodule.exports = { greet1 }";
const SCRIPT2: &str = "function greet2() { return 'hi there!' } \nmodule.exports = { greet2 };";
const SCRIPT3: &str = "console.log('Hello world')";
const SCRIPT4: &str = "function greet4() { return 'hi there!' } \nmodule.exports = { greet4 };";
const SCRIPT5: &str = "function greet5() { return 'hi there!' } \nmodule.exports = { greet5 };";

fn call_greet(test: &str, num: u32) {
    let out = metacall_no_arg::<String>(format!("greet{}", num)).unwrap();
    assert_eq!(out.as_str(), "hi there!", "Testing {}", test);
}

fn load_from_memory_test() {
    load::from_memory(Tag::NodeJS, SCRIPT1, None).unwrap();

    call_greet("load_from_memory", 1);

    load::from_memory(Tag::NodeJS, SCRIPT3, None).unwrap();
}

fn load_from_file_test() {
    // Finding a temporary address to store the temporary js file
    let temp_js_pathbuf =
        PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join("target/tmp/greet.js");
    let temp_js_path = temp_js_pathbuf.to_str().unwrap();

    // Writing to that file
    let mut temp_js = File::create(&temp_js_pathbuf).unwrap();
    temp_js.write_all(SCRIPT2.as_bytes()).unwrap();
    temp_js.flush().unwrap();

    load::from_single_file(Tag::NodeJS, temp_js_path, None).unwrap();

    call_greet("load_from_file", 2);

    // Removing that file
    fs::remove_file(temp_js_pathbuf).unwrap();
}

fn load_from_multiple_files_test() {
    let temp_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join("target/tmp");
    let temp_js_pathbufs = [temp_dir.join("greet4.js"), temp_dir.join("greet5.js")];

    for (pathbuf, script) in temp_js_pathbufs.iter().zip([SCRIPT4, SCRIPT5]) {
        fs::write(pathbuf, script).unwrap();
    }

    // All the paths must reach the loader, not only the last one
    load::from_file(Tag::NodeJS, &temp_js_pathbufs, None).unwrap();

    call_greet("load_from_multiple_files", 4);
    call_greet("load_from_multiple_files", 5);

    for pathbuf in temp_js_pathbufs {
        fs::remove_file(pathbuf).unwrap();
    }
}

#[test]
fn loaders() {
    let _d = initialize().unwrap();

    assert!(is_initialized());

    // Testing load_from_memory
    load_from_memory_test();

    // Testing load_from_files
    load_from_file_test();

    // Testing load_from_files with more than one file
    load_from_multiple_files_test();
}
