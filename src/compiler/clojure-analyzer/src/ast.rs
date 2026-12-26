//! Backend-oriented AST, primitive table, and closure-related structures
//! produced by [`crate::analyze`]. Only call nodes carry a source span, for the
//! optimization IR; diagnostics are emitted while `analysis` owns the forms.

use clojure_span::Span;

/// Backend-oriented expression in the compilable subset.
///
/// Local and capture names have already been resolved to numeric slots. `Call`,
/// `CallValue` and `Apply` carry their source span, which the optimization IR
/// copies to its instructions (#493); spans never affect code generation.
#[derive(Debug, Clone)]
pub enum Ast {
    /// Signed 64-bit integer literal.
    Int(i64),
    /// IEEE-754 double literal (boxed at runtime).
    Float(f64),
    /// Boolean literal.
    Bool(bool),
    /// The `nil` literal.
    Nil,
    /// Owned UTF-8 string literal.
    Str(String),
    /// Keyword encoded without the leading colon.
    Keyword(String),
    /// Symbol encoded as its `ns/name` or `name` text (issue #214).
    Symbol(String),
    /// Vector literal whose elements evaluate left to right.
    VecLit(Vec<Ast>),
    /// Set literal whose elements evaluate left to right.
    SetLit(Vec<Ast>),
    /// Map literal whose key/value pairs preserve source order.
    MapLit(Vec<(Ast, Ast)>),
    /// Read a top-level `def` global by its permanent-root index (ADR-0013).
    GlobalRef(u32),
    /// Initialize a top-level `def` global once, in source order (ADR-0013).
    DefGlobal {
        /// Permanent-root slot assigned to the namespace-qualified global.
        index: u32,
        /// Expression evaluated once to initialize the global slot.
        value: Box<Ast>,
    },
    /// Local slot in the current function or lambda frame.
    Local(u32),
    /// Captured value read from `self->freev[index]`.
    Capture(u32),
    /// Top-level function used as a value; lowering creates a zero-capture closure.
    FnRef(String),
    /// Closure construction with captures evaluated in the enclosing context.
    MakeFn {
        /// Generated top-level symbol containing the lambda body.
        lambda: String,
        /// Canonical callable arity stored in the closure header.
        arity: usize,
        /// Capture expressions in the lambda's assigned capture-slot order.
        captures: Vec<Ast>,
    },
    /// Conditional expression: test, then branch, else branch.
    If(Box<Ast>, Box<Ast>, Box<Ast>),
    /// Ordered expression sequence whose last value is returned.
    Do(Vec<Ast>),
    /// Lexical bindings followed by their body.
    Let {
        /// Local slot and initializer pairs in evaluation order.
        slots: Vec<(u32, Ast)>,
        /// Expression evaluated after all bindings are installed.
        body: Box<Ast>,
    },
    /// Recur target with mutable iteration slots.
    Loop {
        /// Local slot and initial-value pairs.
        slots: Vec<(u32, Ast)>,
        /// Loop body that may produce [`Ast::Recur`].
        body: Box<Ast>,
    },
    /// Tail transfer to the nearest loop or function method.
    Recur(Vec<Ast>),
    /// Direct call to a primitive or known top-level function.
    Call {
        /// Statically selected target.
        callee: Callee,
        /// Eager argument expressions in call order.
        args: Vec<Ast>,
        /// Source form of the call; `None` for a call the compiler synthesized.
        span: Option<Span>,
    },
    /// Indirect invocation of a first-class callable value.
    CallValue {
        /// Expression producing the callable.
        f: Box<Ast>,
        /// Eager argument expressions.
        args: Vec<Ast>,
        /// Source form of the call; `None` for a call the compiler synthesized.
        span: Option<Span>,
    },
    /// `(apply f a b ... coll)` with explicit fixed and spread arguments.
    Apply {
        /// Expression producing the callable.
        f: Box<Ast>,
        /// Arguments preceding the final collection.
        fixed: Vec<Ast>,
        /// Collection whose elements complete the argument vector.
        coll: Box<Ast>,
        /// Source form of the `apply`; `None` for one the compiler synthesized.
        span: Option<Span>,
    },
    /// Record construction from a type name and field expressions.
    MakeRecord {
        /// Declared record type.
        type_name: String,
        /// Field names and values in declaration order.
        fields: Vec<(String, Ast)>,
    },
    /// Runtime registration of a protocol or multimethod implementation.
    RegisterMethod {
        /// Analyzer-assigned dispatch table identifier.
        method_id: i64,
        /// Dispatch key expression.
        key: Box<Ast>,
        /// Closure implementing the method.
        impl_fn: Box<Ast>,
    },
    /// Runtime registration of a multimethod dispatch function.
    RegisterMulti {
        /// Analyzer-assigned multimethod identifier.
        method_id: i64,
        /// Function applied to invocation arguments to obtain the dispatch key.
        dispatch_fn: Box<Ast>,
    },
}

