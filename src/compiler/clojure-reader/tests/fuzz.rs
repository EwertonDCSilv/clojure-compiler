//! Lexical, Unicode and structural fuzzing of the reader (#89).
//!
//! Every input, valid or not, must be read without a panic, within
//! [`invariants::READ_TIMEOUT`], with spans inside the input and inside their
//! parent forms, and with the same result through the incremental API.
//!
//! - `regression_corpus_replays_cleanly` replays every file under
//!   `tests/fuzz-corpus/`. Add an input there when the fuzzer finds a bug.
//! - `generated_and_mutated_inputs_keep_the_reader_invariants` runs
//!   `CLJN_READER_FUZZ_ITERATIONS` cases (default 2000) from
//!   `CLJN_READER_FUZZ_SEED` (default fixed). Each case derives its own seed,
//!   so a reported seed reproduces one failure with
//!   `CLJN_READER_FUZZ_SEED=<seed> CLJN_READER_FUZZ_ITERATIONS=1`.
//!
//! Half of the cases come from the grammar generator; the other half mutate a
//! level-A conformance input. The reader takes `&str`: invalid UTF-8 is
//! rejected before reading, where the CLI loads a file with `read_to_string`,
//! so byte-level fuzzing applies to the C runtime reader instead
//! (`make fuzz-runtime-reader`).

#[path = "fuzz/generator.rs"]
mod generator;
#[path = "fuzz/invariants.rs"]
mod invariants;

use generator::Rng;
use invariants::Outcome;
use std::path::{Path, PathBuf};

/// Default number of fuzz cases for an ordinary `cargo test`.
const DEFAULT_ITERATIONS: u64 = 2000;

/// Default seed, fixed so that ordinary test runs are reproducible.
const DEFAULT_SEED: u64 = 0x00c1_0e5e_ed89;

/// Reads a numeric environment setting, accepting decimal or `0x` hexadecimal.
fn setting(name: &str, default: u64) -> u64 {
    let Ok(text) = std::env::var(name) else {
        return default;
    };
    let parsed = match text.strip_prefix("0x") {
        Some(hex) => u64::from_str_radix(hex, 16),
        None => text.parse(),
    };
    parsed.unwrap_or_else(|_| panic!("{name} must be a number, found {text:?}"))
}

/// Lists the files of `dir` whose names end with `suffix`, sorted, recursively.
fn files(dir: &Path, suffix: &str) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(next) = pending.pop() {
        for entry in std::fs::read_dir(&next).expect("readable directory") {
            let path = entry.expect("directory entry").path();
            if path.is_dir() {
                pending.push(path);
            } else if path.to_string_lossy().ends_with(suffix) {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

/// Directory of the crate, the root of the corpus paths.
fn crate_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn regression_corpus_replays_cleanly() {
    let corpus = files(&crate_dir().join("tests/fuzz-corpus"), ".clj");
    assert!(!corpus.is_empty(), "the regression corpus is empty");
    for path in corpus {
        let input = std::fs::read_to_string(&path).expect("UTF-8 corpus entry");
        if let Err(violation) = invariants::check_guarded(&input) {
            panic!("{}: {violation}", path.display());
        }
    }
}

#[test]
fn generated_and_mutated_inputs_keep_the_reader_invariants() {
    let seeds = files(
        &crate_dir().join("../../../tests/conformance/level-a-syntax"),
        "input.clj",
    );
    let sources: Vec<String> = seeds
        .iter()
        .map(|path| std::fs::read_to_string(path).expect("UTF-8 fixture"))
        .collect();
    assert!(sources.len() > 100, "level-A seed corpus not found");
    let seed = setting("CLJN_READER_FUZZ_SEED", DEFAULT_SEED);
    let iterations = setting("CLJN_READER_FUZZ_ITERATIONS", DEFAULT_ITERATIONS);
    let mut read = 0;
    for index in 0..iterations {
        let case_seed = seed.wrapping_add(index.wrapping_mul(0x9e37_79b9_7f4a_7c15));
        let mut rng = Rng::new(case_seed);
        let input = if rng.chance(50) {
            generator::generate(&mut rng)
        } else {
            let source = rng.pick(&sources);
            generator::mutate(&mut rng, source)
        };
        match invariants::check_guarded(&input) {
            Ok(Outcome::Read) => read += 1,
            Ok(Outcome::Rejected) => {}
            Err(violation) => panic!("case seed {case_seed:#x}: {violation}\ninput: {input:?}"),
        }
    }
    assert_balanced(read, iterations);
}

/// Requires both accepted and rejected inputs once a run is large enough, so
/// the fuzzer keeps exercising the reading and the diagnostic paths.
fn assert_balanced(read: u64, iterations: u64) {
    if iterations < 100 {
        return;
    }
    let share = read * 100 / iterations;
    assert!(
        (10..=90).contains(&share),
        "{share}% of {iterations} inputs were read; the generator lost balance"
    );
}
