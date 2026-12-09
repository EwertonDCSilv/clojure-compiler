//! Reads UTF-8 Clojure source into spanned structural forms.
//!
//! [`read_all`] tokenizes one source buffer and returns [`SForm`] values whose
//! [`Span`] offsets refer to that exact buffer. The reader recognizes numeric,
//! string, character, symbol, keyword, collection, metadata, quote, dereference,
//! var-quote, discard, opaque regex literals, anonymous functions and syntax quote.
//! Syntax quote expands
//! constructor forms; user macros are not evaluated. Auto-keywords and quoted
//! names use an explicit namespace/alias context.
//! Symbolic tokens retain embedded quote, `#`, and `%`; numeric tokens stop at
//! every reader macro. A leading quote or `#` still invokes its reader macro.
//! [`read_all`] is structural; [`read_all_with_context`] fixes one immutable
//! snapshot, while [`read_source`] follows static top-level namespace declarations.
//!
//! Unsupported reader features fail with stable diagnostics rather than being
//! accepted approximately. These include reader conditionals, ratios
//! and arbitrary-precision numeric literals. Regex pattern validation is deferred.

use clojure_diagnostics::{Diagnostic, Diagnostics};
use clojure_span::{SourceId, Span, Spanned};
use clojure_syntax::{Form, Name, SForm};
use duplicates::DistinctEntries;

mod char_literal;
mod context;
mod duplicates;
mod integer_literal;
mod reader_eval;
mod regex;
mod source_context;
mod symbolic_value;
mod syntax_quote;

pub use context::{ReaderContext, Resolver};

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
    read_forms(src, text, ReaderContext::Structural, false)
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
    read_forms(src, text, context, false)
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
    read_forms(src, text, ReaderContext::Resolved(initial), true)
}

fn read_forms(
    src: SourceId,
    text: &str,
    context: ReaderContext<'_>,
    source_mode: bool,
) -> Result<Vec<SForm>, Diagnostics> {
    let mut r = Reader::new(src, text);
    if let ReaderContext::Resolved(resolver) = context {
        r.resolver = Some(resolver.clone());
    }
    let mut namespaces = std::collections::BTreeMap::new();
    if source_mode {
        if let Some(resolver) = &r.resolver {
            namespaces.insert(resolver.current_namespace().to_string(), resolver.clone());
        }
    }
    let mut forms = Vec::new();
    let mut diags = Diagnostics::new();
    loop {
        if let Err(d) = r.skip_trivia() {
            diags.push(d);
            break;
        }
        if r.at_eof() {
            break;
        }
        match r.read_form() {
            Ok(f) => {
                if source_mode {
                    if let Some(resolver) = source_context::after_form(
                        &f,
                        r.resolver.as_ref().expect("source resolver"),
                        &mut namespaces,
                    ) {
                        r.resolver = Some(resolver);
                    }
                }
                forms.push(f);
            }
            Err(d) => {
                diags.push(d);
                break; // Recovery is intentionally limited to the first error.
            }
        }
    }
    if diags.is_empty() {
        Ok(forms)
    } else {
        Err(diags)
    }
}

struct Reader<'a> {
    src: SourceId,
    /// `(byte offset, scalar value)` pairs preserve exact UTF-8 spans.
    chars: Vec<(u32, char)>,
    /// Source length in bytes, also used as the EOF offset.
    len: u32,
    pos: usize,
    text: &'a str,
    resolver: Option<Resolver>,
    gensyms: Option<std::collections::BTreeMap<String, Name>>,
    next_gensym: usize,
}

#[derive(Clone, Copy)]
enum TokenKind {
    Symbolic,
    Number,
}

impl<'a> Reader<'a> {
    fn new(src: SourceId, text: &'a str) -> Self {
        let chars: Vec<(u32, char)> = text.char_indices().map(|(i, c)| (i as u32, c)).collect();
        Reader {
            src,
            chars,
            len: text.len() as u32,
            pos: 0,
            text,
            resolver: None,
            gensyms: None,
            next_gensym: 0,
        }
    }

