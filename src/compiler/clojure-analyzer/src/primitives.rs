//! Primitive name table and arity checks for the fixed set of backend
//! primitives recognized directly by the analyzer.

use crate::ast::*;
use clojure_diagnostics::Diagnostic;
use clojure_span::Span;

/// The primitive that implements the `clojure.core` function `name`, if any.
pub(crate) fn prim_of(name: &str) -> Option<Prim> {
    Some(match name {
        "+" => Prim::Add,
        "-" => Prim::Sub,
        "*" => Prim::Mul,
        "quot" => Prim::Quot,
        "mod" => Prim::Mod,
        "inc" => Prim::Inc,
        "unchecked-inc" => Prim::UncheckedInc,
        "dec" => Prim::Dec,
        "=" => Prim::Eq,
        "<" => Prim::Lt,
        "<=" => Prim::Le,
        ">" => Prim::Gt,
        ">=" => Prim::Ge,
        "not" => Prim::Not,
        "nil?" => Prim::NilP,
        "empty?" => Prim::EmptyP,
        "cons" => Prim::Cons,
        "first" => Prim::First,
        "rest" => Prim::Rest,
        "count" => Prim::Count,
        "list" => Prim::List,
        "str" => Prim::Str,
        "println" => Prim::Println,
        "print" => Prim::Print,
        "pr" => Prim::Pr,
        "prn" => Prim::Prn,
        "newline" => Prim::Newline,
        "get" => Prim::Get,
        "nth" => Prim::Nth,
        "assoc" => Prim::Assoc,
        "dissoc" => Prim::Dissoc,
        "contains?" => Prim::Contains,
        "keys" => Prim::Keys,
        "vals" => Prim::Vals,
        "conj" => Prim::Conj,
        "vector" => Prim::Vector,
        "hash-map" => Prim::HashMap,
        "hash-set" => Prim::HashSet,
        "sorted-map" => Prim::SortedMap,
        "sorted-set" => Prim::SortedSet,
        "compare" => Prim::Compare,
        "throw" => Prim::Throw,
        "transient" => Prim::Transient,
        "persistent!" => Prim::PersistentBang,
        "conj!" => Prim::ConjBang,
        "assoc!" => Prim::AssocBang,
        "dissoc!" => Prim::DissocBang,
        "slurp" => Prim::Slurp,
        "spit" => Prim::Spit,
        "file-exists?" => Prim::FileExists,
        "getenv" => Prim::Getenv,
        "read-line" => Prim::ReadLine,
        "read-char" => Prim::ReadChar,
        "char" => Prim::CharOf,
        "int" => Prim::IntOf,
        // `int` always returns a fixnum; `long` may return a boxed Long (#890).
        "long" => Prim::Query(QueryOp::LongOf),
        "unchecked-long" => Prim::Query(QueryOp::UncheckedLong),
        "unchecked-int" => Prim::Query(QueryOp::UncheckedInt),
        "char?" => Prim::CharP,
        "path-join" => Prim::PathJoin,
        "file-name" => Prim::FileName,
        "parent" => Prim::Parent,
        "bytes" => Prim::Bytes,
        "bytes->string" => Prim::BytesToString,
        "bget" => Prim::Bget,
        "__cljn-bset!" => Prim::Bset,
        "string-reader" => Prim::StringReader,
        "string-writer" => Prim::StringWriter,
        "writer->string" => Prim::WriterToString,
        "stream-closed" => Prim::StreamClosed,
        "reader?" => Prim::StreamReaderP,
        "writer?" => Prim::StreamWriterP,
        "closeable?" => Prim::CloseableP,
        "read-char-from" => Prim::ReadCharFrom,
        "read-line-from" => Prim::ReadLineFrom,
        "unread-char-to" => Prim::UnreadCharTo,
        "write-to" => Prim::WriteTo,
        "flush-writer" => Prim::FlushWriter,
        "bytes-of-vec" => Prim::BytesOfVec,
        "bytes->vec" => Prim::BytesToVec,
        "valid-utf8?" => Prim::ValidUtf8,
        "byte-input-stream" => Prim::ByteInputStream,
        "byte-output-stream" => Prim::ByteOutputStream,
        "read-bytes" => Prim::ReadBytes,
        "write-bytes!" => Prim::WriteBytes,
        "output-bytes" => Prim::OutputBytes,
        "read-block!" => Prim::ReadBlock,
        "byte-input?" => Prim::ByteInputP,
        "byte-output?" => Prim::ByteOutputP,
        "seek-file" => Prim::SeekFile,
        "truncate-file" => Prim::TruncateFile,
        "position-file" => Prim::PositionFile,
        "file-reader?" => Prim::FileReaderP,
        "file-writer?" => Prim::FileWriterP,
        "create-symlink" => Prim::CreateSymlink,
        "read-link" => Prim::ReadLink,
        "native-symlink?" => Prim::NativeSymlinkP,
        "path-absolute" => Prim::PathAbsolute,
        "path-normalize" => Prim::PathNormalize,
        "real-path" => Prim::RealPath,
        "process-cwd" => Prim::ProcessCwd,
        "process-environment" => Prim::ProcessEnvironment,
        "process-stop-handler!" => Prim::ProcessStopHandler,
        "process-stop-requested?" => Prim::ProcessStopRequested,
        "__cljn-process-run" => Prim::ProcessRun,
        "__cljn-process-info" => Prim::ProcessInfo,
        "slurp-bytes" => Prim::SlurpBytes,
        "spit-bytes" => Prim::SpitBytes,
        "read-string" => Prim::ReadString,
        "read-from" => Prim::ReadFrom,
        "__cljn-read-string-tagged" => Prim::ReadStringTagged,
        "__cljn-read-from-tagged" => Prim::ReadFromTagged,
        "reader-eof?" => Prim::ReaderEof,
        "writer" => Prim::WriterOpen,
        "reader" => Prim::ReaderOpen,
        "close" => Prim::Close,
        "flush" => Prim::Flush,
        "mkdir" => Prim::Mkdir,
        "mkdirs" => Prim::Mkdirs,
        "list-dir" => Prim::ListDir,
        "delete-file" => Prim::DeleteFile,
        "rename" => Prim::Rename,
        "directory?" => Prim::DirectoryP,
        "file?" => Prim::FileP,
        "file-size" => Prim::FileSize,
        "file-modified" => Prim::FileModified,
        "/" => Prim::Div,
        "float?" => Prim::FloatP,
        "double" => Prim::DoubleOf,
        "unchecked-byte" => Prim::UncheckedByte,
        "string?" => Prim::StringP,
        "int?" => Prim::IntP,
        "keyword?" => Prim::KeywordP,
        "symbol?" => Prim::SymbolP,
        "seq?" => Prim::SeqP,
        // Internal entries of the native clojure.string namespace (issue #230).
        "__cljn-str-index-of" => Prim::StringOp(StringOp::IndexOf),
        "__cljn-str-starts-with?" => Prim::StringOp(StringOp::StartsWith),
        "__cljn-str-ends-with?" => Prim::StringOp(StringOp::EndsWith),
        "__cljn-str-replace" => Prim::StringOp(StringOp::Replace),
        "__cljn-str-upper" => Prim::StringOp(StringOp::Upper),
        "__cljn-str-lower" => Prim::StringOp(StringOp::Lower),
        "__cljn-str-trim" => Prim::StringOp(StringOp::Trim),
        "__cljn-str-sub" => Prim::StringOp(StringOp::Sub),
        "__cljn-str-capitalize" => Prim::StringOp(StringOp::Capitalize),
        "__cljn-str-format-float" => Prim::StringOp(StringOp::FormatFloat),
        "keyword" => Prim::Keyword,
        "fn?" => Prim::Query(QueryOp::FnP),
        "sorted?" => Prim::Query(QueryOp::SortedP),
        "set?" => Prim::Query(QueryOp::SetP),
        "__cljn-gensym-next" => Prim::Query(QueryOp::GensymNext),
        "__cljn-random-unit" => Prim::Query(QueryOp::RandomUnit),
        "__cljn-random-uuid" => Prim::Query(QueryOp::RandomUuid),
        "__cljn-uuid-parse" => Prim::Query(QueryOp::UuidParse),
        "__cljn-type-key" => Prim::Query(QueryOp::TypeKey),
        "__cljn-class-code" => Prim::Query(QueryOp::ClassCode),
        "__cljn-zero?" => Prim::Query(QueryOp::ZeroP),
        "__cljn-seq" => Prim::Query(QueryOp::Seq),
        "__cljn-lazy-new" => Prim::Query(QueryOp::LazySeq),
        "__cljn-lazy-filter" => Prim::Query(QueryOp::LazyFilter),
        "__cljn-class-isa?" => Prim::Query(QueryOp::ClassIsa),
        "__cljn-map-entry" => Prim::Query(QueryOp::MapEntry),
        "__cljn-reader-class!" => Prim::Query(QueryOp::SetReaderClass),
        "__cljn-capability" => Prim::Query(QueryOp::Capability),
        "identical?" => Prim::Query(QueryOp::Identical),
        "__cljn-bit-and" => Prim::Query(QueryOp::BitAnd),
        "__cljn-bits" => Prim::Query(QueryOp::Bits),
        "__cljn-long-from-halves" => Prim::Query(QueryOp::LongFromHalves),
        "__cljn-bigint-parse" => Prim::Query(QueryOp::BigIntParse),
        "__cljn-integer-to-string" => Prim::Query(QueryOp::IntegerToString),
        "__cljn-promoting-arith" => Prim::Query(QueryOp::PromotingArith),
        "__cljn-double-to-integer" => Prim::Query(QueryOp::DoubleToInteger),
        "__cljn-math" => Prim::Query(QueryOp::Math),
        "__cljn-hasheq" => Prim::Query(QueryOp::HashEq),
        "__cljn-process-control" => Prim::Query(QueryOp::ProcessControl),
        "__cljn-multi-method" => Prim::Query(QueryOp::MultiMethod),
        "__cljn-multi-dispatch-fn" => Prim::Query(QueryOp::MultiDispatchFn),
        "__cljn-multi-record!" => Prim::Query(QueryOp::MultiRecord),
        "__cljn-multi-id" => Prim::Query(QueryOp::MultiId),
        "__cljn-ratio-part" => Prim::Query(QueryOp::RatioPart),
        "__cljn-sorted-empty-by" => Prim::Query(QueryOp::SortedEmptyBy),
        "__cljn-sorted-comparator" => Prim::Query(QueryOp::SortedComparator),
        "__cljn-sorted-range" => Prim::Query(QueryOp::SortedRange),
        "__cljn-to-bigdec" => Prim::Query(QueryOp::ToBigDec),
        "__cljn-bigdec-integer" => Prim::Query(QueryOp::BigDecInteger),
        "__cljn-not-fn-hook!" => Prim::Query(QueryOp::SetNotFnHook),
        "__cljn-no-method-hook!" => Prim::Query(QueryOp::SetNoMethodHook),
        "__cljn-cast-hook!" => Prim::Query(QueryOp::SetCastHook),
        "__cljn-arity-hook!" => Prim::Query(QueryOp::SetArityHook),
        "__cljn-multi-isa-hook!" => Prim::Query(QueryOp::SetMultiIsaHook),
        "__cljn-stack-overflow-hook!" => Prim::Query(QueryOp::SetStackOverflowHook),
        "__cljn-persistent-vector?" => Prim::Query(QueryOp::PersistentVectorP),
        "__cljn-vec-meta" => Prim::Query(QueryOp::VecMeta),
        "__cljn-vec-with-meta" => Prim::Query(QueryOp::VecWithMeta),
        "__cljn-ref-new" => Prim::Ref(RefOp::New),
        "__cljn-ref-get" => Prim::Ref(RefOp::Get),
        "__cljn-ref-put" => Prim::Ref(RefOp::Put),
        "__cljn-ref-kind" => Prim::Ref(RefOp::Kind),
        "__cljn-ref-meta" => Prim::Ref(RefOp::Meta),
        "__cljn-ref-set-meta!" => Prim::Ref(RefOp::SetMeta),
        "__cljn-ref-watches" => Prim::Ref(RefOp::Watches),
        "__cljn-ref-set-watches!" => Prim::Ref(RefOp::SetWatches),
        // Native java.lang.StringBuilder behind host interop (#324).
        "__cljn-sb-new" => Prim::Builder(BuilderOp::New),
        "__cljn-sb-append" => Prim::Builder(BuilderOp::Append),
        "__cljn-sb-delete" => Prim::Builder(BuilderOp::Delete),
        "__cljn-sb-resize" => Prim::Builder(BuilderOp::Resize),
        "__cljn-sb-to-string" => Prim::Builder(BuilderOp::ToString),
        "__cljn-sb-length" => Prim::Builder(BuilderOp::Length),
        "__cljn-sb-capacity" => Prim::Builder(BuilderOp::Capacity),
        "__cljn-sb?" => Prim::Builder(BuilderOp::BuilderP),
        // Instances of registered host classes: the Throwable family (#325).
        "__cljn-host-object" => Prim::HostObject(HostObjectOp::New),
        "__cljn-host-object-class" => Prim::HostObject(HostObjectOp::Class),
        "__cljn-host-object?" => Prim::HostObject(HostObjectOp::IsHost),
        "__cljn-host-object-slot" => Prim::HostObject(HostObjectOp::Slot),
        "__cljn-host-object-set!" => Prim::HostObject(HostObjectOp::Set),
        "__cljn-regex-compile" => Prim::Regex(RegexOp::Compile),
        "__cljn-regex-find" => Prim::Regex(RegexOp::Find),
        "__cljn-regex-matches" => Prim::Regex(RegexOp::Matches),
        "__cljn-regex-slice" => Prim::Regex(RegexOp::Slice),
        "__cljn-regex-next" => Prim::Regex(RegexOp::Next),
        "__cljn-print-hook!" => Prim::PrintMethod(PrintOp::SetHook),
        "__cljn-print-native" => Prim::PrintMethod(PrintOp::Native),
        "symbol" => Prim::Symbol,
        "name" => Prim::Name,
        "namespace" => Prim::Namespace,
        "vector?" => Prim::VectorP,
        "map?" => Prim::MapP,
        "bytes?" => Prim::BytesP,
        "str-split" => Prim::StrSplit,
        "__cljn-jvm" => Prim::Jvm,
        "parse-http-request" => Prim::ParseHttpRequest,
        "serialize-http-response" => Prim::SerializeHttpResponse,
        "http-server-open" => Prim::HttpServerOpen,
        "http-server-port" => Prim::HttpServerPort,
        "http-server-accept" => Prim::HttpServerAccept,
        "http-server-respond" => Prim::HttpServerRespond,
        "http-server-close" => Prim::HttpServerClose,
        "http-server-stop" => Prim::HttpServerStop,
        _ => return None,
    })
}

