//! Direct-mode lookup of cached runtime objects (#1245).
//!
//! The object key hashes the preprocessed runtime, which costs one `cc -E`
//! of the whole translation unit per build. A manifest records, for the raw
//! runtime source and toolchain, the object key that preprocessing produced
//! and the file stamps of every input that could change it: each header the
//! preprocessor read and each directory it searched. A later build with the
//! same raw source reuses that key while every stamp still matches, and
//! preprocesses again otherwise.
//!
//! INVARIANT: a stamp (device, inode, size, modification and change times)
//! changes whenever a file is replaced or written, and a directory's stamp
//! changes when an entry is added to or removed from it. A header installed
//! in an existing subdirectory of an earlier search directory, which would
//! shadow a later header, is not detected; an empty `CLJN_RUNTIME_CACHE_DIR`
//! disables the cache.

use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

/// First line of every manifest; a manifest with another header is ignored.
const MANIFEST_HEADER: &str = "cljn-runtime-manifest-v1";

/// Environment variables that change where the C driver finds its headers
/// and programs.
const DRIVER_ENVIRONMENT: &[&str] = &[
    "CPATH",
    "C_INCLUDE_PATH",
    "GCC_EXEC_PREFIX",
    "COMPILER_PATH",
];

/// Identity of one file or directory at the time a manifest was recorded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct FileStamp {
    device: u64,
    inode: u64,
    size: u64,
    modified: (i64, i64),
    changed: (i64, i64),
}

/// Reads the stamp of `path`, following symlinks as the driver does.
#[cfg(unix)]
pub(super) fn file_stamp(path: &Path) -> Option<FileStamp> {
    use std::os::unix::fs::MetadataExt;

    let metadata = std::fs::metadata(path).ok()?;
    Some(FileStamp {
        device: metadata.dev(),
        inode: metadata.ino(),
        size: metadata.size(),
        modified: (metadata.mtime(), metadata.mtime_nsec()),
        changed: (metadata.ctime(), metadata.ctime_nsec()),
    })
}

/// Platforms without Unix metadata never record a manifest.
#[cfg(not(unix))]
pub(super) fn file_stamp(_path: &Path) -> Option<FileStamp> {
    None
}

/// An input whose stamp a manifest checks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Input {
    path: PathBuf,
    stamp: FileStamp,
}

/// The object key preprocessing produced, and the inputs it depended on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Manifest {
    pub(super) object_key: String,
    inputs: Vec<Input>,
}

impl Manifest {
    /// Stamps each of `paths` now. Returns `None` when one cannot be read,
    /// when a path holds a newline, which the manifest format cannot store,
    /// or when an input changed at or after `started`, the Unix second at
    /// which preprocessing began: the preprocessor may have read it before
    /// that change, so its stamp would not match the object key.
    pub(super) fn record(object_key: String, paths: &[PathBuf], started: i64) -> Option<Self> {
        let inputs = paths
            .iter()
            .map(|path| record_input(path, started))
            .collect::<Option<Vec<_>>>()?;
        Some(Self { object_key, inputs })
    }

    /// Whether every recorded input still has its recorded stamp.
    pub(super) fn is_current(&self) -> bool {
        self.inputs
            .iter()
            .all(|input| file_stamp(&input.path) == Some(input.stamp))
    }

    /// Serializes the manifest: a header, the object key, then one input per
    /// line, its path last so that it may contain spaces.
    pub(super) fn render(&self) -> String {
        let mut text = format!("{MANIFEST_HEADER}\n{}\n", self.object_key);
        for Input { path, stamp } in &self.inputs {
            let (modified, modified_ns) = stamp.modified;
            let (changed, changed_ns) = stamp.changed;
            text.push_str(&format!(
                "{} {} {} {modified} {modified_ns} {changed} {changed_ns} {}\n",
                stamp.device,
                stamp.inode,
                stamp.size,
                path.display()
            ));
        }
        text
    }

    /// Parses [`Manifest::render`] output; any malformed line rejects it.
    pub(super) fn parse(text: &str) -> Option<Self> {
        let mut lines = text.lines();
        (lines.next()? == MANIFEST_HEADER).then_some(())?;
        let object_key = lines.next()?.to_string();
        let is_key = object_key.len() == 64 && object_key.bytes().all(|b| b.is_ascii_hexdigit());
        is_key.then_some(())?;
        let inputs = lines.map(parse_input).collect::<Option<Vec<_>>>()?;
        Some(Self { object_key, inputs })
    }
}

