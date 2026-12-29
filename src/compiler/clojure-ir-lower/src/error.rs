//! Errors of the AST → IR lowering (D43 of #499): no partial module is
//! returned, so a caller never sees an incompletely lowered program.

use clojure_span::Span;
use std::fmt;

/// Why a program could not be lowered.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LowerErrorKind {
    /// A construct whose lowering belongs to a later issue.
    Unsupported {
        /// The construct, as an analyzer `Ast` variant name.
        construct: &'static str,
        /// The issue that owns its lowering.
        owner: u32,
    },
    /// A `recur` with a different argument count than its loop or method.
    RecurArity {
        /// Bindings of the target.
        expected: usize,
        /// Arguments of the `recur`.
        actual: usize,
    },
    /// A `recur` outside every loop and method.
    RecurWithoutTarget,
    /// A local slot read before any binding defines it.
    UnboundLocal(u32),
    /// A `throw` with other than one argument.
    ThrowArity(usize),
    /// A capture read outside a lambda, which has no closure to read.
    CaptureOutsideClosure(u32),
    /// A call or function value naming no function of the program.
    UnknownFunction(String),
    /// A primitive called with an argument count its catalog row rejects.
    PrimitiveArity {
        /// The operation, as its `Prim` debug name.
        primitive: String,
        /// The argument count of the call.
        count: usize,
    },
    /// The verifier rejected the lowered module: a lowering defect.
    Invalid(String),
}

/// A lowering failure in one function.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LowerError {
    /// The IR name of the function being lowered: the analyzer name, or `main`.
    pub function: String,
    /// What went wrong.
    pub kind: LowerErrorKind,
    /// The closest known source span.
    pub span: Option<Span>,
}

impl fmt::Display for LowerError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: ", self.function)?;
        match &self.kind {
            LowerErrorKind::Unsupported { construct, owner } => {
                write!(
                    formatter,
                    "{construct} ainda não tem lowering para o IR (#{owner})"
                )
            }
            LowerErrorKind::RecurArity { expected, actual } => write!(
                formatter,
                "recur com {actual} argumentos para um alvo de {expected}"
            ),
            LowerErrorKind::RecurWithoutTarget => {
                formatter.write_str("recur fora de loop ou método")
            }
            LowerErrorKind::UnboundLocal(slot) => {
                write!(formatter, "local {slot} lido antes da definição")
            }
            LowerErrorKind::ThrowArity(count) => write!(formatter, "throw com {count} argumentos"),
            LowerErrorKind::CaptureOutsideClosure(index) => {
                write!(formatter, "captura {index} fora de uma closure")
            }
            LowerErrorKind::UnknownFunction(name) => {
                write!(formatter, "função {name} inexistente no programa")
            }
            LowerErrorKind::PrimitiveArity { primitive, count } => {
                write!(formatter, "primitiva {primitive} com {count} argumentos")
            }
            LowerErrorKind::Invalid(message) => {
                write!(formatter, "IR inválida após o lowering: {message}")
            }
        }
    }
}

impl std::error::Error for LowerError {}
