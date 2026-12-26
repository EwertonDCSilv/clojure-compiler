//! Reuses the compiled native C runtime across executable builds.
//!
//! The key covers the preprocessed translation unit and host toolchain identity.
//! A manifest per raw source lets a warm build reuse that key without
//! preprocessing again while its headers are unchanged ([`direct`]). Only the
//! default, non-JVM runtime uses the cache; custom CC and JVM builds
//! retain their original compilation path. Entries are published atomically in
//! a private cache directory, and a cache failure falls back to a normal link.
//! The default link caches one object per runtime module of the program's link
//! plan and links only those ([`modules`], #1210).
//! The default Linux link adds only the platform libraries of the program's
//! link plan ([`clojure_codegen::runtime_modules::link_plan`], #1207): libm
//! only when the program imports the math module.

mod direct;
mod modules;

use clojure_codegen::runtime_modules::{link_plan, LinkPlan, SystemLibrary};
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

/// The x86-64 extension every runtime object is compiled for (ADR-0032,
/// #1381): `__builtin_popcount` of the HAMT bitmaps and the GC becomes the
/// `popcnt` instruction. A binary refuses to start on a CPU without it.
#[cfg(target_arch = "x86_64")]
const ISA_FLAGS: &[&str] = &["-mpopcnt"];

#[cfg(not(target_arch = "x86_64"))]
const ISA_FLAGS: &[&str] = &[];

/// Optimizer parameters for the cached runtime objects only (#1210).
///
/// GCC bounds inlining by a growth percentage of the translation unit, so the
/// smaller unit of one module inlines less than the whole runtime does: hot
/// sequence helpers such as `host_class_p` stayed out of line and Cormen
/// quickselect ran 25% slower. Raising the growth limit restores the
/// whole-runtime inlining for a module. Clang ignores the parameter. Neither
/// the preprocessor runs nor the source-build fallback pass it, so a compiler
/// that warns about it still uses the cache.
#[cfg(target_os = "linux")]
const OBJECT_FLAGS: &[&str] = &["--param=inline-unit-growth=100"];

#[cfg(not(target_os = "linux"))]
const OBJECT_FLAGS: &[&str] = &[];

/// Every flag a cached runtime object is compiled with, as its keys hash them.
fn object_flags() -> impl Iterator<Item = &'static str> {
    RUNTIME_FLAGS
        .iter()
        .chain(ISA_FLAGS)
        .chain(OBJECT_FLAGS)
        .copied()
}

/// The inputs of one executable link.
pub(crate) struct LinkJob<'a> {
    /// The generated program object.
    pub(crate) object: &'a Path,
    /// The runtime C source written for this build.
    pub(crate) runtime: &'a Path,
    /// The executable path.
    pub(crate) output: &'a str,
    /// Driver arguments of the JVM bridge; empty for a native build.
    pub(crate) extra_args: &'a [String],
    /// The runtime symbols the object imports
    /// ([`clojure_codegen::CompiledObject::runtime_symbols`]).
    pub(crate) runtime_symbols: &'a [String],
}

/// Compile/link the executable, using a cached runtime object when available.
/// A rejected cached object is retried through the ordinary source build.
///
/// # Errors
///
/// An I/O error when the driver cannot be started, or when the runtime
/// manifest does not resolve the program's link plan.
pub(crate) fn link(cc: &str, job: &LinkJob) -> io::Result<ExitStatus> {
    let strategy = link_strategy(job.extra_args, std::env::var_os("CC").as_deref());
    let plan =
        link_plan(job.runtime_symbols).map_err(|error| io::Error::other(error.to_string()))?;
    let libraries = library_flags(strategy, &plan);
    if job.extra_args.is_empty() && std::env::var_os("CC").is_none() {
        if let Some(status) = link_cached(cc, job, &plan, strategy, &libraries) {
            return Ok(status);
        }
    }
    link_input(cc, &[job.runtime.to_path_buf()], job, strategy, &libraries)
}

