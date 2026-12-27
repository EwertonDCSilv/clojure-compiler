//! Reads UTF-8 Clojure source into spanned structural forms.
//!
//! [`read_all`] tokenizes one source buffer and returns [`SForm`] values whose
//! [`Span`] offsets refer to that exact buffer. The reader recognizes numeric,
//! string, character, symbol, keyword, collection, metadata, quote, dereference,
//! var-quote, discard, opaque regex literals, anonymous functions, syntax quote,
//! and the record constructor, `#uuid` and `#inst` tagged literals.
//! Syntax quote expands
//! constructor forms; user macros are not evaluated. Auto-keywords and quoted
//! names use an explicit namespace/alias context.
//! Symbolic tokens retain embedded quote, `#`, and `%`; numeric tokens stop at
//! every reader macro. A leading quote or `#` still invokes its reader macro.
//! [`read_all`] is structural; [`read_all_with_context`] fixes one immutable
//! snapshot, while [`read_source`] follows static top-level namespace declarations.
//! [`FormReader`] reads the same forms one at a time, with a distinct
//! end-of-input result and a cursor that never passes the form it returned.
//!
//! A form nested more than [`MAX_NESTING_DEPTH`] levels deep is E0046.
//! Custom tagged literals are E0034 unless the caller supplies
//! [`DataReaders`] through [`read_source_with`] or
//! [`FormReader::with_data_readers`].
//!
//! Unsupported reader features fail with stable diagnostics rather than being
//! accepted approximately. These include ratios and arbitrary-precision numeric
//! literals. Regex pattern validation is deferred.

use clojure_diagnostics::{Diagnostic, Diagnostics};
use clojure_span::{SourceId, Span, Spanned};
use clojure_syntax::{Form, Name, SForm};
use discard::DiscardedArgs;
use duplicates::DistinctEntries;
use prefix_form::PrefixForm;

mod anon_fn_args;
mod char_literal;
mod context;
mod data_readers;
mod decimal_literal;
mod discard;
mod duplicates;
mod form_reader;
mod inst_literal;
mod instant_calendar;
mod integer_literal;
mod metadata;
mod namespaced_map;
mod nesting;
mod prefix_form;
mod ratio_literal;
mod reader_conditional;
mod reader_eval;
mod record_literal;
mod regex;
mod source_context;
mod string_literal;
mod symbol_token;
mod symbolic_value;
mod syntax_quote;
mod tagged_literal;
mod trivia;
mod uuid_literal;

pub use context::{ReaderContext, Resolver};
pub use data_readers::DataReaders;
pub use form_reader::FormReader;
pub use nesting::MAX_NESTING_DEPTH;
pub use source_context::{top_level_aliases, top_level_requires};

/// Reads every top-level form from `text`.
///
/// `src` is copied into every returned span and must identify the same text in
/// the caller's source map. Commas, whitespace, comments, shebang lines, and
/// discarded forms are treated as trivia.
///
/// # Errors
///
/// Returns the first lexical or structural error as a [`Diagnostics`]
/// collection. Successfully read forms before that error are not returned.
/// Auto-keywords require explicit context and return E0023 in this structural API.
///
/// # Examples
///
/// ```
/// use clojure_reader::read_all;
/// use clojure_syntax::Form;
///
/// let forms = read_all(7, "(inc 1) :done").unwrap();
/// assert_eq!(forms.len(), 2);
/// assert!(matches!(forms[0].node, Form::List(_)));
/// assert_eq!(forms[0].span.source, 7);
/// ```
pub fn read_all(src: SourceId, text: &str) -> Result<Vec<SForm>, Diagnostics> {
    read_forms(FormReader::new(src, text))
}

/// Reads forms with a fixed explicit context, without applying `ns` declarations.
///
/// Ordinary symbols remain structural. Auto-keywords and syntax quote use the
/// supplied namespace, aliases and symbolic bindings. The caller's snapshot is
/// copied once for this read and never modified.
///
/// # Errors
///
/// Returns the first reader error, including E0023 for required missing context,
/// E0024 for an unknown alias or E0025 for a malformed auto-keyword.
pub fn read_all_with_context(
    src: SourceId,
    text: &str,
    context: ReaderContext<'_>,
) -> Result<Vec<SForm>, Diagnostics> {
    read_forms(FormReader::with_context(src, text, context))
}

