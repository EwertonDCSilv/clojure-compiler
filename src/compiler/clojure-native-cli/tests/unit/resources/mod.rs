//! Unit tests for resources.rs.

use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

/// A process-unique scratch directory, removed on drop.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "cljn-resource-unit-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn file(&self, relative: &str, bytes: &[u8]) -> PathBuf {
        let path = self.0.join(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, bytes).unwrap();
        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn string_literals_escape_only_backslash_and_quote() {
    assert_eq!(string_literal(""), "\"\"");
    assert_eq!(string_literal("a\"b\\c"), "\"a\\\"b\\\\c\"");
    assert_eq!(string_literal("linha\nnova ✓"), "\"linha\nnova ✓\"");
}

#[test]
fn generated_form_reads_back_as_the_resource_map() {
    let resources: Resources = [
        ("b.txt".to_string(), "x \"y\" \\z\n".to_string()),
        ("a/c.edn".to_string(), "{:k 1}".to_string()),
    ]
    .into_iter()
    .collect();
    let mut sources = SourceMap::new();
    let text = init_source(&resources);
    let id = sources.add("t", text.clone());
    let forms = clojure_reader::read_all(id, &text).unwrap();
    assert_eq!(forms.len(), 1);
    assert_eq!(
        forms[0].node.to_string(),
        "(clojure.core/__cljn-resources-init! {\"a/c.edn\" \"{:k 1}\", \"b.txt\" \"x \\\"y\\\" \\\\z\\n\"})"
    );
}

#[test]
fn names_are_relative_slash_separated_paths() {
    let scratch = Scratch::new();
    let file = scratch.file("dir/sub/x.txt", b"");
    assert_eq!(resource_name(&scratch.0, &file).unwrap(), "dir/sub/x.txt");
    let outside = resource_name(&scratch.0.join("dir"), Path::new("/elsewhere"));
    assert!(outside.unwrap_err().starts_with("recurso fora da raiz"));
}

#[test]
fn the_first_root_wins_and_empty_roots_generate_no_form() {
    let scratch = Scratch::new();
    scratch.file("one/same.txt", b"1");
    scratch.file("two/same.txt", b"2");
    std::fs::create_dir_all(scratch.0.join("empty")).unwrap();
    let mut sources = SourceMap::new();
    let roots = [scratch.0.join("one"), scratch.0.join("two")];
    let forms = resource_forms(&roots, &mut sources).unwrap();
    assert_eq!(
        forms[0].node.to_string(),
        "(clojure.core/__cljn-resources-init! {\"same.txt\" \"1\"})"
    );
    let none = resource_forms(&[scratch.0.join("empty")], &mut sources).unwrap();
    assert!(none.is_empty());
    assert!(resource_forms(&[], &mut sources).unwrap().is_empty());
}

#[test]
fn missing_roots_and_binary_files_are_rejected() {
    let scratch = Scratch::new();
    let missing = read_root(&scratch.0.join("missing")).unwrap_err();
    assert!(missing.starts_with("--resource-path: diretório não encontrado"));
    let file = scratch.file("plain.txt", b"x");
    assert!(read_root(&file).is_err(), "a file is not a root");
    scratch.file("bin/deep/blob.bin", &[0xff, 0xfe]);
    let binary = read_root(&scratch.0.join("bin")).unwrap_err();
    assert_eq!(binary, "recurso não é texto UTF-8: deep/blob.bin");
}

#[cfg(unix)]
#[test]
fn symlinks_to_files_are_followed_and_to_directories_skipped() {
    let scratch = Scratch::new();
    let target = scratch.file("target/t.txt", b"t");
    scratch.file("root/own.txt", b"o");
    std::os::unix::fs::symlink(&target, scratch.0.join("root/link.txt")).unwrap();
    std::os::unix::fs::symlink(scratch.0.join("root"), scratch.0.join("root/loop")).unwrap();
    let mut names: Vec<String> = read_root(&scratch.0.join("root"))
        .unwrap()
        .into_iter()
        .map(|(name, content)| format!("{name}={content}"))
        .collect();
    names.sort();
    assert_eq!(names, ["link.txt=t", "own.txt=o"]);
}