/// Links with cached runtime objects: the plan's module objects (#1210),
/// then, if those cannot be built or linked, the whole runtime's object.
/// `None` when the cache is unavailable or both links fail.
fn link_cached(
    cc: &str,
    job: &LinkJob,
    plan: &LinkPlan,
    strategy: LinkStrategy,
    libraries: &[&str],
) -> Option<ExitStatus> {
    let directory = private_cache()?;
    let toolchain = toolchain_identity(cc)?;
    let mut object_for = |source: &Path| cached_object(cc, &directory, &toolchain, source);
    let linked = |objects: &[PathBuf]| {
        link_input(cc, objects, job, strategy, libraries)
            .ok()
            .filter(ExitStatus::success)
    };
    if let Some(status) = modules::module_objects(job.runtime, plan, &mut object_for)
        .and_then(|objects| linked(&objects))
    {
        return Some(status);
    }
    linked(&[object_for(job.runtime)?])
}

/// How the host driver links the runtime into an executable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LinkStrategy {
    /// Default Linux build: discard unreferenced sections and link only the
    /// platform libraries of the program's link plan.
    CollectedSections,
    /// Custom compiler, JVM bridge or non-Linux host: keep the whole runtime and
    /// always link libm.
    WholeRuntime,
}

/// Choose the link strategy from the build's extra driver arguments and `CC`.
fn link_strategy(extra_args: &[String], cc_override: Option<&OsStr>) -> LinkStrategy {
    if cfg!(target_os = "linux") && extra_args.is_empty() && cc_override.is_none() {
        LinkStrategy::CollectedSections
    } else {
        LinkStrategy::WholeRuntime
    }
}

/// The platform library flags a link passes (#1207).
///
/// A collected link keeps only the runtime modules the program imports, so it
/// needs only their libraries ([`LinkPlan::link_flags`]); a whole-runtime link
/// keeps `cljn_math` and therefore always needs libm.
fn library_flags(strategy: LinkStrategy, plan: &LinkPlan) -> Vec<&'static str> {
    match strategy {
        LinkStrategy::CollectedSections => plan.link_flags(),
        LinkStrategy::WholeRuntime => vec![SystemLibrary::Math.link_flag()],
    }
}

