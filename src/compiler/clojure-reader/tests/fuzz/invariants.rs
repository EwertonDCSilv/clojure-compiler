//! Invariants every reader input must satisfy, valid or not.
//!
//! [`check`] reads one input through the whole-source, incremental and
//! source-mode entry points and reports the first violation: a span outside
//! the input, off a character boundary or outside its parent form; a
//! diagnostic span outside the input; or an incremental read that disagrees
//! with the whole read. [`check_guarded`] adds the no-panic and termination
//! invariants by reading on a watchdog thread.

use clojure_diagnostics::Diagnostics;
use clojure_reader::{read_all, read_source, FormReader, Resolver};
use clojure_span::Span;
use clojure_syntax::{Form, SForm};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

/// Longest time one input may take before it counts as a non-terminating read.
pub const READ_TIMEOUT: Duration = Duration::from_secs(5);

/// Stack for the reading thread, larger than the generated nesting needs.
const READ_STACK_BYTES: usize = 16 * 1024 * 1024;

/// Whether a checked input was read or rejected with a diagnostic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Every form was read.
    Read,
    /// The reader reported a diagnostic.
    Rejected,
}

/// Checks `input` on a watchdog thread, turning a panic or a read that does not
/// finish within [`READ_TIMEOUT`] into a violation.
pub fn check_guarded(input: &str) -> Result<Outcome, String> {
    let (sender, receiver) = mpsc::channel();
    let owned = input.to_string();
    let reader = thread::Builder::new()
        .name("reader-fuzz".into())
        .stack_size(READ_STACK_BYTES)
        .spawn(move || sender.send(check(&owned)))
        .map_err(|error| format!("could not start the reading thread: {error}"))?;
    match receiver.recv_timeout(READ_TIMEOUT) {
        Ok(result) => {
            let _ = reader.join();
            result
        }
        Err(mpsc::RecvTimeoutError::Timeout) => {
            Err(format!("read did not finish in {READ_TIMEOUT:?}"))
        }
        Err(mpsc::RecvTimeoutError::Disconnected) => Err("the reader panicked".to_string()),
    }
}

/// Checks the span and consistency invariants of reading `input`.
pub fn check(input: &str) -> Result<Outcome, String> {
    let whole = read_all(0, input);
    check_result(&whole, input).map_err(|e| format!("read_all: {e}"))?;
    let incremental = read_incrementally(input);
    if render(&whole) != render(&incremental) {
        return Err("incremental read differs from read_all".to_string());
    }
    let resolver = Resolver::new("user").with_alias("s", "clojure.string");
    let source = read_source(0, input, &resolver);
    check_result(&source, input).map_err(|e| format!("read_source: {e}"))?;
    Ok(if whole.is_ok() {
        Outcome::Read
    } else {
        Outcome::Rejected
    })
}

/// Reads `input` one form at a time, collecting the forms or the first error.
fn read_incrementally(input: &str) -> Result<Vec<SForm>, Diagnostics> {
    let mut reader = FormReader::new(0, input);
    let mut forms = Vec::new();
    while let Some(form) = reader.read_one()? {
        forms.push(form);
    }
    Ok(forms)
}

/// Renders forms with their spans, or the first diagnostic with its span.
fn render(result: &Result<Vec<SForm>, Diagnostics>) -> String {
    match result {
        Ok(forms) => forms
            .iter()
            .map(|f| format!("{} {:?}", f.node, (f.span.start, f.span.end)))
            .collect::<Vec<_>>()
            .join("\n"),
        Err(diagnostics) => {
            let first = &diagnostics.items[0];
            format!("{} {:?}", first.code, first.span.map(|s| (s.start, s.end)))
        }
    }
}

/// Checks every form span, or every diagnostic span, against `input`.
fn check_result(result: &Result<Vec<SForm>, Diagnostics>, input: &str) -> Result<(), String> {
    let whole = (0, input.len() as u32);
    match result {
        Ok(forms) => forms
            .iter()
            .try_for_each(|form| check_form(form, whole, input)),
        Err(diagnostics) => diagnostics.items.iter().try_for_each(|d| match d.span {
            Some(span) => check_span(span, whole, input).map_err(|e| format!("{}: {e}", d.code)),
            None => Err(format!("{} has no span", d.code)),
        }),
    }
}

/// Checks `form` and its descendants against the span of their parent.
fn check_form(form: &SForm, parent: (u32, u32), input: &str) -> Result<(), String> {
    check_span(form.span, parent, input).map_err(|e| format!("`{}`: {e}", form.node))?;
    let range = (form.span.start, form.span.end);
    children(form)
        .into_iter()
        .try_for_each(|child| check_form(child, range, input))
}

/// Checks that `span` is ordered, on character boundaries and inside `parent`.
fn check_span(span: Span, parent: (u32, u32), input: &str) -> Result<(), String> {
    let (start, end) = (span.start, span.end);
    if start > end || end as usize > input.len() {
        return Err(format!("span {start}..{end} lies outside the input"));
    }
    if !input.is_char_boundary(start as usize) || !input.is_char_boundary(end as usize) {
        return Err(format!("span {start}..{end} splits a character"));
    }
    if start < parent.0 || end > parent.1 {
        return Err(format!(
            "span {start}..{end} escapes {}..{}",
            parent.0, parent.1
        ));
    }
    Ok(())
}

/// Returns the direct children of `form`.
fn children(form: &SForm) -> Vec<&SForm> {
    match &form.node {
        Form::List(items) | Form::Vector(items) | Form::Set(items) => items.iter().collect(),
        Form::Map(pairs) => pairs.iter().flat_map(|(k, v)| [k, v]).collect(),
        Form::Meta { meta, form } => vec![meta, form],
        _ => Vec::new(),
    }
}
