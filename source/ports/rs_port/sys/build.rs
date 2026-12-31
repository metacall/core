use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{self, Command},
};

const MAX_SEARCH_DEPTH: usize = 4;

struct DiscoveredLib {
    lib_dir: PathBuf,
    runtime_dir: PathBuf,
    lib_name: String,
    #[cfg(feature = "bindgen")]
    header_dir: PathBuf,
    #[cfg(feature = "bindgen")]
    include_dirs: Vec<PathBuf>,
}

fn target_os() -> String {
    env::var("CARGO_CFG_TARGET_OS").unwrap_or_else(|_| env::consts::OS.to_owned())
}

fn target_env() -> String {
    env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default()
}

fn non_empty_env(var: &str) -> Option<String> {
    env::var(var).ok().filter(|v| !v.is_empty())
}

fn emit_rerun_env_vars() {
    for var in [
        "CMAKE_BINARY_DIR",
        "CMAKE_BUILD_TYPE",
        "PROJECT_OUTPUT_DIR",
        "METACALL_INSTALL_PATH",
        "METACALL_LIB_DIR",
        "METACALL_INCLUDE_DIR",
        "METACALL_LIB_NAME",
    ] {
        println!("cargo::rerun-if-env-changed={var}");
    }
}

/// returns `(filename, link_name)` pairs in priority order for `target_os` and `target_env`.
fn candidate_libs(target_os: &str, target_env: &str) -> Vec<(String, String)> {
    let mut base_names = Vec::new();

    if let Some(explicit) = non_empty_env("METACALL_LIB_NAME") {
        base_names.push(explicit);
    }

    // match Cargo's profile when both debug and release libraries exist
    if env::var("PROFILE").as_deref() == Ok("debug") {
        base_names.push(String::from("metacalld"));
        base_names.push(String::from("metacall"));
    } else {
        base_names.push(String::from("metacall"));
        base_names.push(String::from("metacalld"));
    }

    let mut out = Vec::new();
    for base in base_names {
        let filenames: Vec<String> = match (target_os, target_env) {
            ("windows", "gnu") => vec![
                format!("lib{base}.dll.a"),
                format!("lib{base}.a"),
                format!("{base}.lib"),
            ],
            ("windows", _) => vec![format!("{base}.lib")],
            ("macos", _) => vec![format!("lib{base}.dylib")],
            _ => vec![format!("lib{base}.so")],
        };

        for filename in filenames {
            if !out.iter().any(|(f, _)| f == &filename) {
                out.push((filename, base.clone()));
            }
        }
    }

    out
}

/// bounded non-symlink-following walk so system trees like /usr/lib cannot loop or crawl unrelated subtrees.
fn find_files_bounded(root: &Path, filename: &str, max_depth: usize) -> Vec<PathBuf> {
    let mut matches = Vec::new();
    let mut stack = vec![(root.to_path_buf(), 0usize)];

    while let Some((dir, depth)) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };

        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(ft) = entry.file_type() else {
                continue;
            };

            if ft.is_file() || (ft.is_symlink() && path.is_file()) {
                if path.file_name().and_then(|n| n.to_str()) == Some(filename) {
                    matches.push(path);
                }
            } else if ft.is_dir() && depth < max_depth {
                stack.push((path, depth + 1));
            }
        }
    }

    matches.sort();
    matches
}

