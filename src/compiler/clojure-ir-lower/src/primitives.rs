//! Backend-neutral catalog of the analyzer primitives (#500, D44–D45).
//!
//! [`descriptor`] gives every concrete operation, meaning each [`Prim`]
//! variant and each operation of its seven families, a [`PrimDescriptor`]:
//! - the argument counts it accepts;
//! - the fact known about its result;
//! - its effects and error class;
//! - the path that evaluates it: one runtime call, a runtime symbol chosen by
//!   argument count, an inline fast path with its slow-path symbols, a sequence
//!   of runtime calls over the arguments, or a control operation.
//!
//! The catalog is declarative. It names runtime symbols and fast-path kinds;
//! the machine code of a fast path stays in each backend. The direct code
//! generator does not read it (ADR-0034 D6). Instead a `clojure-codegen` test
//! checks every row against `runtime/abi.tsv` and against the symbols the
//! direct path actually imports.
//!
//! Effects are conservative: an operation that may realize a lazy sequence,
//! hash or compare a user value, or call a function argument has every effect
//! ([`Class::Calls`]). Each row includes the throw, I/O and state effects
//! that `runtime/abi.tsv` derives for its symbols (#502, D51), which also
//! count paths the call graph cannot rule out, such as `conj` reaching a
//! user hash.

mod core;
mod families;
mod list;

pub use list::PRIMITIVES;

use clojure_analyzer::{HostObjectOp, Prim, QueryOp, StringOp};
use clojure_ir::{Effects, Representation};

/// Argument counts a primitive accepts.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrimArity {
    /// Exactly this many.
    Exact(u8),
    /// Either of two counts.
    Either(u8, u8),
    /// This many or more.
    AtLeast(u8),
    /// Any even count, including zero (key/value pairs).
    Even,
    /// An odd count of at least three (a collection, then pairs).
    OddAtLeast3,
    /// Any count.
    Any,
}

impl PrimArity {
    /// Whether `count` arguments are accepted.
    pub fn accepts(self, count: usize) -> bool {
        match self {
            Self::Exact(n) => count == usize::from(n),
            Self::Either(a, b) => count == usize::from(a) || count == usize::from(b),
            Self::AtLeast(n) => count >= usize::from(n),
            Self::Even => count.is_multiple_of(2),
            Self::OddAtLeast3 => count >= 3 && count % 2 == 1,
            Self::Any => true,
        }
    }
}

/// What is known about a primitive's result on every path.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrimResult {
    /// Any tagged value, possibly on the heap.
    Value,
    /// Always a tagged fixnum.
    Fixnum,
    /// Always an immediate (fixnum, boolean, nil, or character): never rooted.
    Immediate,
    /// Never returns normally.
    NoReturn,
}

impl PrimResult {
    /// The IR representation of the result. An immediate of unknown kind has
    /// no narrower IR fact yet, so it stays `UnknownTagged`.
    pub fn representation(self) -> Representation {
        match self {
            Self::Fixnum => Representation::FixnumTagged,
            Self::Value | Self::Immediate | Self::NoReturn => Representation::UnknownTagged,
        }
    }
}

/// How a primitive can fail.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ErrorClass {
    /// Never fails.
    None,
    /// May throw an exception that `try` can catch.
    Catchable,
    /// May end the process without unwinding (`System/exit`).
    Fatal,
}

/// The inline fast path of a primitive. The fast path always keeps its
/// slow path: whenever its guards fail, it calls the listed slow symbols.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FastPath {
    /// Fixnum add, subtract, or multiply: type guards, then an overflow check.
    FixnumArith,
    /// Fixnum comparison: type guards.
    FixnumCompare,
    /// Fixnum increment or decrement: type guard, then an overflow check.
    FixnumUnary,
    /// `quot`/`mod`: type guards, zero divisor and overflow go slow.
    Division,
    /// `=`: identical or both-fixnum values compare inline.
    Equality,
    /// `max`/`min` of two fixnums.
    Extremum,
    /// `zero?` of a fixnum.
    ZeroTest,
    /// `nth` of a vector: type guard, then a bounds check.
    VectorNth,
    /// `get` with a literal keyword key.
    KeywordGet,
    /// `count` of a vector: type guard.
    Count,
    /// A tag test; it has no slow path.
    TypeTest,
    /// `(char n)` of a literal code point folds to an immediate.
    CharLiteral,
}

