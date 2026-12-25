//! The optional report files of `clojure-native build`: the structural
//! lowering metrics (`--ir-stats`) and the runtime link report
//! (`--link-report`, #1211).

use std::path::Path;

/// Writes report `contents` to `path`, creating its parent directory.
/// `what` names the report in the Portuguese diagnostics, such as
/// `otimização` or `link`.
///
/// # Errors
///
/// Prints the diagnostic and returns `Err` when the directory or the file
/// cannot be written.
pub(crate) fn write(path: &Path, contents: &str, what: &str) -> Result<(), ()> {
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        if let Err(error) = std::fs::create_dir_all(parent) {
            eprintln!(
                "erro ao criar diretório do relatório de {what} {}: {error}",
                parent.display()
            );
            return Err(());
        }
    }
    std::fs::write(path, contents).map_err(|error| {
        eprintln!(
            "erro ao escrever relatório de {what} {}: {error}",
            path.display()
        );
    })
}
