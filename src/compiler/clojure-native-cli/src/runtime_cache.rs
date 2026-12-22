//! Reuses the compiled native C runtime across executable builds.
//!
//! The key covers the preprocessed translation unit and host toolchain identity.
//! Only the default, non-JVM runtime uses the cache; custom CC and JVM builds
//! retain their original compilation path. Entries are published atomically in
//! a private cache directory, and a cache failure falls back to a normal link.
//! The default Linux link adds libm only when the collected executable needs it.

use sha2::{Digest, Sha256};
use std::ffi::OsStr;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};

/// C runtime flags for independently collectible code and data on Linux.
#[cfg(target_os = "linux")]
const RUNTIME_FLAGS: &[&str] = &["-O3", "-ffunction-sections", "-fdata-sections"];

#[cfg(not(target_os = "linux"))]
const RUNTIME_FLAGS: &[&str] = &["-O3"];

/// Compile/link the executable, using a cached runtime object when available.
/// A rejected cached object is retried through the ordinary source build.
pub(crate) fn link(
    cc: &str,
    object: &Path,
    runtime: &Path,
    output: &str,
    extra_args: &[String],
) -> io::Result<ExitStatus> {
    if extra_args.is_empty() && std::env::var_os("CC").is_none() {
        let cached_status = cached_runtime(cc, runtime)
            .and_then(|cached| link_input(cc, object, &cached, output, extra_args).ok());
        if let Some(status) = cached_status.filter(ExitStatus::success) {
            return Ok(status);
        }
    }
    link_input(cc, object, runtime, output, extra_args)
}

/// How the host driver links the runtime into an executable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LinkPlan {
    /// Default Linux build: discard unreferenced sections and add libm only when
    /// a kept section still needs it.
    CollectedSections,
    /// Custom compiler, JVM bridge or non-Linux host: keep the whole runtime and
    /// always link libm.
    WholeRuntime,
}

/// Choose the link plan from the build's extra driver arguments and `CC`.
fn link_plan(extra_args: &[String], cc_override: Option<&OsStr>) -> LinkPlan {
    if cfg!(target_os = "linux") && extra_args.is_empty() && cc_override.is_none() {
        LinkPlan::CollectedSections
    } else {
        LinkPlan::WholeRuntime
    }
}

/// Invokes the host driver with either C source or a precompiled runtime object.
fn link_input(
    cc: &str,
    object: &Path,
    runtime: &Path,
    output: &str,
    extra_args: &[String],
) -> io::Result<ExitStatus> {
    let plan = link_plan(extra_args, std::env::var_os("CC").as_deref());
    let mut command = Command::new(cc);
    match plan {
        LinkPlan::CollectedSections => command.args(RUNTIME_FLAGS).arg("-Wl,--gc-sections"),
        LinkPlan::WholeRuntime => command.arg("-O3"),
    };
    command
        .arg(object)
        .arg(runtime)
        .arg("-o")
        .arg(output)
        .args(extra_args);
    if plan == LinkPlan::CollectedSections {
        let status = link_without_libm(&mut command)?;
        if status.success() {
            return Ok(status);
        }
    }
    command.arg("-lm").status()
}

/// Links without libm, discarding the driver's diagnostics.
///
/// With `--gc-sections`, `cljn_math` is the runtime's only libm client, and the
/// linker drops it unless the program reaches a `java.lang.Math` operation, so
/// most executables do not map libm at startup. An undefined libm reference
/// fails this attempt; the caller then relinks with `-lm` and reports that
/// attempt's diagnostics, so an unrelated failure stays visible.
fn link_without_libm(command: &mut Command) -> io::Result<ExitStatus> {
    let status = command.stderr(Stdio::null()).status();
    command.stderr(Stdio::inherit());
    status
}

/// Resolve the cache location. An explicitly empty override disables caching.
fn cache_path() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("CLJN_RUNTIME_CACHE_DIR") {
        return (!path.is_empty()).then(|| PathBuf::from(path));
    }
    let root = std::env::var_os("XDG_CACHE_HOME")
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME")
                .filter(|home| !home.is_empty())
                .map(|home| PathBuf::from(home).join(".cache"))
        })?;
    Some(root.join("clojure-native").join("runtime-v2"))
}

/// Accept only a private, real cache directory on Unix.
#[cfg(unix)]
fn private_cache() -> Option<PathBuf> {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};

    let path = cache_path()?;
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&path)
        .ok()?;
    let metadata = std::fs::symlink_metadata(&path).ok()?;
    (metadata.is_dir() && metadata.permissions().mode() & 0o077 == 0).then_some(path)
}