    fn at_eof(&self) -> bool {
        self.pos >= self.chars.len()
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).map(|&(_, c)| c)
    }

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

    fn bump(&mut self) -> Option<char> {
        let c = self.peek();
        if c.is_some() {
            self.pos += 1;
        }
        c
    }

    fn span_from(&self, start: u32) -> Span {
        Span::new(self.src, start, self.offset())
    }

    fn err(&self, code: &'static str, msg: impl Into<String>, span: Span) -> Diagnostic {
        Diagnostic::error(code, msg).with_span(span)
    }

    /// Skips whitespace, commas, comments, shebang lines, and `#_` forms.
    ///
    /// Discard is recursive because the ignored form is parsed with the normal
    /// reader, including nested discard macros.
    fn skip_trivia(&mut self) -> Result<(), Diagnostic> {
        loop {
            match self.peek() {
                Some(c) if c.is_whitespace() || c == ',' => {
                    self.bump();
                }
                Some(';') => {
                    while let Some(c) = self.peek() {
                        self.bump();
                        if c == '\n' {
                            break;
                        }
                    }
                }
                Some('#') if self.peek2() == Some('!') => {
                    // A shebang occupies the same trivia category as a comment.
                    while let Some(c) = self.peek() {
                        self.bump();
                        if c == '\n' {
                            break;
                        }
                    }
                }
                Some('#') if self.peek2() == Some('_') => {
                    // Parse the discarded form to preserve delimiter validation.
                    self.bump();
                    self.bump();
                    self.read_form()?;
                }
                _ => return Ok(()),
            }
        }
    }

    fn read_form(&mut self) -> Result<SForm, Diagnostic> {
        self.skip_trivia()?;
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
            '\'' => self.read_wrapper(start, "quote"),
            '@' => self.read_wrapper(start, "deref"),
            '^' => self.read_meta(start),
            '`' => self.read_syntax_quote(start),
            '~' => self.read_unquote(start),
            '#' => self.read_dispatch(start),
            _ => self.read_atom(start),
        }
    }

    /// Desugars `'form` to `(quote form)` and `@form` to `(deref form)`.
    fn read_wrapper(&mut self, start: u32, op: &str) -> Result<SForm, Diagnostic> {
        self.bump(); // Consume either quote or dereference.
        let inner = self.read_form()?;
        let span = self.span_from(start);
        let op_form = Spanned::new(Form::sym(op), Span::point(self.src, start));
        Ok(Spanned::new(Form::List(vec![op_form, inner]), span))
    }

    fn read_meta(&mut self, start: u32) -> Result<SForm, Diagnostic> {
        self.bump(); // ^
        let meta = self.read_form()?;
        // INVARIANT: malformed metadata fails even when unquote skips expansion.
        if self.gensyms.is_some()
            && !matches!(
                meta.node,
                Form::Symbol(_) | Form::Str(_) | Form::Keyword(_) | Form::Vector(_) | Form::Map(_)
            )
        {
            return Err(self.err("E0027", "metadata inválida em syntax-quote", meta.span));
        }
        let form = self.read_form()?;
        let span = self.span_from(start);
        if self.gensyms.is_some()
            && !matches!(
                form.node.strip_meta(),
                Form::Symbol(_) | Form::List(_) | Form::Vector(_) | Form::Map(_) | Form::Set(_)
            )
        {
            return Err(self.err(
                "E0027",
                "metadata de syntax-quote requer símbolo ou coleção",
                span,
            ));
        }
        Ok(Spanned::new(
            Form::Meta {
                meta: Box::new(meta),
                form: Box::new(form),
            },
            span,
        ))
    }

    fn read_dispatch(&mut self, start: u32) -> Result<SForm, Diagnostic> {
        self.bump(); // Consume '#'.
        match self.peek() {
            Some('{') => {
                let (items, span) = self.read_coll(start, '{', '}')?;
                self.reject_duplicates(DistinctEntries::SetElements, &items)?;
                Ok(Spanned::new(Form::Set(items), span))
            }
            Some('\'') => {
                // #'x desugars to (var x).
                self.bump();
                let inner = self.read_form()?;
                let span = self.span_from(start);
                let op = Spanned::new(Form::sym("var"), Span::point(self.src, start));
                Ok(Spanned::new(Form::List(vec![op, inner]), span))
            }
            Some('(') => self.read_anon_fn(start),
            Some('"') => self.read_regex(start),
            Some('?') => Err(self.err(
                "E0013",
                "reader conditional (#?) não é suportado no MVP inicial",
                self.span_from(start),
            )),
            Some('<') => Err(self.unreadable_form(start)),
            Some('=') => Err(self.reject_reader_eval(start)),
            Some('#') => self.read_symbolic_value(start),
            // Deprecated `#^meta form`, still read by Clojure 1.12.5 exactly like `^`.
            Some('^') => self.read_meta(start),
            other => {
                let msg = match other {
                    Some(c) => format!("macro de leitura desconhecida `#{c}`"),
                    None => "`#` seguido de fim de arquivo".to_string(),
                };
                Err(self.err("E0014", msg, self.span_from(start)))
            }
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
    /// a rest binding. Bare `%` is canonicalized to `%1`.
    fn read_anon_fn(&mut self, start: u32) -> Result<SForm, Diagnostic> {
        let (body_items, span) = self.read_coll(start, '(', ')')?;
        let body = Spanned::new(Form::List(body_items), span);

        // Infer the highest positional placeholder and rest usage first.
        let mut max_pos = 0u32;
        let mut has_rest = false;
        collect_pct(&body, &mut max_pos, &mut has_rest);

        // Canonicalize `%` only after parameter inference.
        let body = rewrite_pct(body);

        let mut params: Vec<SForm> = Vec::new();
        for i in 1..=max_pos {
            params.push(Spanned::new(
                Form::sym(&format!("%{i}")),
                Span::point(self.src, start),
            ));
        }
        if has_rest {
            params.push(Spanned::new(Form::sym("&"), Span::point(self.src, start)));
            params.push(Spanned::new(Form::sym("%&"), Span::point(self.src, start)));
        }
        let params = Spanned::new(Form::Vector(params), Span::point(self.src, start));
        let fnsym = Spanned::new(Form::sym("fn*"), Span::point(self.src, start));
        let full = self.span_from(start);
        Ok(Spanned::new(Form::List(vec![fnsym, params, body]), full))
    }

    fn read_coll(
        &mut self,
        start: u32,
        open: char,
        close: char,
    ) -> Result<(Vec<SForm>, Span), Diagnostic> {
        debug_assert_eq!(self.peek(), Some(open));
        self.bump(); // Consume the opening delimiter.
        let mut items = Vec::new();
        loop {
            self.skip_trivia()?;
            match self.peek() {
                None => {
                    return Err(self
                        .err(
                            "E0004",
                            format!("`{open}` sem `{close}` correspondente"),
                            self.span_from(start),
                        )
                        .with_help(format!("adicione `{close}`")));
                }
                Some(c) if c == close => {
                    self.bump();
                    return Ok((items, self.span_from(start)));
                }
                Some(c) if c == ')' || c == ']' || c == '}' => {
                    self.bump();
                    return Err(self.err(
                        "E0005",
                        format!("delimitador `{c}` não corresponde a `{open}`"),
                        self.span_from(start),
                    ));
                }
                _ => items.push(self.read_form()?),
            }
        }
    }

    fn read_map(&mut self, start: u32) -> Result<SForm, Diagnostic> {
        let (items, span) = self.read_coll(start, '{', '}')?;
        if items.len() % 2 != 0 {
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

    fn read_string(&mut self, start: u32) -> Result<SForm, Diagnostic> {
        self.bump(); // "
        let mut s = String::new();
        loop {
            match self.bump() {
                None => {
                    return Err(self.err(
                        "E0007",
                        "string sem aspas de fechamento",
                        self.span_from(start),
                    ))
                }
                Some('"') => break,
                Some('\\') => {
                    let esc_start = self.offset();
                    match self.bump() {
                        Some('n') => s.push('\n'),
                        Some('t') => s.push('\t'),
                        Some('r') => s.push('\r'),
                        Some('\\') => s.push('\\'),
                        Some('"') => s.push('"'),
                        Some('0') => s.push('\0'),
                        Some('u') => {
                            let mut code = 0u32;
                            for _ in 0..4 {
                                match self.peek().and_then(|c| c.to_digit(16)) {
                                    Some(d) => {
                                        code = code * 16 + d;
                                        self.bump();
                                    }
                                    None => {
                                        return Err(self.err(
                                            "E0008",
                                            "escape unicode inválido (esperado \\uXXXX)",
                                            self.span_from(esc_start),
                                        ))
                                    }
                                }
                            }
                            match char::from_u32(code) {
                                Some(c) => s.push(c),
                                None => {
                                    return Err(self.err(
                                        "E0008",
                                        format!("code point unicode inválido: {code:#x}"),
                                        self.span_from(esc_start),
                                    ))
                                }
                            }
                        }
                        Some(other) => {
                            return Err(self.err(
                                "E0009",
                                format!("sequência de escape desconhecida `\\{other}`"),
                                self.span_from(esc_start),
                            ))
                        }
                        None => {
                            return Err(self.err(
                                "E0007",
                                "string sem aspas de fechamento",
                                self.span_from(start),
                            ))
                        }
                    }
                }
                Some(c) => s.push(c),
            }
        }
        Ok(Spanned::new(Form::Str(s), self.span_from(start)))
    }

    fn read_char(&mut self, start: u32) -> Result<SForm, Diagnostic> {
        self.bump(); // '\'
                     // A character after the slash is mandatory.
        let first = match self.bump() {
            Some(c) => c,
            None => return Err(self.err("E0015", "`\\` sem caractere", self.span_from(start))),
        };
        // Alphabetic input may start a named character such as newline or uXXXX.
        if first.is_alphabetic() {
            let mut word = String::new();
            word.push(first);
            while let Some(c) = self.peek() {
                if c.is_alphanumeric() {
                    word.push(c);
                    self.bump();
                } else {
                    break;
                }
            }
            if word.chars().count() == 1 {
                return Ok(Spanned::new(Form::Char(first), self.span_from(start)));
            }
            let ch = match word.as_str() {
                "newline" => '\n',
                "tab" => '\t',
                "space" => ' ',
                "return" => '\r',
                "backspace" => '\u{8}',
                "formfeed" => '\u{c}',
                w if w.starts_with('u') && w.len() == 5 => {
                    match u32::from_str_radix(&w[1..], 16)
                        .ok()
                        .and_then(char::from_u32)
                    {
                        Some(c) => c,
                        None => {
                            return Err(self.err(
                                "E0016",
                                format!("char unicode inválido `\\{w}`"),
                                self.span_from(start),
                            ))
                        }
                    }
                }
                w if w.starts_with('o') => self.octal_char(w, start)?,
                w => {
                    return Err(self.err(
                        "E0016",
                        format!("nome de caractere desconhecido `\\{w}`"),
                        self.span_from(start),
                    ))
                }
            };
            Ok(Spanned::new(Form::Char(ch), self.span_from(start)))
        } else {
            Ok(Spanned::new(Form::Char(first), self.span_from(start)))
        }
    }

    fn read_keyword(&mut self, start: u32) -> Result<SForm, Diagnostic> {
        self.bump(); // ':'
        let auto = self.peek() == Some(':');
        if auto {
            self.bump();
        }
        let tok = self.read_token_str(TokenKind::Symbolic);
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
            parse_name(&tok)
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
        if tok.is_empty() {
            let c = self.peek().unwrap_or('?');
            self.bump();
            return Err(self.err("E0019", format!("caractere inesperado `{c}`"), span));
        }
        let form = self.classify_token(&tok, span, kind)?;
        Ok(Spanned::new(form, span))
    }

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
        Ok(Form::Symbol(parse_name(tok)))
    }

    fn parse_number(&self, tok: &str, span: Span) -> Result<Form, Diagnostic> {
        if tok.contains('/') {
            return Err(self
                .err(
                    "E0020",
                    format!("ratios não são suportados no MVP: `{tok}`"),
                    span,
                )
                .with_help("ver specs/LANGUAGE_SCOPE.md — Ratio é [FUTURO]"));
        }
        if let Some(value) = self.radix_integer(tok, span) {
            return value.map(Form::Int);
        }
        if tok.ends_with('N') || tok.ends_with('M') {
            return Err(self
                .err(
                    "E0021",
                    format!("BigInt/BigDecimal não suportados no MVP: `{tok}`"),
                    span,
                )
                .with_help("remova o sufixo N/M; ver specs/LANGUAGE_SCOPE.md"));
        }
        if let Ok(n) = tok.parse::<i64>() {
            return Ok(Form::Int(n));
        }
        if let Ok(x) = tok.parse::<f64>() {
            return Ok(Form::Float(x));
        }
        Err(self.err("E0022", format!("número inválido: `{tok}`"), span))
    }

    fn read_token_str(&mut self, kind: TokenKind) -> String {
        let mut s = String::new();
        while let Some(c) = self.peek() {
            if is_terminator(c, kind) {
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
        _ => c.is_whitespace(),
    }
}

/// Splits `namespace/name`; a slash at either edge remains part of the name.
fn parse_name(tok: &str) -> Name {
    if let Some(idx) = tok.find('/') {
        if idx > 0 && idx < tok.len() - 1 {
            return Name::qualified(&tok[..idx], &tok[idx + 1..]);
        }
    }
    Name::simple(tok)
}

/// Finds the highest `%N` and whether `%&` occurs in an anonymous function.
///
/// INVARIANT: metadata and every collection container are traversed, so
/// placeholder discovery and rewriting observe the same tree.
fn collect_pct(f: &SForm, max_pos: &mut u32, has_rest: &mut bool) {
    match &f.node {
        Form::Symbol(n) if n.ns.is_none() => {
            let s = &n.name;
            if s == "%" {
                *max_pos = (*max_pos).max(1);
            } else if s == "%&" {
                *has_rest = true;
            } else if let Some(rest) = s.strip_prefix('%') {
                if let Ok(n) = rest.parse::<u32>() {
                    *max_pos = (*max_pos).max(n);
                }
            }
        }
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

/// Recursively rewrites bare `%` to `%1`, preserving every source span.
fn rewrite_pct(f: SForm) -> SForm {
    let span = f.span;
    let node = match f.node {
        Form::Symbol(n) if n.ns.is_none() && n.name == "%" => Form::sym("%1"),
        Form::List(v) => Form::List(v.into_iter().map(rewrite_pct).collect()),
        Form::Vector(v) => Form::Vector(v.into_iter().map(rewrite_pct).collect()),
        Form::Set(v) => Form::Set(v.into_iter().map(rewrite_pct).collect()),
        Form::Map(pairs) => Form::Map(
            pairs
                .into_iter()
                .map(|(k, val)| (rewrite_pct(k), rewrite_pct(val)))
                .collect(),
        ),
        Form::Meta { meta, form } => Form::Meta {
            meta: Box::new(rewrite_pct(*meta)),
            form: Box::new(rewrite_pct(*form)),
        },
        other => other,
    };
    Spanned::new(node, span)
}

#[cfg(test)]
#[path = "../tests/unit/lib/mod.rs"]
mod tests;