/// Reads a source file using static namespace/alias declarations in source order.
///
/// Starts from `initial`, then snapshots top-level `(ns ...)` declarations and
/// their literal aliases, named refers and imports, plus top-level Var names.
/// Core exclusions/renames are applied to the optional identity profile. Revisiting
/// a namespace reuses bindings declared earlier in this source. No source is
/// evaluated and no dependency is loaded. Ordinary symbols remain structural.
///
/// # Errors
///
/// Returns the first structural or resolution error with byte spans, including
/// E0026 for a root splice and E0027 for invalid syntax-quote metadata.
pub fn read_source(
    src: SourceId,
    text: &str,
    initial: &Resolver,
) -> Result<Vec<SForm>, Diagnostics> {
    read_forms(FormReader::for_source(src, text, initial))
}

/// Reads a source file as [`read_source`] does, resolving custom tagged
/// literals through `readers` (#753).
///
/// # Errors
///
/// Returns the errors of [`read_source`], E0034 for a tag `readers` does not
/// know, and any diagnostic a data reader returns.
pub fn read_source_with(
    src: SourceId,
    text: &str,
    initial: &Resolver,
    readers: &mut dyn DataReaders,
) -> Result<Vec<SForm>, Diagnostics> {
    read_forms(FormReader::for_source(src, text, initial).with_data_readers(readers))
}

/// Reads every remaining form of `reader`, stopping at the first error.
fn read_forms(mut reader: FormReader<'_>) -> Result<Vec<SForm>, Diagnostics> {
    let mut forms = Vec::new();
    while let Some(form) = reader.read_one()? {
        forms.push(form);
    }
    Ok(forms)
}

/// Reader state over one source text: its characters with byte offsets, the
/// cursor, the namespace resolver used by syntax quote, the auto-gensym scope,
/// and the bookkeeping of anonymous functions and reader conditionals.
struct Reader<'a> {
    src: SourceId,
    /// `(byte offset, scalar value)` pairs preserve exact UTF-8 spans.
    chars: Vec<(u32, char)>,
    /// Source length in bytes, also used as the EOF offset.
    len: u32,
    pos: usize,
    text: &'a str,
    /// Whether to read EDN instead of Clojure source syntax.
    edn: bool,
    resolver: Option<Resolver>,
    gensyms: Option<std::collections::BTreeMap<String, Name>>,
    next_gensym: usize,
    /// Placeholders of forms discarded inside the `#(...)` being read, or
    /// `None` outside an anonymous function.
    discarded_args: Option<DiscardedArgs>,
    /// Forms produced by reader conditionals and not yet read, last first.
    pending: Vec<SForm>,
    /// Depth of unselected reader-conditional branches being read.
    suppressed: u32,
    /// Depth of collections and conditional lists being read; zero is the top level.
    coll_depth: u32,
    /// Level of the form being read, bounded by [`nesting::MAX_NESTING_DEPTH`];
    /// zero between top-level forms.
    nesting: u32,
    /// Resolver of custom tagged literals, if the caller supplied one (#753).
    data_readers: Option<&'a mut dyn DataReaders>,
}

/// Class of a token, which selects its terminator characters.
#[derive(Clone, Copy)]
enum TokenKind {
    Symbolic,
    Number,
}

impl<'a> Reader<'a> {
    /// A reader at the start of `text`, without a resolver.
    fn new(src: SourceId, text: &'a str) -> Self {
        let chars: Vec<(u32, char)> = text.char_indices().map(|(i, c)| (i as u32, c)).collect();
        Reader {
            src,
            chars,
            len: text.len() as u32,
            pos: 0,
            text,
            edn: false,
            resolver: None,
            gensyms: None,
            next_gensym: 0,
            discarded_args: None,
            pending: Vec::new(),
            suppressed: 0,
            coll_depth: 0,
            nesting: 0,
            data_readers: None,
        }
    }

