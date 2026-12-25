//! Per-module runtime objects (#1210).
//!
//! The default native link compiles each runtime module of the program's
//! link plan ([`clojure_codegen::runtime_modules::link_plan`]) as its own
//! translation unit ([`module_source`]) and caches its object under its own
//! key, so a change to one module recompiles that module only, and a
//! program links only the modules it uses. One process compiles a missing
//! object while the others wait on its lock ([`ObjectLock`]); every entry
//! is published atomically, so a reader never sees a partial object.

use clojure_codegen::runtime_modules::{module_source, LinkPlan, MODULES};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

/// How long a build waits for another process to publish an object before
/// compiling it itself.
const LOCK_WAIT: Duration = Duration::from_secs(120);
/// The age past which a lock is left by a process that died while compiling.
const STALE_LOCK: Duration = Duration::from_secs(600);
/// The pause between two checks for a published object.
const LOCK_POLL: Duration = Duration::from_millis(50);

/// The cached object of each module of `plan`, in plan order.
///
/// `object_for` locates or publishes the object of one translation unit, as
/// [`super::cached_object`] does. Each module source is written next to
/// `runtime`, with the module id in its name, and removed afterwards.
/// Returns `None` when any module cannot be cached; the caller then links
/// the whole runtime.
pub(super) fn module_objects(
    runtime: &Path,
    plan: &LinkPlan,
    mut object_for: impl FnMut(&Path) -> Option<PathBuf>,
) -> Option<Vec<PathBuf>> {
    plan.modules
        .iter()
        .map(|id| {
            let module = MODULES.iter().find(|module| module.id == *id)?;
            let source = module_source_path(runtime, id);
            std::fs::write(&source, module_source(module)).ok()?;
            let object = object_for(&source);
            let _ = std::fs::remove_file(&source);
            object
        })
        .collect()
}

/// The path the source of module `id` is written to, beside `runtime`.
fn module_source_path(runtime: &Path, id: &str) -> PathBuf {
    let mut name = runtime.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{id}.c"));
    runtime.with_file_name(name)
}

/// The lock a process holds while it compiles `object`, removed on drop.
pub(super) struct ObjectLock(PathBuf);

impl ObjectLock {
    /// Takes the lock of `object`, or waits for the process that holds it.
    ///
    /// Returns `Some(lock)` when this process should compile the object, and
    /// `None` when another process published it meanwhile. A lock older than
    /// [`STALE_LOCK`], or one still held after [`LOCK_WAIT`], is broken, so
    /// a crashed build never blocks the cache.
    pub(super) fn acquire(object: &Path) -> Option<Self> {
        let path = lock_path(object);
        let deadline = Instant::now() + LOCK_WAIT;
        loop {
            if object.is_file() {
                return None;
            }
            if create_lock(&path) {
                return Some(ObjectLock(path));
            }
            if Instant::now() >= deadline || is_stale(&path) {
                let _ = std::fs::remove_file(&path);
                continue;
            }
            std::thread::sleep(LOCK_POLL);
        }
    }
}

impl Drop for ObjectLock {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// The lock file of `object`.
fn lock_path(object: &Path) -> PathBuf {
    object.with_extension("lock")
}

/// Atomically creates the lock file at `path`; `false` when it exists.
fn create_lock(path: &Path) -> bool {
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .is_ok()
}

/// Whether the lock at `path` is older than [`STALE_LOCK`].
fn is_stale(path: &Path) -> bool {
    std::fs::metadata(path)
        .and_then(|metadata| metadata.modified())
        .ok()
        .and_then(|modified| SystemTime::now().duration_since(modified).ok())
        .is_some_and(|age| age > STALE_LOCK)
}

#[cfg(test)]
#[path = "../../tests/unit/runtime_cache/modules/mod.rs"]
mod tests;