fn strip_extended_prefix(path: PathBuf) -> PathBuf {
    match path.to_str().and_then(|s| s.strip_prefix(r"\\?\")) {
        Some(stripped) => PathBuf::from(stripped),
        None => path,
    }
}

fn find_windows_dll(lib_dir: &Path, search_dirs: &[PathBuf], lib_name: &str) -> Option<PathBuf> {
    let dll_name = format!("{lib_name}.dll");
    let mut dirs = Vec::with_capacity(search_dirs.len() + 2);
    dirs.push(lib_dir.to_path_buf());
    // common Windows prefix layout places .lib in <prefix>/lib and .dll in <prefix>/bin
    if let Some(bin_dir) = lib_dir.parent().map(|p| p.join("bin")) {
        dirs.push(bin_dir);
    }
    dirs.extend(search_dirs.iter().cloned());

    for dir in &dirs {
        let files = find_files_bounded(dir, &dll_name, MAX_SEARCH_DEPTH);
        if let Some(first) = files.first() {
            let resolved = fs::canonicalize(first).unwrap_or_else(|_| first.clone());
            if let Some(parent) = resolved.parent() {
                return Some(strip_extended_prefix(parent.to_path_buf()));
            }
        }
    }

    None
}

fn pkg_config_var(var: &str) -> Option<PathBuf> {
    let output = Command::new("pkg-config")
        .args(["--variable", var, "metacall"])
        .output()
        .ok()?;

    if !output.status.success() {
        return None;
    }

    let val = String::from_utf8(output.stdout).ok()?;
    let trimmed = val.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(PathBuf::from(trimmed))
    }
}

fn platform_default_dirs(target_os: &str) -> Result<Vec<PathBuf>, String> {
    match target_os {
        "windows" => {
            let local_app_data = env::var("LOCALAPPDATA")
                .unwrap_or_else(|_| String::from(r"C:\Users\Default\AppData\Local"));
            Ok(vec![PathBuf::from(local_app_data)
                .join("MetaCall")
                .join("metacall")])
        }
        "macos" => Ok(vec![
            PathBuf::from("/opt/homebrew/lib"),
            PathBuf::from("/usr/local/lib"),
        ]),
        "linux" | "freebsd" | "netbsd" | "openbsd" => Ok(vec![
            PathBuf::from("/usr/local/lib"),
            PathBuf::from("/usr/lib"),
            PathBuf::from("/gnu/lib"),
        ]),
        other => Err(format!("target OS {other} is not supported")),
    }
}

fn search_dirs(target_os: &str) -> Result<(Vec<PathBuf>, bool), String> {
    if let Some(lib_dir) = non_empty_env("METACALL_LIB_DIR") {
        return Ok((vec![PathBuf::from(lib_dir)], true));
    }

    if let Some(install_path) = non_empty_env("METACALL_INSTALL_PATH") {
        return Ok((vec![PathBuf::from(install_path)], true));
    }

    let mut dirs = Vec::new();
    if let Some(pc_lib) = pkg_config_var("libdir") {
        dirs.push(pc_lib);
    }
    dirs.extend(platform_default_dirs(target_os)?);
    Ok((dirs, false))
}

#[cfg(feature = "bindgen")]
fn resolve_installed_headers(
    lib_dir: &Path,
    explicit_lib_override: bool,
) -> Result<(PathBuf, Vec<PathBuf>), String> {
    let sibling_include = lib_dir.parent().map(|p| p.join("include"));

    let include_root = if let Some(dir) = non_empty_env("METACALL_INCLUDE_DIR") {
        PathBuf::from(dir)
    } else if explicit_lib_override {
        // prefer headers next to the user-specified library over an unrelated system pkg-config
        if let Some(inc) = sibling_include.filter(|p| p.join("metacall").is_dir()) {
            inc
        } else if let Some(pc_inc) = pkg_config_var("includedir") {
            pc_inc
        } else {
            return Err(format!(
                "could not locate include/metacall near {}; set METACALL_INCLUDE_DIR",
                lib_dir.display()
            ));
        }
    } else if let Some(pc_inc) = pkg_config_var("includedir") {
        pc_inc
    } else if let Some(inc) = sibling_include {
        inc
    } else {
        return Err(format!(
            "library directory {} has no parent for include/ lookup, set METACALL_INCLUDE_DIR",
            lib_dir.display()
        ));
    };

    Ok((include_root.join("metacall"), vec![include_root]))
}