/// Statically resolved target of a direct call.
#[derive(Debug, Clone)]
pub enum Callee {
    /// Built-in operation lowered through a known runtime or fast path.
    Prim(Prim),
    /// Built-in operation whose operands are proven fixnums by optimization IR.
    ///
    /// The analyzer never emits this marker. The optional optimization adapter
    /// may add it after proving every operand representation; code generation
    /// must retain overflow behavior even though type guards are redundant.
    ProvenFixnumPrim(Prim),
    /// Top-level function symbol.
    Fn(String),
}

/// Built-in operation recognized by semantic analysis.
///
/// Variants are an internal Rust/backend contract. `clojure-codegen` maps each
/// operation to inline lowering, a C ABI symbol, or a synthesized control-flow
/// sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Prim {
    /// Numeric addition.
    Add,
    /// Numeric subtraction.
    Sub,
    /// Numeric multiplication.
    Mul,
    /// Truncating integer quotient.
    Quot,
    /// Euclidean integer remainder.
    Mod,
    /// Increment an integer.
    Inc,
    /// `unchecked-inc`: increment, wrapping `Long/MAX_VALUE` to
    /// `Long/MIN_VALUE` instead of throwing (#1232).
    UncheckedInc,
    /// Decrement an integer.
    Dec,
    /// Structural equality.
    Eq,
    /// Numeric less-than comparison.
    Lt,
    /// Numeric less-than-or-equal comparison.
    Le,
    /// Numeric greater-than comparison.
    Gt,
    /// Numeric greater-than-or-equal comparison.
    Ge,
    /// Binary `clojure.core/max` in call position (#471); other arities and
    /// value uses call the core function.
    Max,
    /// Binary `clojure.core/min` in call position (#471).
    Min,
    /// Clojure logical negation.
    Not,
    /// Test for `nil`.
    NilP,
    /// Test whether a supported collection is empty.
    EmptyP,
    /// Prepend an item to a sequence.
    Cons,
    /// Return the first sequence item.
    First,
    /// Return the sequence after its first item.
    Rest,
    /// Count a supported collection.
    Count,
    /// Construct a list.
    List,
    /// Concatenate printable values as a string.
    Str,
    /// Print values followed by a newline.
    Println,
    /// Print values without a newline.
    Print,
    /// Print values in read syntax without a newline.
    Pr,
    /// Print values in read syntax followed by a newline.
    Prn,
    /// Write a single newline to the current output writer.
    Newline,
    /// Perform associative lookup.
    Get,
    /// Perform indexed lookup.
    Nth,
    /// Associate one or more key/value pairs.
    Assoc,
    /// Remove an associative key.
    Dissoc,
    /// Test for an associative key or set member.
    Contains,
    /// Return map keys.
    Keys,
    /// Return map values.
    Vals,
    /// Add an item to a persistent collection.
    Conj,
    /// Construct a vector.
    Vector,
    /// Construct a hash map.
    HashMap,
    /// Construct a hash set.
    HashSet,
    /// Construct a sorted map.
    SortedMap,
    /// Construct a sorted set.
    SortedSet,
    /// Compare two supported values.
    Compare,
    /// Throw a native exception value.
    Throw,
    /// Synthesized try/catch/finally operation.
    Try,
    /// Convert a persistent collection to a transient.
    Transient,
    /// Freeze a transient collection.
    PersistentBang,
    /// Add an item to a transient collection.
    ConjBang,
    /// Associate a key/value pair in a transient collection.
    AssocBang,
    /// Remove a key from a transient collection.
    DissocBang,
    /// Read a UTF-8 file as a string.
    Slurp,
    /// Write a string to a file.
    Spit,
    /// Test whether a filesystem path exists.
    FileExists,
    /// Read a process environment variable.
    Getenv,
    /// Synthesized output capture operation.
    WithOutStr,
    /// Read a built-in dynamic Var.
    VarGet,
    /// Invoke a thunk with one built-in dynamic Var rebound.
    WithBinding,
    /// Read one line from the current input stream.
    ReadLine,
    /// Create an in-memory string reader.
    StringReader,
    /// Create an in-memory string writer.
    StringWriter,
    /// Return the accumulated text of a string writer.
    WriterToString,
    /// Return nil for a non-stream, else the stream's closed flag.
    StreamClosed,
    /// Predicate: value is a reader.
    StreamReaderP,
    /// Predicate: value is a writer.
    StreamWriterP,
    /// Predicate: value is a closeable file/string stream.
    CloseableP,
    /// Read one character from an explicit reader handle.
    ReadCharFrom,
    /// Read one line from an explicit reader handle.
    ReadLineFrom,
    /// Push one character back into an explicit reader handle.
    UnreadCharTo,
    /// Write a string to an explicit writer handle.
    WriteTo,
    /// Flush an explicit writer handle.
    FlushWriter,
    /// Convert an integer to a character.
    CharOf,
    /// Convert a character to its integer code point.
    IntOf,
    /// Test whether a value is a character.
    CharP,
    /// Read one character from the current input stream.
    ReadChar,
    /// Join two path components.
    PathJoin,
    /// Return the final component of a path.
    FileName,
    /// Return the parent of a path.
    Parent,
    /// Encode a string as bytes.
    Bytes,
    /// Decode bytes as a string.
    BytesToString,
    /// Read one byte by index.
    Bget,
    /// `__cljn-bset!`: store an octet at an index of a byte array in place (#452).
    Bset,
    /// Builds an immutable byte array from a vector of 0..255 fixnums.
    BytesOfVec,
    /// Converts an immutable byte array to a vector of 0..255 fixnums.
    BytesToVec,
    /// Returns whether an immutable byte array holds well-formed UTF-8.
    ValidUtf8,
    /// Byte input stream over an immutable byte array.
    ByteInputStream,
    /// Byte output stream accumulating bytes.
    ByteOutputStream,
    /// Read up to n bytes from a byte-input stream.
    ReadBytes,
    /// Write a byte array to a byte-output stream.
    WriteBytes,
    /// Return the accumulated bytes of a byte-output stream.
    OutputBytes,
    /// Read a block of items from a reader.
    ReadBlock,
    /// Predicate: value is a byte-input stream.
    ByteInputP,
    /// Predicate: value is a byte-output stream.
    ByteOutputP,
    /// Seek a file reader to an absolute offset.
    SeekFile,
    /// Truncate a file writer to a length.
    TruncateFile,
    /// Return the byte position of a file reader.
    PositionFile,
    /// Predicate: value is a file-backed reader.
    FileReaderP,
    /// Predicate: value is a file-backed writer.
    FileWriterP,
    /// Create a symbolic link.
    CreateSymlink,
    /// Read a symbolic link's target.
    ReadLink,
    /// Predicate: path names a symbolic link.
    NativeSymlinkP,
    /// Predicate: path string is absolute (leading '/').
    PathAbsolute,
    /// Lexically normalize a path string.
    PathNormalize,
    /// Resolve a path to its canonical form (realpath).
    RealPath,
    /// Process working directory as a string.
    ProcessCwd,
    /// Snapshot of the process environment as a map.
    ProcessEnvironment,
    /// Install the SIGINT/SIGTERM stop-request handler (#647).
    ProcessStopHandler,
    /// Whether a stop signal or `http-server-stop` was received (#647).
    ProcessStopRequested,
    /// Run a child process to completion: `(argv [in dir env])` to
    /// `[exit out err]`, or the start-error text (#993).
    ProcessRun,
    /// The `[pid os-name os-arch]` of the running process (#993).
    ProcessInfo,
    /// Read a file as bytes.
    SlurpBytes,
    /// Write bytes to a file.
    SpitBytes,
    /// Parse one string at native runtime.
    ReadString,
    /// Read one form from a string reader, advancing its position.
    ReadFrom,
    /// `clojure.edn/read-string` with a tag callback of the tag symbol and the
    /// value (#752).
    ReadStringTagged,
    /// `clojure.edn/read` with a tag callback, advancing the reader (#752).
    ReadFromTagged,
    /// Predicate: a string reader has only whitespace left.
    ReaderEof,
    /// Open a file-backed writer.
    WriterOpen,
    /// Open a file-backed reader.
    ReaderOpen,
    /// Close a closeable stream.
    Close,
    /// Flush the current output stream.
    Flush,
    /// Create one directory.
    Mkdir,
    /// Create a directory hierarchy.
    Mkdirs,
    /// List directory entries.
    ListDir,
    /// Delete a file.
    DeleteFile,
    /// Rename a filesystem entry.
    Rename,
    /// Test whether a path names a directory.
    DirectoryP,
    /// Test whether a path names a regular file.
    FileP,
    /// File size in bytes.
    FileSize,
    /// File last-modified time in seconds.
    FileModified,
    /// Division (`/`): exact fixnum quotient when divisible, otherwise a double.
    Div,
    /// Test whether a value is a boxed float.
    FloatP,
    /// Coerce a number to a boxed double.
    DoubleOf,
    /// `unchecked-byte`: the immediate Byte of a number's low 8 bits (#461).
    UncheckedByte,
    /// Test whether a value is a string.
    StringP,
    /// `int?`: whether a value is a Long or Byte; `integer?` (compiled core)
    /// also accepts BigInts (#911).
    IntP,
    /// Test whether a value is a keyword.
    KeywordP,
    /// Test whether a value is a symbol.
    SymbolP,
    /// Test whether a value is a native seq (cons cell or empty list).
    SeqP,
    /// Internal string operation of the native `clojure.string` (issue #230).
    StringOp(StringOp),
    /// Runtime type query or counter (issue #290).
    Query(QueryOp),
    /// Mutable reference operation behind atoms, volatiles and delays (#280).
    Ref(RefOp),
    /// Mutable string builder behind `java.lang.StringBuilder` (#324).
    Builder(BuilderOp),
    /// Instances of registered host classes such as the Throwable family (#325).
    HostObject(HostObjectOp),
    /// Regular-expression engine entry points (ADR-0022, #371).
    Regex(RegexOp),
    /// User `print-method` support in the native printer (#391).
    PrintMethod(PrintOp),
    /// `(symbol x)` or `(symbol ns name)`: build a symbol.
    Symbol,
    /// `(keyword x)` or `(keyword ns name)`: build a keyword (issue #229).
    Keyword,
    /// `(name x)`: the name string of a keyword, symbol or string.
    Name,
    /// `(namespace x)`: the namespace string of a keyword or symbol, or nil.
    Namespace,
    /// Test whether a value is a vector.
    VectorP,
    /// Test whether a value is a map: an array, hash or sorted map or a record,
    /// which implements `IPersistentMap` (#1231).
    MapP,
    /// Test whether a value is a byte array.
    BytesP,
    /// Split a string on an ASCII separator char into a vector of strings.
    StrSplit,
    /// `__cljn-jvm`: one generic JVM-bridge operation (ADR-0024, #459):
    /// opcode fixnum, subject (class name string or receiver) and a payload
    /// vector. Emitted only by interop lowering under `--jvm-interop`.
    Jvm,
    /// Parse raw HTTP request bytes into a request map (ADR-0013 Gate 4).
    ParseHttpRequest,
    /// Serialize a response map into raw HTTP/1.1 response bytes (ADR-0013 Gate 4).
    SerializeHttpResponse,
    /// Open a loopback HTTP server on a port (ADR-0013 Gate 4).
    HttpServerOpen,
    /// The bound port of an HTTP server handle.
    HttpServerPort,
    /// Block for and parse one request from an HTTP server handle.
    HttpServerAccept,
    /// Serialize/write a response and close the current connection.
    HttpServerRespond,
    /// Close an HTTP server handle (idempotent).
    HttpServerClose,
    /// Request a graceful stop of the HTTP service loop.
    HttpServerStop,
}