    /// Whether every character was consumed.
    fn at_eof(&self) -> bool {
        self.pos >= self.chars.len()
    }

    /// The current character, not consumed.
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).map(|&(_, c)| c)
    }

    /// The character after the current one.
    fn peek2(&self) -> Option<char> {
        self.chars.get(self.pos + 1).map(|&(_, c)| c)
    }

    /// Returns the current byte offset, or the source length at EOF.
    fn offset(&self) -> u32 {
        self.chars
            .get(self.pos)
            .map(|&(o, _)| o)
            .unwrap_or(self.len)
    }

    /// Consumes and returns the current character.
    fn bump(&mut self) -> Option<char> {
        let c = self.peek();
        if c.is_some() {
            self.pos += 1;
        }
        c
    }

    /// Span from `start` to the cursor.
    fn span_from(&self, start: u32) -> Span {
        Span::new(self.src, start, self.offset())
    }

    /// Error diagnostic `code` at `span`.
    fn err(&self, code: &'static str, msg: impl Into<String>, span: Span) -> Diagnostic {
        Diagnostic::error(code, msg).with_span(span)
    }

    /// Skips whitespace, commas, comments, shebang lines, `#_` forms and
    /// reader conditionals, stopping early once a conditional queued forms.
    /// Each `#_` and `#?` takes a nesting level (#93).
    ///
    /// Discard is recursive because the ignored form is parsed with the normal
    /// reader, including nested discard macros.
    fn skip_trivia(&mut self) -> Result<(), Diagnostic> {
        while self.pending.is_empty() {
            match self.peek() {
                Some(c) if trivia::is_separator(c) => {
                    self.bump();
                }
                // A shebang occupies the same trivia category as a comment.
                Some(';') => self.skip_line_comment(),
                Some('#') if !self.edn && self.peek2() == Some('!') => self.skip_line_comment(),
                Some('#') if self.peek2() == Some('_') => self.nested(Self::skip_discarded_form)?,
                Some('#') if !self.edn && self.peek2() == Some('?') => {
                    self.nested(Self::read_conditional)?
                }
                _ => return Ok(()),
            }
        }
        Ok(())
    }

    /// Reads one form one nesting level down: a form more than
    /// [`nesting::MAX_NESTING_DEPTH`] levels deep is E0046 (#93).
    fn read_form(&mut self) -> Result<SForm, Diagnostic> {
        self.nested(Self::read_form_at_level)
    }

    /// Reads one form after trivia, or a form queued by a reader conditional, by
    /// its first character. End of input is E0002; a stray closing delimiter E0003.
    fn read_form_at_level(&mut self) -> Result<SForm, Diagnostic> {
        self.skip_trivia()?;
        if let Some(form) = self.pending.pop() {
            return Ok(form);
        }
        let start = self.offset();
        let c = match self.peek() {
            Some(c) => c,
            None => {
                return Err(self.err("E0002", "fim de arquivo inesperado", self.span_from(start)))
            }
        };

        match c {
            '(' => self
                .read_coll(start, '(', ')')
                .map(|(items, span)| Spanned::new(Form::List(items), span)),
            '[' => self
                .read_coll(start, '[', ']')
                .map(|(items, span)| Spanned::new(Form::Vector(items), span)),
            '{' => self.read_map(start),
            ')' | ']' | '}' => {
                self.bump();
                Err(self.err(
                    "E0003",
                    format!("delimitador inesperado `{c}`"),
                    self.span_from(start),
                ))
            }
            '"' => self.read_string(start),
            '\\' => self.read_char(start),
            ':' => self.read_keyword(start),
            '\'' if !self.edn => self.read_prefix_form(start, PrefixForm::Quote),
            '@' if !self.edn => self.read_prefix_form(start, PrefixForm::Deref),
            '^' => self.read_meta(start, "^"),
            '`' if !self.edn => self.read_syntax_quote(start),
            '~' if !self.edn => self.read_unquote(start),
            '#' => self.read_dispatch(start),
            _ => self.read_atom(start),
        }
    }

    /// Reads a `#` form: set, var quote, anonymous function, regex, symbolic value,
    /// metadata, namespaced map or tagged literal; `#<` and `#=` are rejected.
    fn read_dispatch(&mut self, start: u32) -> Result<SForm, Diagnostic> {
        self.bump(); // Consume '#'.
        if self.edn
            && self
                .peek()
                .is_some_and(|c| matches!(c, '\'' | '(' | '"' | '^' | '?'))
        {
            self.bump();
            return Err(self.err("E0019", "macro indisponível em EDN", self.span_from(start)));
        }
        match self.peek() {
            Some('{') => {
                let (items, span) = self.read_coll(start, '{', '}')?;
                self.reject_duplicates(DistinctEntries::SetElements, &items)?;
                Ok(Spanned::new(Form::Set(items), span))
            }
            Some('\'') => self.read_prefix_form(start, PrefixForm::VarQuote),
            Some('(') => self.read_anon_fn(start),
            Some('"') => self.read_regex(start),
            Some('<') => Err(self.unreadable_form(start)),
            Some('=') => Err(self.reject_reader_eval(start)),
            Some('#') => self.read_symbolic_value(start),
            // Deprecated `#^meta form`, still read by Clojure 1.12.5 exactly like `^`.
            Some('^') => self.read_meta(start, "#^"),
            Some(':') => self.read_namespaced_map(start),
            Some(_) => self.read_tagged(start),
            None => Err(self.missing_form("#", self.span_from(start))),
        }
    }

    /// Rejects the unreadable printed-object prefix `#<` with E0029.
    ///
    /// INVARIANT: only `#<` is consumed and spanned. The text after the prefix
    /// is a printed host object, not Clojure syntax, so it is never read.
    fn unreadable_form(&mut self, start: u32) -> Diagnostic {
        self.bump(); // Consume '<'.
        self.err(
            "E0029",
            "forma não legível `#<` não pode ser lida",
            self.span_from(start),
        )
        .with_help("objetos impressos com `#<...>` não têm representação legível")
    }

    /// Desugars `#(...)` to an `fn*` form with inferred `%N` parameters.
    ///
    /// The highest positional placeholder determines fixed arity; `%&` appends
    /// a rest binding. Bare `%` is canonicalized to `%1`. Placeholders of
    /// forms discarded with `#_` in the body also count, as in Clojure. Inside
    /// a syntax-quote template the names end in `#`, so the template turns them
    /// into auto-gensyms, as the JVM `pN__M#` parameters (#961).
    fn read_anon_fn(&mut self, start: u32) -> Result<SForm, Diagnostic> {
        if self.in_anon_fn() {
            return Err(self.nested_anon_fn(start));
        }
        let enclosing = self.discarded_args.replace(DiscardedArgs::default());
        let read = self.read_coll(start, '(', ')');
        let discarded = std::mem::replace(&mut self.discarded_args, enclosing).unwrap_or_default();
        let (body_items, span) = read?;
        // The body is the parenthesized list after `#`, a one-byte dispatch.
        let body = Spanned::new(
            Form::List(body_items),
            Span::new(self.src, start + 1, span.end),
        );

        // Infer the highest positional placeholder and rest usage first.
        let mut max_pos = discarded.max_pos;
        let mut has_rest = discarded.has_rest;
        collect_pct(&body, &mut max_pos, &mut has_rest);

        // Canonicalize `%` only after parameter inference.
        let suffix = if self.gensyms.is_some() { "#" } else { "" };
        let body = rewrite_pct(body, suffix);

        let mut params: Vec<SForm> = Vec::new();
        for i in 1..=max_pos {
            params.push(Spanned::new(
                Form::sym(&format!("%{i}{suffix}")),
                Span::point(self.src, start),
            ));
        }
        if has_rest {
            params.push(Spanned::new(Form::sym("&"), Span::point(self.src, start)));
            params.push(Spanned::new(
                Form::sym(&format!("%&{suffix}")),
                Span::point(self.src, start),
            ));
        }
        let params = Spanned::new(Form::Vector(params), Span::point(self.src, start));
        let fnsym = Spanned::new(Form::sym("fn*"), Span::point(self.src, start));
        let full = self.span_from(start);
        Ok(Spanned::new(Form::List(vec![fnsym, params, body]), full))
    }

    /// Reads the forms of a collection whose opener, `open` or the dispatch
    /// `#open` that starts at `start`, is next, through its `close`.
    ///
    /// Nothing after `close` is read. E0004 spans the collection to the end
    /// of the source; E0005 spans it through the wrong closing delimiter.
    /// Both quote the complete opener, so `#{1` names `#{`.
    fn read_coll(
        &mut self,
        start: u32,
        open: char,
        close: char,
    ) -> Result<(Vec<SForm>, Span), Diagnostic> {
        debug_assert_eq!(self.peek(), Some(open));
        let text = self.text;
        let open = &text[start as usize..=self.offset() as usize];
        self.bump(); // Consume the opening delimiter.
        self.coll_depth += 1;
        let items = self.read_coll_items(start, open, close);
        self.coll_depth -= 1;
        Ok((items?, self.span_from(start)))
    }

    /// Reads forms through `close`, after the opener `open` that starts at `start`.
    fn read_coll_items(
        &mut self,
        start: u32,
        open: &str,
        close: char,
    ) -> Result<Vec<SForm>, Diagnostic> {
        let mut items = Vec::new();
        while !self.at_coll_end(start, open, close)? {
            items.push(self.read_form()?);
        }
        Ok(items)
    }

    /// Skips trivia and reports whether `close` ends the collection opened by
    /// `open` at `start`, consuming it; forms queued by a conditional come first.
    ///
    /// # Errors
    ///
    /// E0004 at the end of the source and E0005 for another closing delimiter,
    /// both spanning from `start`.
    fn at_coll_end(&mut self, start: u32, open: &str, close: char) -> Result<bool, Diagnostic> {
        self.skip_trivia()?;
        if !self.pending.is_empty() {
            return Ok(false);
        }
        match self.peek() {
            None => Err(self
                .err(
                    "E0004",
                    format!("`{open}` sem `{close}` correspondente"),
                    self.span_from(start),
                )
                .with_help(format!("adicione `{close}`"))),
            Some(c) if c == close => {
                self.bump();
                Ok(true)
            }
            Some(c @ (')' | ']' | '}')) => {
                self.bump();
                Err(self.err(
                    "E0005",
                    format!("delimitador `{c}` não corresponde a `{open}`"),
                    self.span_from(start),
                ))
            }
            Some(_) => Ok(false),
        }
    }

    /// Reads a map literal; see `map_from_items`.
    fn read_map(&mut self, start: u32) -> Result<SForm, Diagnostic> {
        let (items, span) = self.read_coll(start, '{', '}')?;
        self.map_from_items(items, span)
    }

    /// Pairs the forms `items` of a map literal spanning `span`: E0006 for an
    /// odd count, then the duplicate-key diagnostic.
    fn map_from_items(&self, items: Vec<SForm>, span: Span) -> Result<SForm, Diagnostic> {
        if !items.len().is_multiple_of(2) {
            return Err(self
                .err("E0006", "mapa com número ímpar de formas", span)
                .with_help("mapas exigem pares chave/valor"));
        }
        self.reject_duplicates(DistinctEntries::MapKeys, items.iter().step_by(2))?;
        let pairs = items
            .chunks_exact(2)
            .map(|c| (c[0].clone(), c[1].clone()))
            .collect();
        Ok(Spanned::new(Form::Map(pairs), span))
    }

    /// Reads a keyword; `::name` and `::alias/name` resolve through the namespace
    /// context. An empty keyword is E0018.
    fn read_keyword(&mut self, start: u32) -> Result<SForm, Diagnostic> {
        self.bump(); // ':'
        let auto = self.peek() == Some(':');
        if auto {
            self.bump();
        }
        let tok = self.read_token_str(TokenKind::Symbolic);
        if self.edn && (auto || tok.contains(['@', '~', '`'])) {
            return Err(self.invalid_token(&tok, self.span_from(start)));
        }
        if tok.is_empty() {
            return Err(self.err("E0018", "keyword vazia", self.span_from(start)));
        }
        let name = if auto {
            let span = self.span_from(start);
            if !valid_auto_keyword(&tok) {
                return Err(self.err(
                    "E0025",
                    format!("keyword auto-resolvida inválida `::{tok}`"),
                    span,
                ));
            }
            let (alias, name) = tok
                .split_once('/')
                .map_or((None, tok.as_str()), |(a, n)| (Some(a), n));
            let context = self
                .resolver
                .as_ref()
                .map_or(ReaderContext::Structural, ReaderContext::Resolved);
            Name::qualified(context.resolve_namespace(alias, span)?, name)
        } else {
            symbol_token::keyword_name(&tok)
                .ok_or_else(|| self.invalid_token(&format!(":{tok}"), self.span_from(start)))?
        };
        Ok(Spanned::new(Form::Keyword(name), self.span_from(start)))
    }

    /// Reads a numeric literal, scalar literal, or symbol.
    fn read_atom(&mut self, start: u32) -> Result<SForm, Diagnostic> {
        let kind = if self.peek().is_some_and(|c| {
            c.is_ascii_digit()
                || (matches!(c, '+' | '-') && self.peek2().is_some_and(|c| c.is_ascii_digit()))
        }) {
            TokenKind::Number
        } else {
            TokenKind::Symbolic
        };
        let tok = self.read_token_str(kind);
        let span = self.span_from(start);
        if self.edn && tok.contains(['@', '~', '`']) {
            return Err(self.invalid_token(&tok, span));
        }
        if tok.is_empty() {
            let c = self.peek().unwrap_or('?');
            self.bump();
            return Err(self.err("E0019", format!("caractere inesperado `{c}`"), span));
        }
        let form = self.classify_token(&tok, span, kind)?;
        Ok(Spanned::new(form, span))
    }

    /// Classifies a token as nil, a boolean, a number or a symbol; an invalid `%`
    /// placeholder or symbol token is an error.
    fn classify_token(&self, tok: &str, span: Span, kind: TokenKind) -> Result<Form, Diagnostic> {
        match tok {
            "nil" => return Ok(Form::Nil),
            "true" => return Ok(Form::Bool(true)),
            "false" => return Ok(Form::Bool(false)),
            "/" => return Ok(Form::Symbol(Name::simple("/"))),
            _ => {}
        }

        if matches!(kind, TokenKind::Number) {
            return self.parse_number(tok, span);
        }
        if self.in_anon_fn() && tok.starts_with('%') && anon_fn_args::placeholder(tok).is_none() {
            return Err(self.invalid_placeholder(tok, span));
        }
        symbol_token::symbol_name(tok)
            .map(Form::Symbol)
            .ok_or_else(|| self.invalid_token(tok, span))
    }

    /// Builds E0036 for the symbolic token `token` at `span`, which is neither a
    /// symbol nor a keyword in Clojure 1.12.5.
    fn invalid_token(&self, token: &str, span: Span) -> Diagnostic {
        self.err("E0036", format!("token inválido `{token}`"), span)
            .with_help("símbolos e keywords não terminam em `/` ou `:`, não começam com `/` e não contêm `::`")
    }

    /// Parses radix and decimal integers, BigInts (#14), ratios (#16),
    /// BigDecimals (#15) and floats. A zero ratio denominator (E0020) and other
    /// tokens (E0022) are errors.
    fn parse_number(&self, tok: &str, span: Span) -> Result<Form, Diagnostic> {
        if tok.contains('/') {
            return self.ratio_literal(tok, span);
        }
        if let Some(value) = self.radix_integer(tok, span) {
            return value.map(|value| integer_literal::integer_form(value, span));
        }
        if let Some(value) = integer_literal::decimal_integer(tok) {
            return Ok(integer_literal::integer_form(value, span));
        }
        if let Some(form) = decimal_literal::bigdecimal_form(tok, span) {
            return Ok(form);
        }
        if let Some(error) = self.arbitrary_precision_suffix(tok, span) {
            return Err(error);
        }
        if decimal_literal::is_float_literal(tok) {
            if let Ok(x) = tok.parse::<f64>() {
                return Ok(Form::Float(x));
            }
        }
        Err(self.err("E0022", format!("número inválido: `{tok}`"), span))
    }

    /// Consumes characters up to a terminator of `kind`.
    fn read_token_str(&mut self, kind: TokenKind) -> String {
        let mut s = String::new();
        while let Some(c) = self.peek() {
            if is_terminator(c, kind) && !(self.edn && matches!(c, '\'' | '@' | '~' | '`')) {
                break;
            }
            s.push(c);
            self.bump();
        }
        s
    }
}