/// Returns a native intrinsic for an eligible compiled-core call.
///
/// Other arities and functions used as values keep their compiled-core
/// definitions. The caller rules out local or non-core global bindings.
pub(crate) fn core_intrinsic(name: &str, argc: usize) -> Option<Prim> {
    match (name, argc) {
        ("max", 2) => Some(Prim::Max),
        ("min", 2) => Some(Prim::Min),
        ("zero?", 1) => Some(Prim::Query(QueryOp::ZeroP)),
        ("seq", 1) => Some(Prim::Query(QueryOp::Seq)),
        _ => None,
    }
}

/// Returns the canonical arity when a primitive is used as a first-class value.
///
/// Variadic and synthesized primitives return `None`.
pub(crate) fn prim_value_arity(prim: Prim) -> Option<usize> {
    Some(match prim {
        Prim::Inc
        | Prim::UncheckedInc
        | Prim::Dec
        | Prim::Not
        | Prim::NilP
        | Prim::EmptyP
        | Prim::First
        | Prim::Rest
        | Prim::Count
        | Prim::Keys
        | Prim::Throw
        | Prim::Transient
        | Prim::PersistentBang
        | Prim::Slurp
        | Prim::FileExists
        | Prim::Getenv
        | Prim::CharOf
        | Prim::IntOf
        | Prim::CharP
        | Prim::FileName
        | Prim::Parent
        | Prim::Bytes
        | Prim::BytesToString
        | Prim::BytesOfVec
        | Prim::BytesToVec
        | Prim::ValidUtf8
        | Prim::SlurpBytes
        | Prim::ReadString
        | Prim::ReadFrom
        | Prim::ReaderEof
        | Prim::ParseHttpRequest
        | Prim::SerializeHttpResponse
        | Prim::HttpServerOpen
        | Prim::HttpServerPort
        | Prim::HttpServerAccept
        | Prim::HttpServerClose
        | Prim::HttpServerStop
        | Prim::WriterOpen
        | Prim::ReaderOpen
        | Prim::Close
        | Prim::Mkdir
        | Prim::Mkdirs
        | Prim::ListDir
        | Prim::DeleteFile
        | Prim::DirectoryP
        | Prim::FileP
        | Prim::FileSize
        | Prim::FileModified
        | Prim::FloatP
        | Prim::DoubleOf
        | Prim::UncheckedByte
        | Prim::StringP
        | Prim::IntP
        | Prim::KeywordP
        | Prim::SymbolP
        | Prim::SeqP
        | Prim::Symbol
        | Prim::Keyword
        | Prim::Name
        | Prim::Namespace
        | Prim::VectorP
        | Prim::MapP
        | Prim::BytesP
        | Prim::WriterToString
        | Prim::StreamClosed
        | Prim::StreamReaderP
        | Prim::StreamWriterP
        | Prim::ReadCharFrom
        | Prim::ReadLineFrom
| Prim::FlushWriter
        | Prim::CloseableP
        | Prim::ByteInputStream
        | Prim::OutputBytes
        | Prim::ByteInputP
        | Prim::ByteOutputP
        | Prim::PositionFile
        | Prim::FileReaderP
        | Prim::FileWriterP
        | Prim::ReadLink
        | Prim::NativeSymlinkP
        | Prim::PathAbsolute
        | Prim::PathNormalize
        | Prim::RealPath
        | Prim::Vals => 1,
        Prim::ByteOutputStream => 0,
        Prim::ProcessCwd | Prim::ProcessEnvironment | Prim::ProcessStopHandler | Prim::ProcessStopRequested => 0,
        Prim::ProcessInfo => 0,
        Prim::ProcessRun => 2,
        Prim::Newline => 0,
        Prim::ReadBytes | Prim::WriteBytes | Prim::ReadBlock | Prim::SeekFile | Prim::TruncateFile | Prim::CreateSymlink => 2,
        Prim::ReadStringTagged | Prim::ReadFromTagged => 2,
        Prim::StringWriter => 0,
        Prim::UnreadCharTo | Prim::WriteTo => 2,
        Prim::Add
        | Prim::Sub
        | Prim::Mul
        | Prim::Quot
        | Prim::Mod
        | Prim::Eq
        | Prim::Lt
        | Prim::Le
        | Prim::Gt
        | Prim::Ge
        | Prim::Max
        | Prim::Min
        | Prim::Cons
        | Prim::Get
        | Prim::Nth
        | Prim::Dissoc
        | Prim::Contains
        | Prim::Compare
        | Prim::ConjBang
        | Prim::DissocBang
        | Prim::Spit
        | Prim::PathJoin
        | Prim::Bget
        | Prim::SpitBytes
        | Prim::Rename
        | Prim::Div
        | Prim::StrSplit
        | Prim::HttpServerRespond
        | Prim::Conj => 2,
        Prim::Assoc | Prim::AssocBang | Prim::Jvm | Prim::Bset => 3,
        Prim::StringOp(op) => op.arity(),
        Prim::Query(op) => op.arity(),
        Prim::Ref(op) => op.arity(),
        Prim::Builder(op) => op.arity(),
        Prim::HostObject(op) => op.arity(),
        Prim::Regex(op) => op.arity(),
        Prim::PrintMethod(op) => op.arity(),
        Prim::Str
        | Prim::List
        | Prim::Vector
        | Prim::HashMap
        | Prim::HashSet
        | Prim::SortedMap
        | Prim::SortedSet
        | Prim::Println
        | Prim::Try // sintetizada; nunca usada como valor de 1ª classe
        | Prim::WithOutStr // idem: só via forma especial
        | Prim::VarGet // sintetizada (leitura de Var dinâmica)
        | Prim::WithBinding // sintetizada (desugar de binding)
        | Prim::ReadLine // 0-ária; use (fn [] (read-line)) como valor
        | Prim::ReadChar // idem
        | Prim::Flush // 0-ária
        | Prim::StringReader // sintetizada (with-in-str)
        | Prim::Pr
        | Prim::Prn
        | Prim::Print => return None,
    })
}