/// Maps built-in dynamic Vars to the C runtime's stable IDs.
///
/// ABI: values must match `enum DynVarId` in `runtime/85_writers.c`.
pub(crate) fn dyn_var_id(name: &str) -> Option<i64> {
    match name {
        "*out*" => Some(0),
        "*err*" => Some(1),
        "*flush-on-newline*" => Some(2),
        "*in*" => Some(3),
        "*command-line-args*" => Some(4),
        "*print-namespace-maps*" => Some(5),
        _ => None,
    }
}

/// One fixed or variadic arity of a function.
#[derive(Debug, Clone)]
pub struct FnMethod {
    /// Fixed parameter names in source order.
    pub params: Vec<String>,
    /// Optional variadic rest parameter.
    pub rest: Option<String>,
    /// Analyzed method body.
    pub body: Ast,
    /// Optimizer-only facts; the analyzer initializes this conservatively.
    pub optimization: MethodOptimization,
}

/// Proven method facts consumed only by optional native optimization.
#[derive(Debug, Clone, Default)]
pub struct MethodOptimization {
    /// Parameters proven fixnums at every non-escaping direct call site.
    pub proven_fixnum_params: Vec<bool>,
    /// Whether every normal return from the method is a fixnum.
    pub proven_fixnum_return: bool,
    /// Whether the method may use the isolated raw-fixnum direct-call ABI.
    ///
    /// The optimizer sets this only when the target does not escape, every
    /// observed direct call has the same fixed arity and proven fixnum
    /// arguments, and every normal return is a fixnum.
    pub specialized_fixnum_abi: bool,
}

