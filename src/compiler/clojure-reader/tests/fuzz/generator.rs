//! Deterministic input generation for the reader fuzzer.
//!
//! [`Rng`] is a xorshift64* generator, so one seed always yields the same
//! inputs on every platform. [`generate`] composes grammar fragments (tokens,
//! Unicode trivia, reader macros, nested collections) and [`mutate`] edits an
//! existing source at character boundaries. Nesting is bounded by
//! [`MAX_DEPTH`]: unbounded depth is the resource limit tracked by #93, not a
//! fuzzing target.

/// Deepest collection or prefix nesting a generated input reaches.
pub const MAX_DEPTH: usize = 24;

/// Tokens, literals and malformed spellings the reader must classify.
const ATOMS: &[&str] = &[
    "nil",
    "true",
    "false",
    "0",
    "-1",
    "+1",
    "9223372036854775807",
    "9223372036854775808",
    "-9223372036854775809",
    "1.5",
    "1e3",
    "1e",
    "0x1F",
    "0x",
    "2r101",
    "36rZZ",
    "37r1",
    "017",
    "08",
    "1/2",
    "1N",
    "1M",
    "1.5M",
    "##Inf",
    "##-Inf",
    "##NaN",
    "##Foo",
    "sym",
    "a/b",
    "a.b/c",
    "/",
    "a/",
    "/a",
    "a//b",
    "::k",
    "::s/k",
    "::nope/k",
    ":k",
    ":a/b",
    ":",
    "::",
    ":a:",
    "x#",
    "%",
    "%1",
    "%&",
    "%foo",
    "%0",
    "\\a",
    "\\newline",
    "\\space",
    "\\u00e9",
    "\\uD800",
    "\\o377",
    "\\o400",
    "\\x",
    "\\",
    "\"s\"",
    "\"\\n\\t\\u00e9\"",
    "\"\\ud800\"",
    "\"\\q\"",
    "\"open",
    "#\"re\"",
    "#\"[\"",
    "#\"\\\"",
    "String/1",
    "String/0",
    "a/b/1",
    "long/2",
    "#inst \"2026-01-01\"",
    "#uuid \"x\"",
    "#a.P[1]",
    "#a.P{:x 1}",
    "#a.P{\"x\" 1}",
    "#a.P (1)",
    "#a/b.C [1]",
    "#my/tag 1",
    "#<x>",
    "#=(+ 1 2)",
    "#!shebang\n",
    "#",
    "#?",
    "#?@",
    "#:",
    "#::",
    "#:p",
    "#_",
    "^",
    "~",
    "@",
    "'",
    "`",
    ")",
    "]",
    "}",
    "(",
    "[",
    "{",
    "\u{10FFFF}",
    "\u{FFFD}",
];

/// Separators, comments and characters near the whitespace boundary.
const TRIVIA: &[&str] = &[
    " ",
    ",",
    "\n",
    "\r",
    "\r\n",
    "\t",
    "\u{b}",
    "\u{c}",
    "\u{1c}",
    "\u{1f}",
    "\u{a0}",
    "\u{85}",
    "\u{1680}",
    "\u{2003}",
    "\u{2007}",
    "\u{2028}",
    "\u{202f}",
    "\u{3000}",
    "\u{feff}",
    ";c\n",
    ";c\r",
    ";;",
    "#_x ",
    "#_ #_ a b ",
];

/// Prefix reader macros that wrap the following form.
const PREFIXES: &[&str] = &[
    "'", "@", "#'", "`", "~", "~@", "^:m ", "^{:a 1} ", "^String ", "^[a] ", "#_", "##", "#?",
];

/// Openers and closers of collections and collection-like reader macros.
const COLLECTIONS: &[(&str, &str)] = &[
    ("(", ")"),
    ("[", "]"),
    ("{", "}"),
    ("#{", "}"),
    ("#(", ")"),
    ("#?(:clj ", ")"),
    ("#?(:cljs ", " :default 0)"),
    ("#?@(:clj [", "])"),
    ("#?(", ")"),
    ("#:p{", "}"),
    ("#::{", "}"),
    ("#::s{", "}"),
    ("#a.P[", "]"),
    ("#a.P{", "}"),
    ("`(", ")"),
];

