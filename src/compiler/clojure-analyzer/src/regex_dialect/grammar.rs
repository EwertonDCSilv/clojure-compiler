//! The recursive-descent grammar of [`Recognizer`], one method per `rxp_*`
//! function of `clojure-codegen/runtime/99_regex_syntax.c` and
//! `99_regex_parse.c`.
//!
//! INVARIANT: each failure is raised at the same byte position, with the same
//! class and message, as its C counterpart; error positions become the UTF-16
//! index of the message, so a moved `pos` is a visible divergence.

use super::{Atom, Failure, Parse, Recognizer, RegexErrorKind, Shape, COMMENTS, MAX_REPEAT};
use RegexErrorKind::{Dialect, Invalid};

/// A parsed escape (`RxEscape`).
enum Escape {
    Char(u32),
    Class,
    Assert,
    Quote,
}

/// What follows `(?` (`rxp_group_prefix`).
enum Prefix {
    NonCapturing,
    FlagsOnly,
}

/// A decimal repetition bound (`rxp_bound`).
enum Bound {
    Missing,
    Value(u64),
    TooLarge,
}

/// Whether `c` is one of Java's line terminators.
fn line_terminator(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}')
}

/// The code point of a control escape letter (`rx_control_escape`).
fn control_escape(c: char) -> Option<u32> {
    match c {
        't' => Some(0x09),
        'n' => Some(0x0A),
        'r' => Some(0x0D),
        'f' => Some(0x0C),
        'a' => Some(0x07),
        'e' => Some(0x1B),
        _ => None,
    }
}