/// Checks the auto-keyword branch of LispReader's token grammar before resolution.
fn valid_auto_keyword(token: &str) -> bool {
    if token.starts_with(':') || token.ends_with(':') || token.contains("::") {
        return false;
    }
    if let Some(mut slash) = token.rfind('/') {
        if token.ends_with("//") {
            slash -= 1; // The final name may be the division symbol `/`.
        }
        let prefix = &token[..slash];
        let last_name = &token[slash + 1..];
        return !prefix.is_empty()
            && !prefix.ends_with(':')
            && last_name
                .chars()
                .next()
                .is_some_and(|c| !c.is_ascii_digit());
    }
    true
}

/// Numeric tokens stop at every macro; symbolic tokens retain quote, # and %.
fn is_terminator(c: char, kind: TokenKind) -> bool {
    match c {
        '\'' | '#' | '%' => matches!(kind, TokenKind::Number),
        ',' | '(' | ')' | '[' | ']' | '{' | '}' | '"' | ';' | '@' | '^' | '`' | '~' | '\\' => true,
        _ => trivia::is_whitespace(c),
    }
}

/// Finds the highest `%N` and whether `%&` occurs in an anonymous function.
///
/// INVARIANT: metadata and every collection container are traversed, so
/// placeholder discovery and rewriting observe the same tree.
fn collect_pct(f: &SForm, max_pos: &mut u32, has_rest: &mut bool) {
    match &f.node {
        Form::Symbol(n) if n.ns.is_none() => match anon_fn_args::placeholder(&n.name) {
            Some(anon_fn_args::Placeholder::Positional(index)) => *max_pos = (*max_pos).max(index),
            Some(anon_fn_args::Placeholder::Rest) => *has_rest = true,
            None => {}
        },
        Form::List(v) | Form::Vector(v) | Form::Set(v) => {
            for it in v {
                collect_pct(it, max_pos, has_rest);
            }
        }
        Form::Map(pairs) => {
            for (k, val) in pairs {
                collect_pct(k, max_pos, has_rest);
                collect_pct(val, max_pos, has_rest);
            }
        }
        Form::Meta { meta, form } => {
            collect_pct(meta, max_pos, has_rest);
            collect_pct(form, max_pos, has_rest);
        }
        _ => {}
    }
}