impl FnMethod {
    /// Returns the parameter slots occupied by this arity.
    pub fn nslots(&self) -> usize {
        self.params.len() + self.rest.is_some() as usize
    }
}

/// Top-level code-generation unit.
#[derive(Debug, Clone)]
pub struct Function {
    /// Linkage symbol, including generated lambda names.
    pub name: String,
    /// One or more arities; at most one is variadic and it has greatest arity.
    pub methods: Vec<FnMethod>,
    /// Maximum local slots over all arities, excluding the implicit `self`.
    pub local_count: u32,
    /// Whether the function reads captures through the implicit `self`.
    pub is_lambda: bool,
    /// Dispatch strategy; dispatch stubs have no method bodies.
    pub dispatch: Dispatch,
}

/// Runtime dispatch strategy for a top-level symbol.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Dispatch {
    /// Ordinary function with directly compiled methods.
    None,
    /// Protocol dispatch via `lookup(method_id, type_key(arg0))`.
    Protocol {
        /// Protocol method identifier shared with the implementations.
        mid: i64,
        /// JVM message prefix for a receiver without an implementation, up to
        /// the receiver's class name (#1057), for example
        /// `No implementation of method: :m of protocol: #'user/P found for class: `.
        missing: String,
    },
    /// Multimethod dispatch via a registered dispatch function and `:default`.
    Multi(i64),
}