/// A primitive that transfers control instead of computing a value.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Control {
    /// `throw`: the IR `Throw` terminator.
    Throw,
    /// `try` over body, catch, and finally closures: the runtime call
    /// `cljn_try`, whose handlers stay in the closures (#503, D52).
    Try,
}

/// How a primitive is evaluated.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrimPath {
    /// One runtime call with the same arguments.
    Runtime(&'static str),
    /// One runtime call whose symbol depends on the argument count.
    ByArity(&'static [(u8, &'static str)]),
    /// An inline fast path that falls back to these runtime symbols.
    Inline {
        /// The fast path.
        fast: FastPath,
        /// The symbols of its slow path.
        slow: &'static [&'static str],
    },
    /// A sequence of calls of these runtime symbols over the arguments,
    /// such as building a collection or printing each value.
    Sequence(&'static [&'static str]),
    /// A control operation.
    Control(Control),
}

impl PrimPath {
    /// Every runtime symbol the path may call.
    pub fn symbols(self) -> Vec<&'static str> {
        match self {
            Self::Runtime(symbol) => vec![symbol],
            Self::ByArity(symbols) => symbols.iter().map(|(_, symbol)| *symbol).collect(),
            Self::Inline { slow, .. } | Self::Sequence(slow) => slow.to_vec(),
            Self::Control(Control::Throw) => vec!["cljn_throw"],
            Self::Control(Control::Try) => vec!["cljn_try"],
        }
    }
}

/// The backend-neutral contract of one primitive operation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PrimDescriptor {
    /// Accepted argument counts.
    pub arity: PrimArity,
    /// The fact known about the result.
    pub result: PrimResult,
    /// Effects every evaluation may have.
    pub effects: Effects,
    /// How it can fail.
    pub errors: ErrorClass,
    /// How it is evaluated.
    pub path: PrimPath,
}

/// The effect class of a catalog row.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Class {
    /// A tag test: no effect, no failure.
    Pure,
    /// Inspects its arguments without allocating and may throw.
    Checked,
    /// Also reads mutable heap state without allocating, such as a slot that
    /// [`Class::Writes`] stores: it is not moved across a write (#1387).
    Reads,
    /// Writes mutable heap state through the barrier without allocating.
    Writes,
    /// Computes from its arguments: allocates and may throw.
    Compute,
    /// Also reads or writes runtime state (builders, buffers, interning).
    State,
    /// Also performs input or output.
    Io,
    /// May run arbitrary Clojure code: every effect.
    Calls,
    /// `throw`: allocates, then unwinds.
    Throw,
    /// May also end the process.
    Fatal,
}

impl Class {
    /// The effects and error class of the class.
    fn contract(self) -> (Effects, ErrorClass) {
        let alloc = Effects::MAY_ALLOCATE.union(Effects::MAY_SAFEPOINT);
        let throws = alloc.union(Effects::MAY_THROW);
        let state = throws
            .union(Effects::READS_STATE)
            .union(Effects::WRITES_STATE);
        let every = state.union(Effects::MAY_PERFORM_IO);
        match self {
            Self::Pure => (Effects::none(), ErrorClass::None),
            Self::Checked => (Effects::MAY_THROW, ErrorClass::Catchable),
            Self::Reads => (
                Effects::MAY_THROW.union(Effects::READS_STATE),
                ErrorClass::Catchable,
            ),
            Self::Writes => (
                Effects::MAY_THROW
                    .union(Effects::READS_STATE)
                    .union(Effects::WRITES_STATE),
                ErrorClass::Catchable,
            ),
            Self::Compute => (throws, ErrorClass::Catchable),
            Self::State => (state, ErrorClass::Catchable),
            Self::Io | Self::Calls => (every, ErrorClass::Catchable),
            // cljn_throw allocates the exception's stack trace before unwinding.
            Self::Throw => (throws, ErrorClass::Catchable),
            Self::Fatal => (every, ErrorClass::Fatal),
        }
    }
}

