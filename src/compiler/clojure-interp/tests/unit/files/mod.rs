//! Unit tests for files.rs: the runtime's file and path primitives (#1358).

use super::*;

#[test]
fn normalize_resolves_dots_lexically() {
    assert_eq!(normalize("a/./b//c/../d"), "a/b/d");
    assert_eq!(normalize("/../a/.."), "/");
    assert_eq!(normalize("../x/../../y"), "../../y");
    assert_eq!(normalize(""), ".");
    assert_eq!(normalize("a/.."), ".");
}

#[test]
fn queries_report_a_missing_path_and_a_directory() {
    let missing = "no/such/file-1358.txt";
    let exists = |path: &str| PATH_PRIMITIVES[0].1(path);
    assert_eq!(exists(missing), Ok(Value::Bool(false)));
    assert_eq!(exists("."), Ok(Value::Bool(true)));
    assert_eq!(PATH_PRIMITIVES[2].1("."), Ok(Value::Bool(true)));
    assert_eq!(PATH_PRIMITIVES[1].1("."), Ok(Value::Bool(false)));
    assert!(file_size(missing).is_err());
    assert!(file_modified(missing).is_err());
    assert!(delete_file(missing).is_err());
    assert!(list_dir(missing).is_err());
    assert!(real_path(missing).is_err());
}

#[test]
fn files_are_sized_listed_and_deleted() {
    let dir = std::env::temp_dir().join(format!("cljn-files-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a scratch directory");
    let file = dir.join("f.txt");
    std::fs::write(&file, "abc").expect("a file");
    let path = file.to_string_lossy().to_string();
    assert_eq!(file_size(&path), Ok(Value::Int(3)));
    let listed = list_dir(&dir.to_string_lossy()).expect("a listing");
    assert_eq!(clojure_value::pr_str(&listed), "[\"f.txt\"]");
    assert_eq!(delete_file(&path), Ok(Value::Nil));
    assert_eq!(delete_file(&dir.to_string_lossy()), Ok(Value::Nil));
    assert!(!dir.exists());
}