/// Stamps one manifest input, under the conditions of [`Manifest::record`].
fn record_input(path: &Path, started: i64) -> Option<Input> {
    (!path.to_str()?.contains('\n')).then_some(())?;
    let stamp = file_stamp(path)?;
    (stamp.modified.0 < started && stamp.changed.0 < started).then_some(())?;
    Some(Input {
        path: path.to_path_buf(),
        stamp,
    })
}

/// Parses one `device inode size mtime mtime_ns ctime ctime_ns path` line.
fn parse_input(line: &str) -> Option<Input> {
    let mut fields = line.splitn(8, ' ');
    let mut number = || fields.next()?.parse::<i64>().ok();
    let [device, inode, size, modified, modified_ns, changed, changed_ns] =
        [(); 7].map(|()| number());
    let stamp = FileStamp {
        device: u64::try_from(device?).ok()?,
        inode: u64::try_from(inode?).ok()?,
        size: u64::try_from(size?).ok()?,
        modified: (modified?, modified_ns?),
        changed: (changed?, changed_ns?),
    };
    let path = PathBuf::from(fields.next().filter(|path| !path.is_empty())?);
    Some(Input { path, stamp })
}

/// Names the manifest of a raw runtime source built with `flags` by the
/// toolchain `toolchain`, under the current driver environment.
pub(super) fn manifest_key(source: &[u8], flags: &[&str], toolchain: &[u8]) -> String {
    let environment: Vec<_> = DRIVER_ENVIRONMENT.iter().map(std::env::var_os).collect();
    manifest_key_with(source, flags, toolchain, &environment)
}

/// [`manifest_key`] with the driver environment given explicitly.
fn manifest_key_with(
    source: &[u8],
    flags: &[&str],
    toolchain: &[u8],
    environment: &[Option<std::ffi::OsString>],
) -> String {
    let mut hash = Sha256::new();
    hash.update(MANIFEST_HEADER.as_bytes());
    for field in flags.iter().map(|flag| flag.as_bytes()).chain([toolchain]) {
        hash.update((field.len() as u64).to_le_bytes());
        hash.update(field);
    }
    for value in environment {
        let bytes = value.as_ref().map(|value| value.to_string_lossy());
        hash.update(format!("{:?}", bytes.as_deref()).as_bytes());
    }
    hash.update(source);
    hash.finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Lists the prerequisites of a make rule written by `-MD`, except the
/// first, which is the source file itself.
pub(super) fn dependency_paths(rule: &str) -> Vec<PathBuf> {
    let joined = rule.replace("\\\n", " ");
    let Some((_, prerequisites)) = joined.split_once(": ") else {
        return Vec::new();
    };
    let mut paths = Vec::new();
    let mut current = String::new();
    let mut characters = prerequisites.chars();
    while let Some(character) = characters.next() {
        match character {
            '\\' => current.extend(characters.next()),
            ' ' | '\t' | '\n' => push_path(&mut paths, &mut current),
            other => current.push(other),
        }
    }
    push_path(&mut paths, &mut current);
    paths.into_iter().skip(1).collect()
}

/// Moves a completed, non-empty path out of `current`.
fn push_path(paths: &mut Vec<PathBuf>, current: &mut String) {
    if !current.is_empty() {
        paths.push(PathBuf::from(std::mem::take(current)));
    }
}

/// Lists the `#include <...>` search directories that `cc -v` reports.
pub(super) fn search_directories(verbose: &str) -> Vec<PathBuf> {
    verbose
        .lines()
        .skip_while(|line| !line.starts_with("#include <...> search starts here:"))
        .skip(1)
        .take_while(|line| !line.starts_with("End of search list."))
        .map(|line| PathBuf::from(line.trim()))
        .collect()
}

/// The inputs a manifest checks: the headers, their directories and the
/// search directories, each once, in a stable order.
pub(super) fn manifest_inputs(headers: Vec<PathBuf>, search: Vec<PathBuf>) -> Vec<PathBuf> {
    let directories: Vec<PathBuf> = headers
        .iter()
        .filter_map(|header| header.parent().map(Path::to_path_buf))
        .collect();
    let mut inputs: Vec<PathBuf> = directories
        .into_iter()
        .chain(search)
        .chain(headers)
        .collect();
    inputs.sort();
    inputs.dedup();
    inputs
}

#[cfg(test)]
#[path = "../../tests/unit/runtime_cache_direct/mod.rs"]
mod tests;
