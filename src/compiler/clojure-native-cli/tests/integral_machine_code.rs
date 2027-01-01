//! Machine code of the integral pipeline.
//!
//! **Loop layout (#1468, #1516).** A numeric loop runs its fixnum fast path every iteration and its runtime
//! fallbacks almost never. When a fallback call sits between the loop header
//! and its back edge, the fast path jumps over it on every iteration, which
//! cost the lisp-bench `loop` program 20% of CPU on the integral pipeline.
//! On the integral pipeline the fallbacks are cold blocks, which Cranelift
//! emits after the function's hot code, so the loop body holds no call at
//! all. The fused compare of the header branches straight into the body, so
//! the back edge is the loop's only unconditional jump. The direct pipeline,
//! the reference of the comparison, keeps its layout.
//!
//! **`nil?` (#1471).** `(nil? x)` compares the word of `x` with nil inline,
//! as the direct path does, instead of calling `cljn_nilp`.

#![cfg(all(target_os = "linux", target_arch = "x86_64"))]

use std::process::Command;

/// A loop over fixnums with a checked comparison, a checked increment, a
/// checked sum and a core call with a fast path (`bit-and`).
const LOOP: &str = "(defn spin []\n  \
    (loop [i 0 acc 0] (if (< i 1000000) (recur (inc i) (+ acc (bit-and i 7))) acc)))\n\
    (println (spin))\n";

/// One disassembled instruction: its address and its text.
struct Line {
    address: u64,
    text: String,
}

/// Builds `program` on the integral pipeline, checks that it prints
/// `expected`, and returns the instructions of `user__spin.private`, the
/// private entry that the direct call `(spin)` reaches (#512); the unused
/// generic entry is not linked.
///
/// # Panics
///
/// Panics when the build, the run or `objdump` fails.
fn spin_instructions(program: &str, expected: &[u8]) -> Vec<Line> {
    let project = tempfile::tempdir().unwrap();
    let dir = project.path();
    std::fs::write(dir.join("main.clj"), program).unwrap();
    let status = Command::new(env!("CARGO_BIN_EXE_clojure-native"))
        .arg("build")
        .arg(dir.join("main.clj"))
        .arg("-o")
        .arg(dir.join("app"))
        .args(["--ir-pipeline", "integral"])
        .env("CLJN_RUNTIME_CACHE_DIR", dir.join("cache"))
        .status()
        .unwrap();
    assert!(status.success());
    let run = Command::new(dir.join("app")).output().unwrap();
    assert_eq!(run.stdout, expected);
    let listing = Command::new("objdump")
        .args([
            "-d",
            "--no-show-raw-insn",
            "--disassemble=user__spin.private",
        ])
        .arg(dir.join("app"))
        .output()
        .unwrap();
    assert!(listing.status.success(), "{listing:?}");
    parse(&String::from_utf8_lossy(&listing.stdout))
}

/// The text of the calls among `lines`.
fn calls(lines: &[Line]) -> Vec<&str> {
    lines
        .iter()
        .filter(|line| line.text.starts_with("call"))
        .map(|line| line.text.as_str())
        .collect()
}

/// The instruction lines of an `objdump -d` listing.
fn parse(listing: &str) -> Vec<Line> {
    listing
        .lines()
        .filter_map(|line| {
            let (address, text) = line.trim_start().split_once(":\t")?;
            let address = u64::from_str_radix(address, 16).ok()?;
            Some(Line {
                address,
                text: text.to_owned(),
            })
        })
        .collect()
}

/// The address range of the loop of `lines`: from the target of its first
/// backward jump to that jump. Cold blocks follow all the hot code and jump
/// back into it, so the first backward jump is the loop's back edge.
fn hot_loop(lines: &[Line]) -> Option<(u64, u64)> {
    lines
        .iter()
        .filter(|line| line.text.starts_with('j'))
        .find_map(|line| {
            let target = line.text.split_whitespace().nth(1)?;
            let target = u64::from_str_radix(target, 16).ok()?;
            (target < line.address).then_some((target, line.address))
        })
}

/// The instructions of the loop of `lines`, from its header to its back edge.
///
/// # Panics
///
/// Panics when `lines` holds no backward jump.
fn loop_instructions(lines: Vec<Line>) -> Vec<Line> {
    let (start, end) = hot_loop(&lines).expect("sem laço em spin");
    lines
        .into_iter()
        .filter(|line| (start..=end).contains(&line.address))
        .collect()
}

#[test]
fn a_fixnum_loop_holds_no_call_between_its_header_and_back_edge() {
    let inside = loop_instructions(spin_instructions(LOOP, b"3500000\n"));
    assert!(
        calls(&inside).is_empty(),
        "chamadas no laço: {:?}",
        calls(&inside)
    );
}

#[test]
fn the_fused_compare_branches_into_the_loop_body_without_a_jump() {
    let inside = loop_instructions(spin_instructions(LOOP, b"3500000\n"));
    let jumps: Vec<&str> = inside
        .iter()
        .filter(|line| line.text.starts_with("jmp"))
        .map(|line| line.text.as_str())
        .collect();
    assert_eq!(jumps.len(), 1, "saltos incondicionais no laço: {jumps:?}");
    assert!(
        inside
            .last()
            .is_some_and(|line| line.text.starts_with("jmp")),
        "o único salto incondicional não é o back edge: {jumps:?}"
    );
}

/// A function that branches on `nil?` and returns it as a value.
const NIL_TESTS: &str = "(defn spin [x] [(if (nil? x) 1 2) (nil? x)])\n\
    (println (spin nil) (spin 0) (spin false))\n";

#[test]
fn nil_tests_compare_with_nil_inline() {
    let lines = spin_instructions(NIL_TESTS, b"[1 true] [2 false] [2 false]\n");
    let nilp: Vec<&str> = calls(&lines)
        .into_iter()
        .filter(|call| call.contains("<cljn_nilp>"))
        .collect();
    assert!(nilp.is_empty(), "{nilp:?}");
}