fn discover_in_tree(target_os: &str, target_env: &str) -> Result<Option<DiscoveredLib>, String> {
    let Some(output_dir) = non_empty_env("PROJECT_OUTPUT_DIR") else {
        return Ok(None);
    };

    let lib_dir = PathBuf::from(output_dir);
    let lib_name = match non_empty_env("METACALL_LIB_NAME") {
        Some(name) => name,
        None => match non_empty_env("CMAKE_BUILD_TYPE").as_deref() {
            Some("Debug") => String::from("metacalld"),
            Some(_) => String::from("metacall"),
            // probe output_dir when CMAKE_BUILD_TYPE is unset (manual env or multi-config generator)
            None => candidate_libs(target_os, target_env)
                .into_iter()
                .find(|(file, _)| lib_dir.join(file).exists())
                .map(|(_, name)| name)
                .unwrap_or_else(|| String::from("metacall")),
        },
    };

    #[cfg(feature = "bindgen")]
    let (header_dir, include_dirs) = if let Some(build_dir) = non_empty_env("CMAKE_BINARY_DIR") {
        let build_dir = PathBuf::from(build_dir);
        let manifest_dir = PathBuf::from(
            env::var("CARGO_MANIFEST_DIR").map_err(|e| format!("CARGO_MANIFEST_DIR: {e}"))?,
        );
        // sys/ lives at source/ports/rs_port/sys, four levels below repo root
        let root = manifest_dir
            .ancestors()
            .nth(4)
            .ok_or_else(|| "failed to locate MetaCall repository root".to_owned())?;
        (
            root.join("source/metacall/include/metacall"),
            vec![
                root.join("source/metacall/include"),
                build_dir.join("source/metacall/include"),
                build_dir.join("source/include"),
            ],
        )
    } else if let Some(include_root) = non_empty_env("METACALL_INCLUDE_DIR") {
        let include_root = PathBuf::from(include_root);
        (include_root.join("metacall"), vec![include_root])
    } else {
        return Err(
            "PROJECT_OUTPUT_DIR is set without CMAKE_BINARY_DIR or METACALL_INCLUDE_DIR".to_owned(),
        );
    };

    Ok(Some(DiscoveredLib {
        runtime_dir: lib_dir.clone(),
        lib_dir,
        lib_name,
        #[cfg(feature = "bindgen")]
        header_dir,
        #[cfg(feature = "bindgen")]
        include_dirs,
    }))
}

fn discover_installed(target_os: &str, target_env: &str) -> Result<DiscoveredLib, String> {
    let (dirs, _explicit_override) = search_dirs(target_os)?;
    let candidates = candidate_libs(target_os, target_env);

    for dir in &dirs {
        for (filename, lib_name) in &candidates {
            let files = find_files_bounded(dir, filename, MAX_SEARCH_DEPTH);
            let Some(found) = files.first() else {
                continue;
            };

            // keep link name from the matched soname (e.g. "metacall"), not from a
            // canonicalized versioned target like libmetacall.so.0.x.y
            let parent = found
                .parent()
                .ok_or_else(|| format!("{} has no parent directory", found.display()))?;
            let lib_dir = fs::canonicalize(parent).unwrap_or_else(|_| parent.to_path_buf());

            let (lib_dir, runtime_dir) = if target_os == "windows" {
                let lib_dir = strip_extended_prefix(lib_dir);
                let runtime_dir =
                    find_windows_dll(&lib_dir, &dirs, lib_name).unwrap_or_else(|| {
                        println!(
                            "cargo::warning=could not find {lib_name}.dll, falling back to lib dir"
                        );
                        lib_dir.clone()
                    });
                (lib_dir, runtime_dir)
            } else {
                (lib_dir.clone(), lib_dir)
            };

            #[cfg(feature = "bindgen")]
            let (header_dir, include_dirs) =
                resolve_installed_headers(&lib_dir, _explicit_override)?;

            return Ok(DiscoveredLib {
                lib_dir,
                runtime_dir,
                lib_name: lib_name.clone(),
                #[cfg(feature = "bindgen")]
                header_dir,
                #[cfg(feature = "bindgen")]
                include_dirs,
            });
        }
    }

    let searched = dirs
        .iter()
        .map(|p| p.display().to_string())
        .collect::<Vec<_>>()
        .join(", ");
    let tried = candidates
        .iter()
        .map(|(f, _)| f.as_str())
        .collect::<Vec<_>>()
        .join(", ");

    Err(format!(
        "MetaCall library ({tried}) not found in: {searched}. \
         set METACALL_INSTALL_PATH or METACALL_LIB_DIR, or install from https://github.com/metacall/install"
    ))
}