/// The JVM's `IllegalArgumentException` message for protocol method `method`
/// of protocol `protocol` in namespace `ns`, up to the receiver's class name,
/// which the compiled core appends at run time (#1057).
pub(crate) fn missing_method_message(ns: &str, protocol: &str, method: &str) -> String {
    format!(
        "No implementation of method: :{method} of protocol: #'{ns}/{protocol} found for class: "
    )
}

/// Complete analyzer output consumed by native code generation.
#[derive(Debug, Clone)]
pub struct Program {
    /// Top-level definitions and generated lambda functions.
    pub functions: Vec<Function>,
    /// Initialization and top-level expressions, in source order.
    pub main_body: Vec<Ast>,
    /// Local slots required by the synthesized native entry point.
    pub main_local_count: u32,
    /// Number of top-level `def` globals; each owns a permanent GC root slot.
    pub global_count: u32,
}

/// Internal string operations behind the native `clojure.string` (issue #230).
///
/// Each is reachable only through its `__cljn-str-*` primitive name and maps to
/// one entry of `runtime/95_strings.c`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StringOp {
    /// `__cljn-str-index-of`: byte offset of a substring from an index, or nil.
    IndexOf,
    /// `__cljn-str-starts-with?`.
    StartsWith,
    /// `__cljn-str-ends-with?`.
    EndsWith,
    /// `__cljn-str-replace`: replace every occurrence of a string.
    Replace,
    /// `__cljn-str-upper`: ASCII upper case.
    Upper,
    /// `__cljn-str-lower`: ASCII lower case.
    Lower,
    /// `__cljn-str-trim`: trim ASCII whitespace by side flags (1 and 2).
    /// Flag 4 selects the Java String.trim rule instead (#844).
    Trim,
    /// `__cljn-str-sub`: substring between two byte offsets (issue #229).
    Sub,
    /// `__cljn-str-capitalize`: ASCII capitalization (issue #229).
    Capitalize,
    /// `__cljn-str-format-float`: `%f`/`%e` text of a double (issue #649).
    FormatFloat,
}