impl Recognizer<'_> {
    /// Fails at the current position.
    fn fail<T>(&self, kind: RegexErrorKind, message: &'static str) -> Parse<T> {
        Err(Failure {
            kind,
            message,
            pos: self.pos,
        })
    }

    /// Byte at offset `at`, if any.
    fn byte_at(&self, at: usize) -> Option<u8> {
        self.src.as_bytes().get(at).copied()
    }

    /// Whether the whole pattern was consumed.
    fn at_end(&self) -> bool {
        self.pos >= self.src.len()
    }

    /// Consumes and returns the code point at `pos`.
    fn bump_char(&mut self) -> Option<char> {
        let c = self.src[self.pos..].chars().next()?;
        self.pos += c.len_utf8();
        Some(c)
    }

    /// In comments mode, skips whitespace and `#` comments (`rxp_skip_comments`).
    fn skip_comments(&mut self) {
        if self.flags & COMMENTS == 0 {
            return;
        }
        while let Some(c) = self.byte_at(self.pos) {
            match c {
                b'#' => self.skip_comment_line(),
                b' ' | b'\t' | b'\n' | b'\r' | 0x0C | 0x0B => self.pos += 1,
                _ => return,
            }
        }
    }

    /// Skips a `#` comment up to, not including, the next line terminator.
    fn skip_comment_line(&mut self) {
        while let Some(c) = self.src[self.pos..].chars().next() {
            if line_terminator(c) {
                return;
            }
            self.pos += c.len_utf8();
        }
    }

    /// The next significant byte, skipping comments (`rxp_peek`).
    fn peek(&mut self) -> Option<u8> {
        self.skip_comments();
        self.byte_at(self.pos)
    }

    /// `digits` hexadecimal digits (`rxp_hex`).
    fn hex(&mut self, digits: usize) -> Option<u32> {
        let mut value = 0;
        for _ in 0..digits {
            let digit = char::from(self.byte_at(self.pos)?).to_digit(16)?;
            value = value * 16 + digit;
            self.pos += 1;
        }
        Some(value)
    }

    /// `\x{h...}` after `x` (`rxp_hex_braced`).
    fn hex_braced(&mut self) -> Option<u32> {
        self.pos += 1;
        let start = self.pos;
        let mut value: u32 = 0;
        while value <= 0x10FFFF {
            let Some(digit) = self
                .byte_at(self.pos)
                .and_then(|c| char::from(c).to_digit(16))
            else {
                break;
            };
            value = value * 16 + digit;
            self.pos += 1;
        }
        if self.pos == start || self.byte_at(self.pos) != Some(b'}') || value > 0x10FFFF {
            return None;
        }
        self.pos += 1;
        Some(value)
    }

    /// `\0ooo` after `0`: up to three octal digits, at most 0377 (`rxp_octal`).
    fn octal(&mut self) -> Option<u32> {
        let mut value = 0;
        let mut count = 0;
        while count < 3 {
            let Some(digit) = self
                .byte_at(self.pos)
                .and_then(|c| char::from(c).to_digit(8))
            else {
                break;
            };
            if value * 8 + digit > 0o377 {
                break;
            }
            value = value * 8 + digit;
            self.pos += 1;
            count += 1;
        }
        (count > 0).then_some(value)
    }

    /// A numeric escape after `x`, `u` or `0` (`rxp_numeric_escape`).
    fn numeric_escape(&mut self, c: char) -> Parse<Escape> {
        let value = match c {
            'x' if self.byte_at(self.pos) == Some(b'{') => self.hex_braced(),
            'x' => self.hex(2),
            'u' => self.hex(4),
            _ => self.octal(),
        };
        match value {
            Some(cp) => Ok(Escape::Char(cp)),
            None => self.fail(Invalid, "escape numérico inválido"),
        }
    }

    /// An ASCII letter escape that is not control, numeric or shorthand
    /// (`rxp_letter_escape`).
    fn letter_escape(&self, c: char, in_class: bool) -> Parse<Escape> {
        if "bBAzZ".contains(c) && !in_class {
            return Ok(Escape::Assert);
        }
        if c == 'Q' {
            if in_class {
                return self.fail(Dialect, "\\Q dentro de classe");
            }
            return Ok(Escape::Quote);
        }
        if "cGhHvVRXpPkN".contains(c) {
            return self.fail(Dialect, "escape fora do dialeto");
        }
        self.fail(Invalid, "escape desconhecido")
    }

    /// The escape after a backslash (`rxp_escape`).
    fn escape(&mut self, in_class: bool) -> Parse<Escape> {
        let Some(c) = self.bump_char() else {
            return self.fail(Invalid, "barra invertida no fim do padrão");
        };
        if let Some(cp) = control_escape(c) {
            return Ok(Escape::Char(cp));
        }
        match c {
            'x' | 'u' | '0' => self.numeric_escape(c),
            'd' | 'D' | 'w' | 'W' | 's' | 'S' => Ok(Escape::Class),
            '1'..='9' => self.fail(Dialect, "referência a grupo"),
            _ if c.is_ascii_alphabetic() => self.letter_escape(c, in_class),
            _ => Ok(Escape::Char(u32::from(c))),
        }
    }

    /// One class endpoint: a code point, or None for a shorthand
    /// (`rxp_class_endpoint`).
    fn class_endpoint(&mut self) -> Parse<Option<u32>> {
        if self.byte_at(self.pos) != Some(b'\\') {
            return Ok(self.bump_char().map(u32::from));
        }
        self.pos += 1;
        match self.escape(true)? {
            Escape::Char(cp) => Ok(Some(cp)),
            _ => Ok(None),
        }
    }

    /// One class item: an endpoint, a shorthand or a range (`rxp_class_item`).
    fn class_item(&mut self) -> Parse<()> {
        let Some(lo) = self.class_endpoint()? else {
            return Ok(());
        };
        let dash = self.peek() == Some(b'-');
        if !dash || matches!(self.byte_at(self.pos + 1), None | Some(b']')) {
            return Ok(());
        }
        self.pos += 1;
        self.skip_comments();
        if self.at_end() {
            return self.fail(Invalid, "intervalo de caracteres inválido");
        }
        match self.class_endpoint()? {
            Some(hi) if hi >= lo => Ok(()),
            _ => self.fail(Invalid, "intervalo de caracteres inválido"),
        }
    }

    /// A class after `[`; a leading `]` is literal (`rxp_class`).
    fn class(&mut self) -> Parse<Shape> {
        if self.byte_at(self.pos) == Some(b'^') {
            self.pos += 1;
        }
        let mut first_item = true;
        loop {
            let Some(c) = self.peek() else {
                return self.fail(Invalid, "classe de caracteres não fechada");
            };
            if c == b']' && !first_item {
                self.pos += 1;
                return Ok(Shape::LEAF);
            }
            if c == b'[' || (c == b'&' && self.byte_at(self.pos + 1) == Some(b'&')) {
                return self.fail(Dialect, "união ou interseção de classes");
            }
            self.class_item()?;
            first_item = false;
        }
    }

    /// `\Q...\E` after `Q`: the count of quoted code points (`rxp_quote`).
    fn quote(&mut self) -> Atom {
        let mut count = 0;
        while !self.at_end() {
            if self.src[self.pos..].starts_with("\\E") {
                self.pos += 2;
                break;
            }
            self.bump_char();
            count += 1;
        }
        Atom::Quote(count)
    }

    /// An escape outside a class (`rxp_escape_atom`).
    fn escape_atom(&mut self) -> Parse<Atom> {
        Ok(match self.escape(false)? {
            Escape::Quote => self.quote(),
            Escape::Assert => Atom::Plain(Shape::ASSERT),
            Escape::Char(_) | Escape::Class => Atom::Plain(Shape::LEAF),
        })
    }

    /// Inline flags after `(?` up to `)` (true) or `:` (false) (`rxp_flags`).
    fn flags(&mut self) -> Parse<bool> {
        let mut on = true;
        while let Some(c) = self.byte_at(self.pos) {
            self.pos += 1;
            match c {
                b')' | b':' => return Ok(c == b')'),
                b'-' if on => on = false,
                b'x' if on => self.flags |= COMMENTS,
                b'x' => self.flags &= !COMMENTS,
                b'i' | b's' | b'm' => {}
                b'u' | b'd' | b'U' => return self.fail(Dialect, "modificador fora do dialeto"),
                _ => return self.fail(Invalid, "modificador desconhecido"),
            }
        }
        self.fail(Invalid, "modificador desconhecido")
    }

    /// What follows `(?` (`rxp_group_prefix`).
    fn group_prefix(&mut self) -> Parse<Prefix> {
        match self.byte_at(self.pos) {
            Some(b':') => {
                self.pos += 1;
                Ok(Prefix::NonCapturing)
            }
            Some(b'=' | b'!' | b'<' | b'>') => {
                self.fail(Dialect, "lookaround, grupo nomeado ou atômico")
            }
            _ if self.flags()? => Ok(Prefix::FlagsOnly),
            _ => Ok(Prefix::NonCapturing),
        }
    }

    /// A group after `(`; flags set inside it end with it (`rxp_group`).
    fn group(&mut self) -> Parse<Shape> {
        let saved = self.flags;
        let mut capturing = true;
        if self.byte_at(self.pos) == Some(b'?') {
            self.pos += 1;
            if let Prefix::FlagsOnly = self.group_prefix()? {
                return Ok(Shape::EMPTY);
            }
            capturing = false;
        }
        let body = self.alt()?;
        if self.peek() != Some(b')') {
            return self.fail(Invalid, "grupo não fechado");
        }
        self.pos += 1;
        self.flags = saved;
        Ok(if capturing { body.group() } else { body })
    }

    /// One atom (`rxp_atom`).
    fn atom(&mut self) -> Parse<Atom> {
        let c = self.peek();
        match c {
            Some(b'*' | b'+' | b'?') => return self.fail(Invalid, "metacaractere solto"),
            Some(b'{') => return self.fail(Dialect, "repetição sem átomo"),
            Some(b'(' | b'[' | b'.' | b'^' | b'$' | b'\\') => self.pos += 1,
            _ => {}
        }
        Ok(match c {
            Some(b'(') => Atom::Plain(self.group()?),
            Some(b'[') => Atom::Plain(self.class()?),
            Some(b'^' | b'$') => Atom::Plain(Shape::ASSERT),
            Some(b'\\') => self.escape_atom()?,
            Some(_) => {
                if c != Some(b'.') {
                    self.bump_char();
                }
                Atom::Plain(Shape::LEAF)
            }
            None => Atom::Plain(Shape::EMPTY),
        })
    }

    /// A decimal bound (`rxp_bound`).
    fn bound(&mut self) -> Bound {
        let mut value = None;
        while let Some(digit) = self
            .byte_at(self.pos)
            .and_then(|c| char::from(c).to_digit(10))
        {
            self.pos += 1;
            let next = value.unwrap_or(0) * 10 + u64::from(digit);
            if next > MAX_REPEAT {
                return Bound::TooLarge;
            }
            value = Some(next);
        }
        value.map_or(Bound::Missing, Bound::Value)
    }

    /// `{n}`, `{n,}` or `{n,m}` after `{` (`rxp_bounds`); None is unbounded.
    fn bounds(&mut self) -> Parse<(u64, Option<u64>)> {
        let min = self.bound();
        let max = match min {
            Bound::Value(_) if self.byte_at(self.pos) == Some(b',') => {
                self.pos += 1;
                self.bound()
            }
            Bound::Value(n) => Bound::Value(n),
            _ => Bound::Missing,
        };
        if matches!(min, Bound::TooLarge) || matches!(max, Bound::TooLarge) {
            return self.fail(Invalid, "limite de repetição acima de 1000");
        }
        let (Bound::Value(min), Some(b'}')) = (min, self.byte_at(self.pos)) else {
            return self.fail(Invalid, "repetição inválida");
        };
        self.pos += 1;
        match max {
            Bound::Value(max) if max < min => self.fail(Invalid, "intervalo de repetição inválido"),
            Bound::Value(max) => Ok((min, Some(max))),
            _ => Ok((min, None)),
        }
    }

    /// The quantifier after an atom, if any (`rxp_quantifier`).
    fn quantifier(&mut self) -> Parse<Option<(u64, Option<u64>)>> {
        let c = self.peek();
        if !matches!(c, Some(b'*' | b'+' | b'?' | b'{')) {
            return Ok(None);
        }
        self.pos += 1;
        Ok(Some(match c {
            Some(b'{') => self.bounds()?,
            Some(b'*') => (0, None),
            Some(b'+') => (1, None),
            _ => (0, Some(1)),
        }))
    }

    /// The lazy or possessive suffix and the double-quantifier check after a
    /// quantifier (the tail of `rxp_repeat`).
    fn quantifier_suffix(&mut self) -> Parse<()> {
        match self.byte_at(self.pos) {
            Some(b'?') => self.pos += 1,
            Some(b'+') => return self.fail(Dialect, "quantificador possessivo"),
            _ => {}
        }
        if matches!(self.peek(), Some(b'*' | b'+' | b'?' | b'{')) {
            return self.fail(Invalid, "metacaractere solto");
        }
        Ok(())
    }

    /// An atom with an optional quantifier (`rxp_repeat`).
    fn repeat(&mut self) -> Parse<Shape> {
        let atom = self.atom()?;
        let Some((min, max)) = self.quantifier()? else {
            return Ok(match atom {
                Atom::Plain(shape) => shape,
                Atom::Quote(count) => quoted(count),
            });
        };
        self.quantifier_suffix()?;
        match atom {
            Atom::Plain(shape) => Ok(shape.repeat(min, max)),
            Atom::Quote(0) => self.fail(Invalid, "metacaractere solto"),
            Atom::Quote(count) => Ok(quoted(count - 1).cat(Shape::LEAF.repeat(min, max))),
        }
    }

    /// A concatenation up to `|`, `)` or the end (`rxp_cat`).
    fn cat(&mut self) -> Parse<Shape> {
        let mut acc = Shape::EMPTY;
        while !matches!(self.peek(), None | Some(b'|' | b')')) {
            acc = acc.cat(self.repeat()?);
        }
        Ok(acc)
    }

    /// Alternatives separated by `|` (`rxp_alt`).
    fn alt(&mut self) -> Parse<Shape> {
        let mut acc = self.cat()?;
        while self.peek() == Some(b'|') {
            self.pos += 1;
            acc = acc.alt(self.cat()?);
        }
        Ok(acc)
    }

    /// The whole pattern (`rxp_parse`).
    pub(super) fn parse(&mut self) -> Parse<Shape> {
        let root = self.alt()?;
        if !self.at_end() {
            return self.fail(Invalid, "')' sem grupo aberto");
        }
        Ok(root)
    }
}

/// The shape of `count` quoted code points.
fn quoted(count: u64) -> Shape {
    Shape {
        insts: count,
        nullable: count == 0,
        depth: 0,
    }
}