#[cfg(feature = "bindgen")]
fn generate_bindings(lib: &DiscoveredLib) -> Result<(), String> {
    let out_dir = PathBuf::from(env::var("OUT_DIR").map_err(|e| format!("OUT_DIR: {e}"))?);
    let output = out_dir.join("bindings.rs");
    let umbrella = lib.header_dir.join("metacall.h");

    if !umbrella.is_file() {
        return Err(format!("umbrella header not found: {}", umbrella.display()));
    }

    // watch all sibling headers so edits trigger regeneration while letting metacall.h
    // gate optional headers like metacall_fork.h via METACALL_FORK_SAFE
    let mut headers = fs::read_dir(&lib.header_dir)
        .map_err(|e| format!("failed to read {}: {e}", lib.header_dir.display()))?
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| path.extension().and_then(|e| e.to_str()) == Some("h"))
        .collect::<Vec<_>>();
    headers.sort();
    for header in &headers {
        println!("cargo::rerun-if-changed={}", header.display());
    }

    let umbrella_str = umbrella
        .to_str()
        .ok_or_else(|| format!("non-UTF-8 header path: {}", umbrella.display()))?;

    let mut builder = bindgen::Builder::default()
        .raw_line("#[cfg_attr(rustfmt, rustfmt::skip)]")
        .header(umbrella_str)
        .allowlist_function("metacall.*")
        .allowlist_var("metacall.*")
        .allowlist_var("METACALL_FLAGS_.*")
        // passed as void *ctx to metacall_allocator_create so bindgen cannot reach it by signature
        .allowlist_type("metacall_allocator_std_type")
        .default_macro_constant_type(bindgen::MacroTypeVariation::Signed)
        .rustified_enum("metacall_.*");

    for inc in &lib.include_dirs {
        let inc_str = inc
            .to_str()
            .ok_or_else(|| format!("non-UTF-8 include path: {}", inc.display()))?;
        builder = builder.clang_arg(format!("-I{inc_str}"));
    }

    builder
        .generate()
        .map_err(|e| format!("bindgen failed: {e}"))?
        .write_to_file(&output)
        .map_err(|e| format!("failed to write {}: {e}", output.display()))
}

fn emit_link_directives(lib: &DiscoveredLib) -> Result<(), String> {
    let lib_dir = lib
        .lib_dir
        .to_str()
        .ok_or_else(|| format!("non-UTF-8 lib dir: {}", lib.lib_dir.display()))?;
    let runtime_dir = lib
        .runtime_dir
        .to_str()
        .ok_or_else(|| format!("non-UTF-8 runtime dir: {}", lib.runtime_dir.display()))?;

    println!("cargo::rustc-link-search=native={lib_dir}");
    println!("cargo::rustc-link-lib=dylib={}", lib.lib_name);

    // exposed to direct dependents as DEP_METACALL_* when custom packaging needs them
    println!("cargo::metadata=lib_dir={lib_dir}");
    println!("cargo::metadata=runtime_dir={runtime_dir}");
    println!("cargo::metadata=lib_name={}", lib.lib_name);

    #[cfg(feature = "bindgen")]
    {
        if let Some(inc) = lib.include_dirs.first().and_then(|p| p.to_str()) {
            println!("cargo::metadata=include_dir={inc}");
        }
        if let Ok(joined) = env::join_paths(&lib.include_dirs) {
            if let Some(joined_str) = joined.to_str() {
                println!("cargo::metadata=include_dirs={joined_str}");
            }
        }
    }

    Ok(())
}

fn run() -> Result<(), String> {
    emit_rerun_env_vars();
    let target_os = target_os();
    let target_env = target_env();

    let lib = match discover_in_tree(&target_os, &target_env)? {
        Some(lib) => lib,
        None => discover_installed(&target_os, &target_env)?,
    };

    emit_link_directives(&lib)?;

    #[cfg(feature = "bindgen")]
    generate_bindings(&lib)?;

    Ok(())
}

fn main() {
    if let Err(err) = run() {
        println!("cargo::error={err}");
        process::exit(1);
    }
}
