mod common;

use metacall::{LoadError, MetaCall, Tag};
use std::{env, fs, path::PathBuf};

const SCRIPT1: &str = "function greet1() { return 'hi there!'; }\nmodule.exports = { greet1 };";
const SCRIPT2: &str = "function greet2() { return 'hi there!'; }\nmodule.exports = { greet2 };";
const SCRIPT3: &str = "console.log('Hello world');";
const SCRIPT4: &str = "function greet4() { return 'hi there!'; }\nmodule.exports = { greet4 };";
const SCRIPT5: &str = "function greet5() { return 'hi there!'; }\nmodule.exports = { greet5 };";

#[test]
fn loaders_valid_and_invalid_paths() {
    let mc = MetaCall::builder().log_null().init().unwrap();

    // unconditional load validation errors (independent of optional loaders).
    assert!(matches!(
        mc.load(Tag::NodeJS).files([] as [&str; 0]),
        Err(LoadError::EmptyPaths)
    ));
    assert!(matches!(
        mc.load(Tag::NodeJS).memory("bad\0src"),
        Err(LoadError::NulByte)
    ));
    assert!(matches!(
        mc.load(Tag::Custom("bad\0tag".into())).memory("x"),
        Err(LoadError::NulByte)
    ));

    let scripts_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join("tests/scripts");
    // JSM loader is not implemented, so loading must fail with FromFile.
    assert!(matches!(
        mc.load(Tag::JSM).file(scripts_dir.join("script.js")),
        Err(LoadError::FromFile { tag, .. }) if tag == "jsm"
    ));

    if !common::ensure_loader(&mc, Tag::NodeJS, |mc| mc.load(Tag::NodeJS).memory(SCRIPT1)) {
        return;
    }

    assert_eq!(mc.call::<String>("greet1", ()).unwrap(), "hi there!");
    mc.load(Tag::NodeJS).memory(SCRIPT3).unwrap();

    // nonexistent file and invalid syntax fail with structured LoadError variants.
    assert!(matches!(
        mc.load(Tag::NodeJS).file(scripts_dir.join("whatever.yeet")),
        Err(LoadError::FromFile { tag, .. }) if tag == "node"
    ));
    assert!(matches!(
        mc.load(Tag::NodeJS).memory("Invalid code!"),
        Err(LoadError::FromMemory { tag }) if tag == "node"
    ));

    // load single file and multiple files from a temporary directory with RAII cleanup.
    struct TempFiles(Vec<PathBuf>);
    impl Drop for TempFiles {
        fn drop(&mut self) {
            for p in &self.0 {
                let _ = fs::remove_file(p);
            }
        }
    }

    let temp_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join("target/tmp");
    fs::create_dir_all(&temp_dir).unwrap();

    let single_path = temp_dir.join("greet2_v06.js");
    let multi_paths = [
        temp_dir.join("greet4_v06.js"),
        temp_dir.join("greet5_v06.js"),
    ];
    let _cleanup = TempFiles(vec![
        single_path.clone(),
        multi_paths[0].clone(),
        multi_paths[1].clone(),
    ]);

    fs::write(&single_path, SCRIPT2).unwrap();
    mc.load(Tag::NodeJS).file(&single_path).unwrap();
    assert_eq!(mc.call::<String>("greet2", ()).unwrap(), "hi there!");

    for (path, script) in multi_paths.iter().zip([SCRIPT4, SCRIPT5]) {
        fs::write(path, script).unwrap();
    }
    mc.load(Tag::NodeJS).files(&multi_paths).unwrap();

    assert_eq!(mc.call::<String>("greet4", ()).unwrap(), "hi there!");
    assert_eq!(mc.call::<String>("greet5", ()).unwrap(), "hi there!");

    let info = mc.inspect().unwrap();
    assert!(info.contains("greet4"));

    mc.try_destroy().unwrap();
}