/// A catalog row before the result fact is attached.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Shape {
    class: Class,
    arity: PrimArity,
    path: PrimPath,
}

/// A row of `class` with any `arity` and `path`.
pub(crate) const fn shape(class: Class, arity: PrimArity, path: PrimPath) -> Shape {
    Shape { class, arity, path }
}

/// A row of `class` calling `symbol` with exactly `arity` arguments.
pub(crate) const fn rt(class: Class, arity: u8, symbol: &'static str) -> Shape {
    shape(class, PrimArity::Exact(arity), PrimPath::Runtime(symbol))
}

/// The descriptor of `prim`.
pub fn descriptor(prim: Prim) -> PrimDescriptor {
    let shape = core::shape_of(prim);
    let (effects, errors) = shape.class.contract();
    PrimDescriptor {
        arity: shape.arity,
        result: result(prim),
        effects,
        errors,
        path: shape.path,
    }
}

/// The result fact of `prim`, as `clojure-codegen` classifies it today; a
/// codegen test keeps the two classifications equal. The or-pattern lists
/// mirror codegen's tables, so the function is exempt from the length target.
fn result(prim: Prim) -> PrimResult {
    match prim {
        Prim::Throw => PrimResult::NoReturn,
        Prim::Count
        | Prim::Compare
        | Prim::IntOf
        | Prim::Bget
        | Prim::FileSize
        | Prim::FileModified => PrimResult::Fixnum,
        Prim::Eq
        | Prim::Lt
        | Prim::Le
        | Prim::Gt
        | Prim::Ge
        | Prim::Not
        | Prim::NilP
        | Prim::EmptyP
        | Prim::Contains
        | Prim::Println
        | Prim::Print
        | Prim::Spit
        | Prim::FileExists
        | Prim::CharOf
        | Prim::UncheckedByte
        | Prim::CharP
        | Prim::ReadChar
        | Prim::ValidUtf8
        | Prim::WriteBytes
        | Prim::ByteInputP
        | Prim::ByteOutputP
        | Prim::SeekFile
        | Prim::TruncateFile
        | Prim::PositionFile
        | Prim::FileReaderP
        | Prim::FileWriterP
        | Prim::CreateSymlink
        | Prim::NativeSymlinkP
        | Prim::PathAbsolute
        | Prim::ReaderEof
        | Prim::SpitBytes
        | Prim::Close
        | Prim::Flush
        | Prim::StreamClosed
        | Prim::StreamReaderP
        | Prim::StreamWriterP
        | Prim::ReadCharFrom
        | Prim::UnreadCharTo
        | Prim::WriteTo
        | Prim::FlushWriter
        | Prim::CloseableP
        | Prim::Mkdir
        | Prim::Mkdirs
        | Prim::DeleteFile
        | Prim::Rename
        | Prim::DirectoryP
        | Prim::FileP
        | Prim::FloatP
        | Prim::StringP
        | Prim::IntP
        | Prim::KeywordP
        | Prim::SymbolP
        | Prim::SeqP
        | Prim::StringOp(StringOp::IndexOf | StringOp::StartsWith | StringOp::EndsWith)
        | Prim::VectorP
        | Prim::Query(QueryOp::PersistentVectorP | QueryOp::ZeroP)
        | Prim::HostObject(HostObjectOp::IsHost)
        | Prim::MapP
        | Prim::BytesP
        | Prim::HttpServerPort
        | Prim::HttpServerRespond
        | Prim::HttpServerClose
        | Prim::HttpServerStop => PrimResult::Immediate,
        _ => PrimResult::Value,
    }
}
