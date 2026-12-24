//! Integration contracts for reusable native runtime objects.

use std::path::Path;
use std::process::{Child, Command};

/// Starts a native build using an isolated cache directory and output path.
fn build(source: &Path, output: &Path, cache: &Path) -> Child {
    Command::new(env!("CARGO_BIN_EXE_clojure-native"))
        .arg("build")
        .arg(source)
        .arg("-o")
        .arg(output)
        .env_remove("CC")
        .env("CLJN_RUNTIME_CACHE_DIR", cache)
        .spawn()
        .unwrap()
}

/// The completed objects of the cache, sorted, with their modification
/// times: one per runtime module a build linked (#1210).
fn cached_objects(cache: &Path) -> Vec<(std::path::PathBuf, std::time::SystemTime)> {
    let mut objects: Vec<_> = std::fs::read_dir(cache)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "o"))
        .map(|path| {
            let modified = path.metadata().unwrap().modified().unwrap();
            (path, modified)
        })
        .collect();
    objects.sort();
    assert!(!objects.is_empty());
    objects
}

#[test]
fn builds_share_a_runtime_object_and_publish_it_atomically() {
    let project = tempfile::tempdir().unwrap();
    let dir = project.path();
    let cache = dir.join("runtime-cache");
    let source = dir.join("source.clj");
    std::fs::write(&source, "(println (+ 20 22))").unwrap();
    let a = dir.join("app-a");
    let b = dir.join("app-b");
    let mut first = build(&source, &a, &cache);
    let mut second = build(&source, &b, &cache);
    assert!(first.wait().unwrap().success());
    assert!(second.wait().unwrap().success());

    let objects = cached_objects(&cache);
    std::fs::write(&source, "(println (+ 19 23))").unwrap();
    let c = dir.join("app-c");
    assert!(build(&source, &c, &cache).wait().unwrap().success());
    assert_eq!(cached_objects(&cache), objects);

    for path in [a, b, c] {
        let run = Command::new(path).output().unwrap();
        assert!(run.status.success(), "{run:?}");
        assert_eq!(run.stdout, b"42\n");
    }
}

#[test]
fn explicit_c_compiler_preserves_direct_compilation() {
    let project = tempfile::tempdir().unwrap();
    let dir = project.path();
    let cache = dir.join("runtime-cache");
    let source = dir.join("source.clj");
    let output = dir.join("app");
    std::fs::write(&source, "(println 42)").unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_clojure-native"))
        .arg("build")
        .arg(source)
        .arg("-o")
        .arg(&output)
        .env("CC", "cc")
        .env("CLJN_RUNTIME_CACHE_DIR", &cache)
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    assert!(!cache.exists());
    assert_eq!(Command::new(output).output().unwrap().stdout, b"42\n");
}

/// Builds `program` with the default cached link and returns the executable's
/// dynamic-section listing and its standard output.
#[cfg(target_os = "linux")]
fn linked_libraries_and_output(program: &str) -> (String, Vec<u8>) {
    let project = tempfile::tempdir().unwrap();
    let dir = project.path();
    let source = dir.join("source.clj");
    let output = dir.join("app");
    std::fs::write(&source, program).unwrap();
    let cache = dir.join("runtime-cache");
    assert!(build(&source, &output, &cache).wait().unwrap().success());
    let dynamic = Command::new("readelf")
        .arg("-d")
        .arg(&output)
        .output()
        .unwrap();
    assert!(dynamic.status.success(), "{dynamic:?}");
    let run = Command::new(&output).output().unwrap();
    assert!(run.status.success(), "{run:?}");
    (String::from_utf8(dynamic.stdout).unwrap(), run.stdout)
}

#[test]
#[cfg(target_os = "linux")]
fn native_link_omits_libm_when_no_math_operation_is_reachable() {
    let (libraries, stdout) = linked_libraries_and_output("(println (+ 20 22))");
    assert!(!libraries.contains("libm.so"), "{libraries}");
    assert_eq!(stdout, b"42\n");
}