/// E0105 unless `prim` accepts `n` arguments.
pub(crate) fn check_prim_arity(prim: Prim, n: usize, span: Span) -> Result<(), Diagnostic> {
    let ok = match prim {
        Prim::Sub | Prim::Add | Prim::Mul => n >= 1,
        Prim::Quot
        | Prim::Mod
        | Prim::Cons
        | Prim::Dissoc
        | Prim::Contains
        | Prim::ConjBang
        | Prim::DissocBang
        | Prim::Spit
        | Prim::Conj => n == 2,
        // ADR-0008: arities 2 and 3 (not-found) for both indexed and keyed lookup.
        Prim::Nth | Prim::Get => n == 2 || n == 3,
        Prim::AssocBang => n == 3,
        Prim::Assoc => n >= 3 && n % 2 == 1, // coll + um ou mais pares
        Prim::Inc
        | Prim::UncheckedInc
        | Prim::Dec
        | Prim::Not
        | Prim::NilP
        | Prim::EmptyP
        | Prim::First
        | Prim::Rest
        | Prim::Count
        | Prim::Keys
        | Prim::Throw
        | Prim::Transient
        | Prim::PersistentBang
        | Prim::Slurp
        | Prim::FileExists
        | Prim::Getenv
        | Prim::Vals => n == 1,
        Prim::Try => n == 3,
        Prim::WithOutStr => n == 1,
        Prim::VarGet => n == 1,
        Prim::WithBinding => n == 3,
        Prim::ReadLine => n == 0,
        Prim::ReadChar => n == 0,
        Prim::StringReader => n == 1,
        Prim::StringWriter => n == 0,
        Prim::WriterToString
        | Prim::StreamClosed
        | Prim::StreamReaderP
        | Prim::StreamWriterP
        | Prim::ReadCharFrom
        | Prim::ReadLineFrom
        | Prim::FlushWriter
        | Prim::CloseableP => n == 1,
        Prim::UnreadCharTo | Prim::WriteTo => n == 2,
        Prim::CharOf | Prim::IntOf | Prim::CharP => n == 1,
        Prim::StringP | Prim::IntP | Prim::KeywordP | Prim::VectorP | Prim::MapP | Prim::BytesP => {
            n == 1
        }
        Prim::SymbolP | Prim::SeqP | Prim::Name | Prim::Namespace => n == 1,
        Prim::Symbol | Prim::Keyword => n == 1 || n == 2,
        Prim::StringOp(op) => n == op.arity(),
        Prim::Query(op) => n == op.arity(),
        Prim::Ref(op) => n == op.arity(),
        Prim::Builder(op) => n == op.arity(),
        Prim::HostObject(op) => n == op.arity(),
        Prim::Regex(op) => n == op.arity(),
        Prim::PrintMethod(op) => n == op.arity(),
        Prim::PathJoin => n == 2,
        Prim::FileName | Prim::Parent => n == 1,
        Prim::Bytes | Prim::BytesToString | Prim::SlurpBytes | Prim::ReadString => n == 1,
        Prim::ReadFrom | Prim::ReaderEof => n == 1,
        Prim::ReadStringTagged | Prim::ReadFromTagged => n == 2,
        Prim::BytesOfVec | Prim::BytesToVec | Prim::ValidUtf8 => n == 1,
        Prim::ByteOutputStream => n == 0,
        Prim::ByteInputStream | Prim::OutputBytes | Prim::ByteInputP | Prim::ByteOutputP => n == 1,
        Prim::ReadBytes | Prim::WriteBytes | Prim::ReadBlock => n == 2,
        Prim::PositionFile | Prim::FileReaderP | Prim::FileWriterP => n == 1,
        Prim::ReadLink | Prim::NativeSymlinkP => n == 1,
        Prim::PathAbsolute | Prim::PathNormalize | Prim::RealPath => n == 1,
        Prim::ProcessCwd
        | Prim::ProcessEnvironment
        | Prim::ProcessStopHandler
        | Prim::ProcessStopRequested
        | Prim::ProcessInfo => n == 0,
        Prim::ProcessRun => n == 2,
        Prim::CreateSymlink => n == 2,
        Prim::SeekFile | Prim::TruncateFile => n == 2,
        Prim::ParseHttpRequest | Prim::SerializeHttpResponse => n == 1,
        // (http-server-open port) or (http-server-open port host) (#645).
        Prim::HttpServerOpen => n == 1 || n == 2,
        Prim::HttpServerPort
        | Prim::HttpServerAccept
        | Prim::HttpServerClose
        | Prim::HttpServerStop => n == 1,
        Prim::HttpServerRespond => n == 2,
        Prim::Bget | Prim::SpitBytes | Prim::StrSplit => n == 2,
        Prim::Bset => n == 3,
        Prim::Jvm => n == 3,
        Prim::WriterOpen | Prim::ReaderOpen | Prim::Close => n == 1,
        Prim::Flush => n == 0,
        Prim::Mkdir
        | Prim::Mkdirs
        | Prim::ListDir
        | Prim::DeleteFile
        | Prim::DirectoryP
        | Prim::FileP
        | Prim::FileSize
        | Prim::FileModified
        | Prim::FloatP
        | Prim::DoubleOf
        | Prim::UncheckedByte => n == 1,
        Prim::Rename | Prim::Div => n == 2,
        Prim::Eq | Prim::Lt | Prim::Le | Prim::Gt | Prim::Ge | Prim::Compare => n == 2,
        Prim::Max | Prim::Min => n == 2,
        Prim::HashMap | Prim::SortedMap => n & 1 == 0,
        Prim::Newline => n == 0,
        Prim::List
        | Prim::Str
        | Prim::Println
        | Prim::Print
        | Prim::Pr
        | Prim::Prn
        | Prim::Vector
        | Prim::HashSet
        | Prim::SortedSet => true,
    };
    if ok {
        Ok(())
    } else {
        Err(Diagnostic::error(
            "E0105",
            format!("aridade inválida para primitiva ({n} args)"),
        )
        .with_span(span))
    }
}

pub(crate) use clojure_expand::subset::unsupported;

/// Rejects a structural literal without a native representation or engine.
pub(crate) fn unsupported_literal(form: &clojure_syntax::Form, span: Span) -> Diagnostic {
    unsupported(
        format!("literal {} ainda não é compilável", form.kind()),
        span,
    )
}

#[cfg(test)]
#[path = "../tests/unit/primitives/mod.rs"]
mod tests;
