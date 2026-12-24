//! The tag-to-Var map of the project's `data_readers` files (#753).

use clojure_diagnostics::Diagnostic;
use clojure_span::{SourceId, SourceMap, Span};
use clojure_syntax::{Form, Name, SForm};
use std::collections::BTreeMap;
use std::path::Path;

/// File names read from the root of every source path, in this order.
const FILE_NAMES: [&str; 2] = ["data_readers.clj", "data_readers.cljc"];

/// Data reader Vars by tag, keyed by the tag's printed name.
#[derive(Debug, Default)]
pub(crate) struct Registry {
    vars: BTreeMap<String, Name>,
}

impl Registry {
    /// Reads every `data_readers` file under `roots`, adding each to `sm`.
    ///
    /// # Errors
    ///
    /// E0136 for a file that cannot be read, is not one map of symbols to
    /// qualified symbols, or maps a tag already mapped to another Var.
    pub(crate) fn load(roots: &[impl AsRef<Path>], sm: &mut SourceMap) -> Result<Self, Diagnostic> {
        let mut registry = Self::default();
        for root in roots {
            for name in FILE_NAMES {
                let path = root.as_ref().join(name);
                if !path.is_file() {
                    continue;
                }
                let text = std::fs::read_to_string(&path).map_err(|error| {
                    registry_error(format!("erro ao ler {}: {error}", path.display()))
                })?;
                let id = sm.add(path.display().to_string(), text.clone());
                registry.add_file(id, &text)?;
            }
        }
        Ok(registry)
    }

    /// Adds the mappings of the `data_readers` file `text`, source `id`.
    ///
    /// # Errors
    ///
    /// E0136, as for [`Registry::load`].
    pub(crate) fn add_file(&mut self, id: SourceId, text: &str) -> Result<(), Diagnostic> {
        let forms =
            clojure_reader::read_all(id, text).map_err(|mut errors| errors.items.remove(0))?;
        let [map] = forms.as_slice() else {
            return Err(
                registry_error("um arquivo data_readers deve conter um único mapa".into())
                    .with_span(Span::new(id, 0, text.len() as u32)),
            );
        };
        let Form::Map(entries) = &map.node else {
            return Err(
                registry_error("um arquivo data_readers deve conter um mapa".into())
                    .with_span(map.span),
            );
        };
        entries
            .iter()
            .try_for_each(|(tag, var)| self.add_entry(tag, var))
    }

    /// Adds the mapping of tag `tag` to Var `var`.
    fn add_entry(&mut self, tag: &SForm, var: &SForm) -> Result<(), Diagnostic> {
        let Form::Symbol(tag_name) = &tag.node else {
            return Err(registry_error(format!(
                "tag de data reader deve ser um símbolo: {}",
                tag.node
            ))
            .with_span(tag.span));
        };
        let Form::Symbol(var_name) = &var.node else {
            return Err(qualified_var_error(var));
        };
        if var_name.ns.is_none() {
            return Err(qualified_var_error(var));
        }
        let key = tag_name.to_string();
        if let Some(existing) = self.vars.get(&key).filter(|existing| *existing != var_name) {
            return Err(registry_error(format!(
                "mapeamento conflitante de data reader para #{key}: {existing} e {var_name}"
            ))
            .with_span(var.span));
        }
        self.vars.insert(key, var_name.clone());
        Ok(())
    }

    /// Whether no tag is registered.
    pub(crate) fn is_empty(&self) -> bool {
        self.vars.is_empty()
    }

    /// The Var of each tag, by the tag's printed name, as the bootstrap
    /// interpreter of `run` takes them (#1246).
    pub(crate) fn vars(&self) -> clojure_interp::DataReaderVars {
        self.vars.clone().into_iter().collect()
    }

    /// The qualified Var registered for `tag`, if any.
    pub(crate) fn var_of(&self, tag: &Name) -> Option<&Name> {
        self.vars.get(&tag.to_string())
    }
}

/// E0136 with `message`.
fn registry_error(message: String) -> Diagnostic {
    Diagnostic::error("E0136", message)
}

/// E0136 for a data reader that is not a namespace-qualified symbol.
fn qualified_var_error(var: &SForm) -> Diagnostic {
    registry_error(format!(
        "data reader deve ser um símbolo qualificado de Var, encontrado `{}`",
        var.node
    ))
    .with_span(var.span)
}

#[cfg(test)]
#[path = "../../tests/unit/data_readers/registry/mod.rs"]
mod tests;