#[test]
#[cfg(target_os = "linux")]
fn native_link_omits_libm_for_the_system_clocks() {
    let (libraries, stdout) = linked_libraries_and_output(
        "(let [t (System/nanoTime)] (println (<= t (System/nanoTime)) (pos? (System/currentTimeMillis))))",
    );
    assert!(!libraries.contains("libm.so"), "{libraries}");
    assert_eq!(stdout, b"true true\n");
}

#[test]
#[cfg(target_os = "linux")]
fn native_link_adds_libm_when_a_math_operation_is_reachable() {
    let (libraries, stdout) =
        linked_libraries_and_output("(println (Math/round (Math/sqrt 16.0)))");
    assert!(libraries.contains("libm.so"), "{libraries}");
    assert_eq!(stdout, b"4\n");
}

#[test]
#[cfg(target_os = "linux")]
fn native_link_discards_unreferenced_functions_and_constants() {
    let project = tempfile::tempdir().unwrap();
    let dir = project.path();
    let cache = dir.join("runtime-cache");
    let source = dir.join("source.clj");
    let output = dir.join("app");
    let dead = "cljn-unreachable-function-constant-91e2";
    let live = "cljn-reachable-function-constant-abc4";
    std::fs::write(
        &source,
        format!("(defn unused [] \"{dead}\") (defn used [] \"{live}\") (println (apply used []))"),
    )
    .unwrap();
    assert!(build(&source, &output, &cache).wait().unwrap().success());
    let binary = std::fs::read(&output).unwrap();
    assert!(!binary
        .windows(dead.len())
        .any(|window| window == dead.as_bytes()));
    assert!(binary
        .windows(live.len())
        .any(|window| window == live.as_bytes()));
    let run = Command::new(output).output().unwrap();
    assert!(run.status.success(), "{run:?}");
    assert_eq!(run.stdout, format!("{live}\n").as_bytes());
}

/// Installs in `bin` a `cc` driver that appends each argument list to `log`
/// and runs the host driver, and returns a `PATH` that selects it first.
#[cfg(target_os = "linux")]
fn logging_driver(bin: &Path, log: &Path) -> std::ffi::OsString {
    let host = Command::new("sh")
        .args(["-c", "command -v cc"])
        .output()
        .unwrap();
    assert!(host.status.success(), "{host:?}");
    let host = String::from_utf8(host.stdout).unwrap();
    std::fs::create_dir_all(bin).unwrap();
    let driver = bin.join("cc");
    let script = format!(
        "#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{}'\nexec '{}' \"$@\"\n",
        log.display(),
        host.trim()
    );
    std::fs::write(&driver, script).unwrap();
    let mut permissions = std::fs::metadata(&driver).unwrap().permissions();
    std::os::unix::fs::PermissionsExt::set_mode(&mut permissions, 0o755);
    std::fs::set_permissions(&driver, permissions).unwrap();
    let mut path = std::ffi::OsString::from(bin);
    path.push(":");
    path.push(std::env::var_os("PATH").unwrap_or_default());
    path
}

/// Builds `source` through the driver on `path` and returns the driver calls.
#[cfg(target_os = "linux")]
fn logged_build(
    source: &Path,
    output: &Path,
    cache: &Path,
    path: &std::ffi::OsStr,
    log: &Path,
) -> String {
    let _ = std::fs::remove_file(log);
    let status = Command::new(env!("CARGO_BIN_EXE_clojure-native"))
        .arg("build")
        .arg(source)
        .arg("-o")
        .arg(output)
        .env_remove("CC")
        .env("PATH", path)
        .env("CLJN_RUNTIME_CACHE_DIR", cache)
        .status()
        .unwrap();
    assert!(status.success());
    std::fs::read_to_string(log).unwrap()
}