/// Characters inserted by mutations because they start or end syntax.
const DELIMITERS: &[char] = &[
    '(', ')', '[', ']', '{', '}', '"', '\\', ';', '#', '^', '\'', '`', '~', '@', '%', ':', '/',
];

/// Deterministic xorshift64* pseudo-random generator.
pub struct Rng(u64);

impl Rng {
    /// Creates a generator; a zero seed is replaced because xorshift has no
    /// zero-state successor.
    pub fn new(seed: u64) -> Self {
        Rng(if seed == 0 {
            0x9e37_79b9_7f4a_7c15
        } else {
            seed
        })
    }

    /// Returns the next 64 pseudo-random bits.
    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    /// Returns a value in `0..bound`; `bound` must be positive.
    pub fn below(&mut self, bound: usize) -> usize {
        (self.next() % bound as u64) as usize
    }

    /// Returns true with probability `percent` / 100.
    pub fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }

    /// Returns one element of `items`, which must not be empty.
    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len())]
    }
}

/// Generates one source text of up to a few hundred characters.
pub fn generate(rng: &mut Rng) -> String {
    let mut out = String::new();
    for _ in 0..=rng.below(4) {
        push_form(rng, 0, &mut out);
        out.push_str(rng.pick(TRIVIA));
    }
    if rng.chance(15) {
        truncate_at_char(rng, &mut out);
    }
    out
}

/// Appends one generated form, nested at most `MAX_DEPTH` levels below `depth`.
fn push_form(rng: &mut Rng, depth: usize, out: &mut String) {
    let roll = rng.below(100);
    if depth >= MAX_DEPTH || roll < 45 {
        out.push_str(rng.pick(ATOMS));
    } else if roll < 60 {
        out.push_str(rng.pick(PREFIXES));
        push_form(rng, depth + 1, out);
    } else if roll < 95 {
        push_collection(rng, depth, out);
    } else {
        out.push(random_scalar(rng));
    }
}

/// Appends a collection with zero to four generated children.
fn push_collection(rng: &mut Rng, depth: usize, out: &mut String) {
    let (open, close) = *rng.pick(COLLECTIONS);
    out.push_str(open);
    for index in 0..rng.below(5) {
        if index > 0 || rng.chance(30) {
            out.push_str(rng.pick(TRIVIA));
        }
        push_form(rng, depth + 1, out);
    }
    if !rng.chance(5) {
        out.push_str(close);
    }
}

/// Returns a random Unicode scalar value from any plane.
fn random_scalar(rng: &mut Rng) -> char {
    let limit = if rng.chance(70) { 0x80 } else { 0x11_0000 };
    char::from_u32(rng.below(limit) as u32).unwrap_or('\u{FFFD}')
}

/// Cuts `text` at a random character boundary, like a fragment of a stream.
fn truncate_at_char(rng: &mut Rng, text: &mut String) {
    let boundaries: Vec<usize> = text.char_indices().map(|(i, _)| i).collect();
    if let Some(&cut) = boundaries.get(rng.below(boundaries.len().max(1))) {
        text.truncate(cut);
    }
}

/// Applies one to three random edits to `source` at character boundaries.
pub fn mutate(rng: &mut Rng, source: &str) -> String {
    let mut chars: Vec<char> = source.chars().collect();
    for _ in 0..=rng.below(3) {
        let at = rng.below(chars.len() + 1);
        match rng.below(4) {
            0 => {
                let mut fragment = String::new();
                push_form(rng, MAX_DEPTH / 2, &mut fragment);
                chars.splice(at..at, fragment.chars());
            }
            1 => {
                let end = (at + rng.below(8)).min(chars.len());
                chars.drain(at..end);
            }
            2 => {
                let end = (at + rng.below(12)).min(chars.len());
                let copy: Vec<char> = chars[at..end].to_vec();
                chars.splice(at..at, copy);
            }
            _ => chars.insert(at, *rng.pick(DELIMITERS)),
        }
    }
    chars.into_iter().collect()
}