/// Operations on the runtime's mutable references (issue #280).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefOp {
    /// `__cljn-ref-new`: a fresh reference of a kind holding a value.
    New,
    /// `__cljn-ref-get`: the held value.
    Get,
    /// `__cljn-ref-put`: store a kind and a value.
    Put,
    /// `__cljn-ref-kind`: the kind, or -1 for a non-reference.
    Kind,
    /// `__cljn-ref-meta`: the metadata map of a reference, or nil (#903).
    Meta,
    /// `__cljn-ref-set-meta!`: store a reference's metadata map (#903).
    SetMeta,
    /// `__cljn-ref-watches`: the watch map of a reference, or nil (#1129).
    Watches,
    /// `__cljn-ref-set-watches!`: store a reference's watch map (#1129).
    SetWatches,
}

/// Operations on native string builders, `java.lang.StringBuilder` (#324).
///
/// Each is reachable only through its `__cljn-sb-*` primitive name, called by the
/// compiled core's host-interop functions, and maps to one entry of
/// `runtime/97_string_builder.c`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuilderOp {
    /// `__cljn-sb-new`: an empty builder with a logical capacity (fixnum >= 0).
    New,
    /// `__cljn-sb-append`: append a string's text; returns the builder.
    Append,
    /// `__cljn-sb-delete`: remove one UTF-16 unit and return the builder.
    Delete,
    /// `__cljn-sb-resize`: truncate or NUL-pad to the given UTF-16 length.
    Resize,
    /// `__cljn-sb-to-string`: a fresh string with the current content.
    ToString,
    /// `__cljn-sb-length`: the content length in UTF-16 units.
    Length,
    /// `__cljn-sb-capacity`: the JVM logical capacity.
    Capacity,
    /// `__cljn-sb?`: whether a value is a builder.
    BuilderP,
}

impl BuilderOp {
    /// The fixed number of arguments the operation takes.
    pub fn arity(self) -> usize {
        match self {
            BuilderOp::Append | BuilderOp::Delete | BuilderOp::Resize => 2,
            _ => 1,
        }
    }
}