#[test]
#[cfg(target_os = "linux")]
fn warm_cache_links_without_preprocessing_the_runtime() {
    let project = tempfile::tempdir().unwrap();
    let dir = project.path();
    let log = dir.join("driver.log");
    let path = logging_driver(&dir.join("bin"), &log);
    let cache = dir.join("runtime-cache");
    let source = dir.join("source.clj");
    let output = dir.join("app");
    std::fs::write(&source, "(println (+ 20 22))").unwrap();

    let cold = logged_build(&source, &output, &cache, &path, &log);
    assert!(cold.lines().any(|call| call.contains("-E")), "{cold}");
    let warm = logged_build(&source, &output, &cache, &path, &log);
    assert!(!warm.lines().any(|call| call.contains("-E")), "{warm}");
    assert_eq!(warm.lines().count(), 1 + 4, "{warm}");
    let run = Command::new(output).output().unwrap();
    assert_eq!(run.stdout, b"42\n");
}

#[test]
#[cfg(target_os = "linux")]
fn a_math_program_links_once_with_the_plan_libraries() {
    let project = tempfile::tempdir().unwrap();
    let dir = project.path();
    let log = dir.join("driver.log");
    let path = logging_driver(&dir.join("bin"), &log);
    let cache = dir.join("runtime-cache");
    let source = dir.join("source.clj");
    let output = dir.join("app");
    std::fs::write(&source, "(println (Math/sqrt 16.0))").unwrap();

    logged_build(&source, &output, &cache, &path, &log);
    let warm = logged_build(&source, &output, &cache, &path, &log);
    let links: Vec<&str> = warm.lines().filter(|call| call.contains(" -o ")).collect();
    assert_eq!(links.len(), 1, "{warm}");
    assert!(links[0].ends_with("-lm"), "{warm}");
    let run = Command::new(output).output().unwrap();
    assert_eq!(run.stdout, b"4.0\n");
}

#[test]
fn a_new_module_adds_its_object_and_reuses_the_others() {
    let project = tempfile::tempdir().unwrap();
    let dir = project.path();
    let cache = dir.join("runtime-cache");
    let plain = dir.join("plain.clj");
    let math = dir.join("math.clj");
    std::fs::write(&plain, "(println (+ 20 22))").unwrap();
    std::fs::write(&math, "(println (Math/sqrt 16.0))").unwrap();
    assert!(build(&plain, &dir.join("plain"), &cache)
        .wait()
        .unwrap()
        .success());
    let before = cached_objects(&cache);
    assert!(build(&math, &dir.join("math"), &cache)
        .wait()
        .unwrap()
        .success());
    let after = cached_objects(&cache);
    assert_eq!(after.len(), before.len() + 1, "{after:?}");
    assert!(
        before.iter().all(|object| after.contains(object)),
        "{after:?}"
    );
    let run = Command::new(dir.join("math")).output().unwrap();
    assert_eq!(run.stdout, b"4.0\n");
}

#[test]
#[cfg(target_os = "linux")]
fn concurrent_cold_builds_compile_each_module_once() {
    let project = tempfile::tempdir().unwrap();
    let dir = project.path();
    let log = dir.join("driver.log");
    let path = logging_driver(&dir.join("bin"), &log);
    let cache = dir.join("runtime-cache");
    let source = dir.join("source.clj");
    std::fs::write(&source, "(println (+ 20 22))").unwrap();
    let builds: Vec<_> = (0..4)
        .map(|i| {
            Command::new(env!("CARGO_BIN_EXE_clojure-native"))
                .arg("build")
                .arg(&source)
                .arg("-o")
                .arg(dir.join(format!("app-{i}")))
                .env_remove("CC")
                .env("PATH", &path)
                .env("CLJN_RUNTIME_CACHE_DIR", &cache)
                .spawn()
                .unwrap()
        })
        .collect();
    for mut build in builds {
        assert!(build.wait().unwrap().success());
    }
    let calls = std::fs::read_to_string(&log).unwrap();
    let compiles = calls
        .lines()
        .filter(|call| call.contains("cpp-output"))
        .count();
    assert_eq!(compiles, cached_objects(&cache).len(), "{calls}");
    for i in 0..4 {
        let run = Command::new(dir.join(format!("app-{i}"))).output().unwrap();
        assert_eq!(run.stdout, b"42\n");
    }
}
