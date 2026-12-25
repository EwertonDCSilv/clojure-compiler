//! The runtime's file and path primitives (`runtime/130_io.c`), which the
//! compiled core's `java.io.File` members and `clojure.java.io` functions
//! call (#1358).
//!
//! `file-exists?`, `file?`, `directory?`, `file-size`, `file-modified`,
//! `list-dir` and `delete-file` query or change the file system as the
//! runtime's `stat`, `opendir` and `remove` calls do; `path-absolute` and
//! `path-normalize` are lexical; `real-path` resolves symbolic links and
//! `process-cwd` names the working directory. A failure the runtime throws
//! as structured I/O ex-data is an interpreter error here.
//!
//! INVARIANT: the semantics match the `cljn_*` functions of `130_io.c` of
//! the same names; a change there must change this module too.

use super::install_fn;
use crate::Interp;
use clojure_value::{PVec, Value};
use std::time::UNIX_EPOCH;

/// A primitive over one path string.
type PathPrimitive = fn(&str) -> Result<Value, String>;

/// The path primitives, by name.
const PATH_PRIMITIVES: [(&str, PathPrimitive); 10] = [
    ("file-exists?", |path| {
        Ok(Value::Bool(std::fs::metadata(path).is_ok()))
    }),
    ("file?", |path| {
        Ok(Value::Bool(
            std::fs::metadata(path).is_ok_and(|m| m.is_file()),
        ))
    }),
    ("directory?", |path| {
        Ok(Value::Bool(
            std::fs::metadata(path).is_ok_and(|m| m.is_dir()),
        ))
    }),
    ("file-size", file_size),
    ("file-modified", file_modified),
    ("list-dir", list_dir),
    ("delete-file", delete_file),
    ("path-absolute", |path| {
        Ok(Value::Bool(path.starts_with('/')))
    }),
    ("path-normalize", |path| Ok(Value::str(normalize(path)))),
    ("real-path", real_path),
];

/// Installs the file and path primitives.
pub(super) fn install(it: &mut Interp) {
    for (name, primitive) in PATH_PRIMITIVES {
        install_fn(it, name, move |args| match args {
            [Value::Str(path)] => primitive(path),
            _ => Err(format!("{name}: path deve ser string")),
        });
    }
    install_fn(it, "process-cwd", |_| {
        let cwd = std::env::current_dir().map_err(|e| format!("cwd: {e}"))?;
        Ok(Value::str(cwd.to_string_lossy()))
    });
}

/// The size of the file at `path` in bytes.
fn file_size(path: &str) -> Result<Value, String> {
    let metadata = std::fs::metadata(path).map_err(|e| format!("file-size: {path}: {e}"))?;
    Ok(Value::Int(
        i64::try_from(metadata.len()).unwrap_or(i64::MAX),
    ))
}

/// The last-modified time of `path` in whole seconds since the epoch.
fn file_modified(path: &str) -> Result<Value, String> {
    let failure = |e: std::io::Error| format!("file-modified: {path}: {e}");
    let modified = std::fs::metadata(path)
        .and_then(|m| m.modified())
        .map_err(failure)?;
    let seconds = modified
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    Ok(Value::Int(i64::try_from(seconds).unwrap_or(i64::MAX)))
}

/// The names of the entries of directory `path`, without `.` and `..`.
fn list_dir(path: &str) -> Result<Value, String> {
    let failure = |e: std::io::Error| format!("list-dir: {path}: {e}");
    let names = std::fs::read_dir(path)
        .map_err(failure)?
        .map(|entry| entry.map(|e| Value::str(e.file_name().to_string_lossy())))
        .collect::<Result<Vec<Value>, _>>()
        .map_err(failure)?;
    Ok(Value::Vector(PVec::from(names)))
}

/// Removes the file or empty directory at `path`, as remove(3) does.
fn delete_file(path: &str) -> Result<Value, String> {
    let failure = |e: std::io::Error| format!("delete-file: {path}: {e}");
    let is_dir = std::fs::symlink_metadata(path).map_err(failure)?.is_dir();
    if is_dir {
        std::fs::remove_dir(path).map_err(failure)?;
    } else {
        std::fs::remove_file(path).map_err(failure)?;
    }
    Ok(Value::Nil)
}

/// The canonical absolute form of `path`, following symbolic links.
fn real_path(path: &str) -> Result<Value, String> {
    let resolved = std::fs::canonicalize(path).map_err(|e| format!("real-path: {path}: {e}"))?;
    Ok(Value::str(resolved.to_string_lossy()))
}

/// `path` with `.` segments and empty segments removed and each `..`
/// resolved against the segment before it, without touching the file
/// system: a `..` above the root is dropped and a leading `..` of a relative
/// path kept; `.` for an empty relative result.
fn normalize(path: &str) -> String {
    let absolute = path.starts_with('/');
    let mut kept: Vec<&str> = Vec::new();
    for segment in path.split('/').filter(|s| !s.is_empty() && *s != ".") {
        match (segment, kept.last()) {
            ("..", Some(last)) if *last != ".." => {
                kept.pop();
            }
            ("..", _) if absolute => {}
            _ => kept.push(segment),
        }
    }
    let joined = kept.join("/");
    match (absolute, joined.is_empty()) {
        (true, _) => format!("/{joined}"),
        (false, true) => ".".to_string(),
        (false, false) => joined,
    }
}

#[cfg(test)]
#[path = "../../tests/unit/files/mod.rs"]
mod tests;
