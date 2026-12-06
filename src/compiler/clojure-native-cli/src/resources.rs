//! Build-time resource roots for `clojure.java.io/resource` (#409).
//!
//! `build --resource-path DIR` (repeatable) declares directories whose regular
//! files become embedded resources. Each file is named by its path relative to
//! its root, with `/` separators; for a name present in several roots, the first
//! declared root wins, as on a JVM classpath. The contents must be UTF-8 text and
//! are read once at build time, so the executable never reads the roots again.
//!
//! The result is one generated form, `(clojure.core/__cljn-resources-init! {...})`,
//! which the CLI places right after the compiled core and before every dependency
//! and the entry namespace, so any top-level lookup already sees the full set.
//! Without roots, or with roots holding no file, no form is generated and every
//! lookup returns nil. Symbolic links to files are followed; symbolic links to
//! directories are skipped, which rules out traversal cycles.

use clojure_span::SourceMap;
use clojure_syntax::SForm;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Embedded resource names mapped to their UTF-8 contents, ordered by name so
/// the generated form is deterministic.
type Resources = BTreeMap<String, String>;

/// Reads every declared root and returns the initialization form, or no form
/// when no resource was found. The generated source is registered in `sources`
/// so reader diagnostics can be rendered.
///
/// # Errors
///
/// A Portuguese message for a root that is not a directory, an unreadable file
/// or directory, a non-UTF-8 file name or content, or an internal reader error.
pub(crate) fn resource_forms(
    roots: &[PathBuf],
    sources: &mut SourceMap,
) -> Result<Vec<SForm>, String> {
    let mut resources = Resources::new();
    for root in roots {
        for (name, content) in read_root(root)? {
            resources.entry(name).or_insert(content);
        }
    }
    if resources.is_empty() {
        return Ok(Vec::new());
    }
    let text = init_source(&resources);
    let id = sources.add("<resource-path>", text.clone());
    clojure_reader::read_all(id, &text)
        .map_err(|d| format!("erro interno ao embutir recursos:\n{}", d.render(sources)))
}

/// The resources below `root`, named relative to it.
fn read_root(root: &Path) -> Result<Vec<(String, String)>, String> {
    if !root.is_dir() {
        return Err(format!(
            "--resource-path: diretório não encontrado: {}",
            root.display()
        ));
    }
    let mut files = Vec::new();
    collect_files(root, &mut files)?;
    files
        .iter()
        .map(|file| {
            let name = resource_name(root, file)?;
            let content = read_text(file, &name)?;
            Ok((name, content))
        })
        .collect()
}

/// Appends the regular files below `dir` to `files`, recursively. Symbolic
/// links are kept only when they point to a regular file.
fn collect_files(dir: &Path, files: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries =
        std::fs::read_dir(dir).map_err(|e| format!("erro ao ler {}: {e}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("erro ao ler {}: {e}", dir.display()))?;
        let path = entry.path();
        let kind = entry
            .file_type()
            .map_err(|e| format!("erro ao ler {}: {e}", path.display()))?;
        if kind.is_dir() {
            collect_files(&path, files)?;
        } else if kind.is_file() || (kind.is_symlink() && path.is_file()) {
            files.push(path);
        }
    }
    Ok(())
}

/// The resource name of `file` below `root`: its relative path with `/`
/// separators.
///
/// # Errors
///
/// When a path component is not valid UTF-8 or `file` is not below `root`.
fn resource_name(root: &Path, file: &Path) -> Result<String, String> {
    let relative = file
        .strip_prefix(root)
        .map_err(|_| format!("recurso fora da raiz: {}", file.display()))?;
    let parts: Option<Vec<&str>> = relative.iter().map(|part| part.to_str()).collect();
    parts
        .map(|parts| parts.join("/"))
        .ok_or_else(|| format!("nome de recurso não é UTF-8: {}", relative.display()))
}

/// The content of resource `name` stored at `file`, which must be UTF-8.
fn read_text(file: &Path, name: &str) -> Result<String, String> {
    let bytes =
        std::fs::read(file).map_err(|e| format!("erro ao ler recurso {}: {e}", file.display()))?;
    String::from_utf8(bytes).map_err(|_| format!("recurso não é texto UTF-8: {name}"))
}

/// The Clojure source of the form that installs `resources` in the core.
fn init_source(resources: &Resources) -> String {
    let entries: Vec<String> = resources
        .iter()
        .map(|(name, content)| format!("{} {}", string_literal(name), string_literal(content)))
        .collect();
    format!(
        "(clojure.core/__cljn-resources-init! {{{}}})\n",
        entries.join("\n")
    )
}

/// `text` as a Clojure string literal. Only `\` and `"` need escapes: the reader
/// keeps every other character of a string literal, line breaks included.
fn string_literal(text: &str) -> String {
    let mut literal = String::with_capacity(text.len() + 2);
    literal.push('"');
    for ch in text.chars() {
        if matches!(ch, '\\' | '"') {
            literal.push('\\');
        }
        literal.push(ch);
    }
    literal.push('"');
    literal
}

#[cfg(test)]
#[path = "../tests/unit/resources/mod.rs"]
mod tests;