/// Invokes the host driver with the runtime as C source or as precompiled
/// objects.
fn link_input(
    cc: &str,
    runtime: &[PathBuf],
    job: &LinkJob,
    strategy: LinkStrategy,
    libraries: &[&str],
) -> io::Result<ExitStatus> {
    let mut command = Command::new(cc);
    match strategy {
        LinkStrategy::CollectedSections => command.args(RUNTIME_FLAGS).arg("-Wl,--gc-sections"),
        LinkStrategy::WholeRuntime => command.arg("-O3"),
    };
    command.args(ISA_FLAGS);
    command
        .arg(job.object)
        .args(runtime)
        .arg("-o")
        .arg(job.output)
        .args(job.extra_args)
        .args(libraries)
        .status()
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

/// Add a tool executable's path and file stamp to the fingerprint. The stamp
/// changes when a package update replaces the tool, without reading the
/// 34 MB `cc1` on every build.
fn hash_tool(hash: &mut Sha256, name: &OsStr) -> Option<()> {
    let path = executable_path(name)?;
    hash.update(path.to_string_lossy().as_bytes());
    hash.update(format!("{:?}", direct::file_stamp(&path)?).as_bytes());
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
    flagged_key(object_flags(), source, toolchain)
}

/// The key of an object compiled with `flags` from `source` by `toolchain`.
fn flagged_key<'a>(
    flags: impl Iterator<Item = &'a str>,
    source: &[u8],
    toolchain: &[u8],
) -> String {
    let mut hash = Sha256::new();
    hash.update(b"cljn-runtime-object-v2");
    for flag in flags {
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

/// The effective translation unit, including system headers and macros, and
/// the headers the preprocessor read, from the `-MD` rule it writes into a
/// temporary file of `directory`. A missing rule yields no headers.
fn preprocessed_source(
    cc: &str,
    source: &Path,
    directory: &Path,
) -> Option<(Vec<u8>, Vec<PathBuf>)> {
    let rule = tempfile::NamedTempFile::new_in(directory).ok()?;
    let mut args: Vec<&OsStr> = RUNTIME_FLAGS
        .iter()
        .chain(ISA_FLAGS)
        .map(OsStr::new)
        .collect();
    args.extend([OsStr::new("-E"), OsStr::new("-P"), OsStr::new("-MD")]);
    args.extend([
        OsStr::new("-MF"),
        rule.path().as_os_str(),
        source.as_os_str(),
    ]);
    let preprocessed = driver_output(cc, &args)?;
    let rule = std::fs::read_to_string(rule.path()).unwrap_or_default();
    Some((preprocessed, direct::dependency_paths(&rule)))
}

/// The `#include <...>` search directories of `cc` with the runtime flags.
fn search_directories(cc: &str) -> Option<Vec<PathBuf>> {
    let result = Command::new(cc)
        .args(RUNTIME_FLAGS)
        .args(["-x", "c", "-E", "-v", "/dev/null"])
        .stdout(Stdio::null())
        .output()
        .ok()?;
    let verbose = String::from_utf8_lossy(&result.stderr);
    result
        .status
        .success()
        .then(|| direct::search_directories(&verbose))
}

/// The object a current manifest at `manifest` names, if it is cached.
fn recorded_object(directory: &Path, manifest: &Path) -> Option<PathBuf> {
    let manifest = direct::Manifest::parse(&std::fs::read_to_string(manifest).ok()?)?;
    let object = directory.join(format!("{}.o", manifest.object_key));
    (manifest.is_current() && is_cached_object(&object)).then_some(object)
}

/// Publishes the manifest that maps the raw runtime to `object_key`. Best
/// effort: a failure only leaves the next build to preprocess again.
fn record_manifest(
    cc: &str,
    manifest: &Path,
    object_key: String,
    headers: Vec<PathBuf>,
    started: i64,
) {
    let Some(search) = search_directories(cc) else {
        return;
    };
    let inputs = direct::manifest_inputs(headers, search);
    let Some(recorded) = direct::Manifest::record(object_key, &inputs, started) else {
        return;
    };
    let Some(directory) = manifest.parent() else {
        return;
    };
    let Ok(mut temporary) = tempfile::NamedTempFile::new_in(directory) else {
        return;
    };
    if temporary.write_all(recorded.render().as_bytes()).is_ok() {
        let _ = temporary.persist(manifest);
    }
}

/// Seconds since the Unix epoch, rounded down; `None` before the epoch.
fn unix_seconds() -> Option<i64> {
    let elapsed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?;
    i64::try_from(elapsed.as_secs()).ok()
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
        .args(ISA_FLAGS)
        .args(OBJECT_FLAGS)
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

/// Locate or atomically publish the object of runtime translation unit
/// `source` in `directory`. A current manifest for the raw source names the
/// object without preprocessing; otherwise the source is preprocessed,
/// compiled when its object is missing, and the manifest is recorded. One of
/// the concurrent builds that miss the same object compiles it while the
/// others wait on its lock ([`modules::ObjectLock`]); only one complete
/// object becomes the entry.
fn cached_object(cc: &str, directory: &Path, toolchain: &[u8], source: &Path) -> Option<PathBuf> {
    let raw = std::fs::read(source).ok()?;
    let flags: Vec<&str> = object_flags().collect();
    let manifest_key = direct::manifest_key(&raw, &flags, toolchain);
    let manifest = directory.join(format!("{manifest_key}.manifest"));
    if let Some(object) = recorded_object(directory, &manifest) {
        return Some(object);
    }
    let started = unix_seconds()?;
    let (preprocessed, headers) = preprocessed_source(cc, source, directory)?;
    let object_key = cache_key(&preprocessed, toolchain);
    let object = directory.join(format!("{object_key}.o"));
    if !is_cached_object(&object) {
        publish_object(cc, directory, &preprocessed, &object)?;
    }
    record_manifest(cc, &manifest, object_key, headers, started);
    Some(object)
}

/// Compiles `preprocessed` and publishes it as `object`, unless another
/// process publishes it first while this one waits on the object's lock.
fn publish_object(cc: &str, directory: &Path, preprocessed: &[u8], object: &Path) -> Option<()> {
    if let Some(_lock) = modules::ObjectLock::acquire(object) {
        if !is_cached_object(object) {
            let temporary = tempfile::NamedTempFile::new_in(directory).ok()?;
            compile_object(cc, preprocessed, temporary.path())?;
            let _ = temporary.persist_noclobber(object);
        }
    }
    is_cached_object(object).then_some(())
}

#[cfg(test)]
#[path = "../tests/unit/runtime_cache/mod.rs"]
mod tests;