/// Operations on instances of registered host classes without their own runtime
/// type: the Throwable family and `java.lang.StackTraceElement` (#325).
///
/// Each is reachable only through its `__cljn-host-object*` primitive name, called
/// by the compiled core, and maps to one entry of `runtime/98_host_objects.c`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostObjectOp {
    /// `__cljn-host-object`: a new instance of a class symbol with a vector of at
    /// most four slot values.
    New,
    /// `__cljn-host-object-class`: the class symbol of an instance, or nil.
    Class,
    /// `__cljn-host-object?`: whether a value is a host object; an inline
    /// type test that `reduce` runs on every call (#484).
    IsHost,
    /// `__cljn-host-object-slot`: one slot of an instance, by index.
    Slot,
    /// `__cljn-host-object-set!`: store a slot of a mutable instance such as an
    /// `AtomicLong` (#326); returns the stored value.
    Set,
}

/// The regular-expression engine of `runtime/99_regex_*.c` (ADR-0022, #371).
///
/// Each is reachable only through its `__cljn-regex-*` primitive name, called by
/// the compiled core, which builds `java.util.regex.Pattern` values on top.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegexOp {
    /// `__cljn-regex-compile`: the program bytes of a pattern string, or the
    /// Portuguese error message string when it is invalid or outside the dialect.
    Compile,
    /// `__cljn-regex-find`: the leftmost-first match of a program in a string from
    /// a byte offset, as nil or `[start end group0 group1 ...]` (byte offsets).
    Find,
    /// `__cljn-regex-matches`: a match of the whole string, in the same shape.
    Matches,
    /// `__cljn-regex-slice`: the substring between two byte cursors (#372).
    Slice,
    /// `__cljn-regex-next`: the byte cursor after the code point at a cursor, or
    /// nil at the end (#372).
    Next,
}

/// The native printer's link to the compiled-core `print-method` (#391).
///
/// Each is reachable only through its `__cljn-print-*` primitive name, called by
/// the compiled core when it defines `print-method`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrintOp {
    /// `__cljn-print-hook!`: installs the one-argument function that the printer
    /// calls for each record and host object, whose string result replaces the
    /// native form; returns nil.
    SetHook,
    /// `__cljn-print-native`: writes the native form of a value to a writer,
    /// without the hook for that value itself (its elements still use it);
    /// returns nil.
    Native,
}

impl PrintOp {
    /// The fixed number of arguments the operation takes.
    pub fn arity(self) -> usize {
        match self {
            PrintOp::SetHook => 1,
            PrintOp::Native => 2,
        }
    }
}

impl RegexOp {
    /// The fixed number of arguments the operation takes.
    pub fn arity(self) -> usize {
        match self {
            RegexOp::Compile => 1,
            RegexOp::Matches | RegexOp::Next => 2,
            RegexOp::Find | RegexOp::Slice => 3,
        }
    }
}

impl HostObjectOp {
    /// The fixed number of arguments the operation takes.
    pub fn arity(self) -> usize {
        match self {
            HostObjectOp::Class | HostObjectOp::IsHost => 1,
            HostObjectOp::New | HostObjectOp::Slot => 2,
            HostObjectOp::Set => 3,
        }
    }
}

impl RefOp {
    /// The fixed number of arguments the operation takes.
    pub fn arity(self) -> usize {
        match self {
            RefOp::Get | RefOp::Kind | RefOp::Meta | RefOp::Watches => 1,
            RefOp::New | RefOp::SetMeta | RefOp::SetWatches => 2,
            RefOp::Put => 3,
        }
    }
}

impl StringOp {
    /// The fixed number of arguments the operation takes.
    pub fn arity(self) -> usize {
        match self {
            StringOp::Upper | StringOp::Lower | StringOp::Capitalize => 1,
            StringOp::StartsWith | StringOp::EndsWith | StringOp::Trim => 2,
            StringOp::IndexOf | StringOp::Replace | StringOp::Sub | StringOp::FormatFloat => 3,
        }
    }
}

#[path = "ast/query_op.rs"]
mod query_op;
pub use query_op::QueryOp;
#[path = "ast/constructors.rs"]
mod constructors;

#[cfg(test)]
#[path = "../tests/unit/ast/mod.rs"]
mod tests;