/// Platforms without the Unix private-directory contract use ordinary builds.
#[cfg(not(unix))]
fn private_cache() -> Option<PathBuf> {
    None
}

/// Return successful driver output; diagnostics trigger the ordinary build path.
fn driver_output(cc: &str, args: &[&OsStr]) -> Option<Vec<u8>> {
    let result = Command::new(cc).args(args).output().ok()?;
    (result.status.success() && result.stderr.is_empty()).then_some(result.stdout)
}

/// Resolve an executable's real path using the same PATH as the driver.
fn executable_path(name: &OsStr) -> Option<PathBuf> {
    let path = Path::new(name);
    if path.components().count() > 1 {
        return path.canonicalize().ok();
    }
    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|directory| directory.join(path))
        .find(|candidate| candidate.is_file())?
        .canonicalize()
        .ok()
}

/// Add a tool executable's path and SHA-256 content identity to the fingerprint.
fn hash_tool(hash: &mut Sha256, name: &OsStr) -> Option<()> {
    let path = executable_path(name)?;
    hash.update(path.to_string_lossy().as_bytes());
    hash.update(Sha256::digest(std::fs::read(path).ok()?));
    Some(())
}

/// Fingerprint the C driver, target, frontend and assembler used for the object.
fn toolchain_identity(cc: &str) -> Option<Vec<u8>> {
    let mut hash = Sha256::new();
    hash_tool(&mut hash, OsStr::new(cc))?;
    for option in ["--version", "-dumpmachine"] {
        hash.update(driver_output(cc, &[OsStr::new(option)])?);
    }
    for option in ["-print-prog-name=cc1", "-print-prog-name=as"] {
        let output = driver_output(cc, &[OsStr::new(option)])?;
        let name = std::str::from_utf8(&output).ok()?.trim();
        hash_tool(&mut hash, OsStr::new(name))?;
    }
    Some(hash.finalize().to_vec())
}

/// Content key includes a format version, flags, toolchain and effective source.
fn cache_key(source: &[u8], toolchain: &[u8]) -> String {
    let mut hash = Sha256::new();
    hash.update(b"cljn-runtime-object-v2");
    for flag in RUNTIME_FLAGS {
        hash.update(flag.as_bytes());
        hash.update([0]);
    }
    hash.update((toolchain.len() as u64).to_le_bytes());
    hash.update(toolchain);
    hash.update(source);
    hash.finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Hash the effective translation unit, including system headers and macros.
fn preprocessed_source(cc: &str, source: &Path) -> Option<Vec<u8>> {
    let mut args: Vec<&OsStr> = RUNTIME_FLAGS.iter().map(OsStr::new).collect();
    args.extend([OsStr::new("-E"), OsStr::new("-P"), source.as_os_str()]);
    driver_output(cc, &args)
}

/// Accept a regular object entry without following symlinks.
fn is_cached_object(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_file())
}

/// Compile the exact preprocessed bytes hashed into the key. Keep diagnostics
/// from the driver and always reap the process, even if writing stdin fails.
fn compile_object(cc: &str, source: &[u8], object: &Path) -> Option<()> {
    let mut child = Command::new(cc)
        .args(RUNTIME_FLAGS)
        .args(["-x", "cpp-output", "-c", "-", "-o"])
        .arg(object)
        .stdin(Stdio::piped())
        .spawn()
        .ok()?;
    let written = child
        .stdin
        .take()
        .expect("piped compiler stdin")
        .write_all(source);
    let status = child.wait().ok()?;
    (written.is_ok() && status.success()).then_some(())
}

/// Locate or atomically publish a runtime object. Concurrent builds may
/// compile the same input, but only one complete object becomes the entry.
fn cached_runtime(cc: &str, source: &Path) -> Option<PathBuf> {
    let directory = private_cache()?;
    let preprocessed = preprocessed_source(cc, source)?;
    let toolchain = toolchain_identity(cc)?;
    let object = directory.join(format!("{}.o", cache_key(&preprocessed, &toolchain)));
    if is_cached_object(&object) {
        return Some(object);
    }
    let temporary = tempfile::NamedTempFile::new_in(directory).ok()?;
    compile_object(cc, &preprocessed, temporary.path())?;
    let _ = temporary.persist_noclobber(&object);
    is_cached_object(&object).then_some(object)
}

#[cfg(test)]
#[path = "../tests/unit/runtime_cache/mod.rs"]
mod tests;