/// Recursively rewrites each placeholder to its canonical name (`%` to `%1`)
/// followed by `suffix`, preserving every source span.
fn rewrite_pct(f: SForm, suffix: &str) -> SForm {
    let span = f.span;
    let each = |v: Vec<SForm>| v.into_iter().map(|it| rewrite_pct(it, suffix)).collect();
    let node = match f.node {
        Form::Symbol(n) if n.ns.is_none() => match anon_fn_args::placeholder(&n.name) {
            Some(p) => Form::sym(&format!("{}{suffix}", p.canonical_name())),
            None => Form::Symbol(n),
        },
        Form::List(v) => Form::List(each(v)),
        Form::Vector(v) => Form::Vector(each(v)),
        Form::Set(v) => Form::Set(each(v)),
        Form::Map(pairs) => Form::Map(
            pairs
                .into_iter()
                .map(|(k, val)| (rewrite_pct(k, suffix), rewrite_pct(val, suffix)))
                .collect(),
        ),
        Form::Meta { meta, form } => Form::Meta {
            meta: Box::new(rewrite_pct(*meta, suffix)),
            form: Box::new(rewrite_pct(*form, suffix)),
        },
        other => other,
    };
    Spanned::new(node, span)
}

#[cfg(test)]
#[path = "../tests/unit/lib/mod.rs"]
mod tests;

#[cfg(test)]
#[path = "../tests/unit/span_contract/mod.rs"]
mod span_contract;
