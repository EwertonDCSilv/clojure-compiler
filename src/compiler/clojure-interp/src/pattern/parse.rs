//! Parser of the build-time regex subset into a [`Node`] tree.
//!
//! The subset is part of the ADR-0022 dialect: literals and escapes, `.`,
//! character classes with ranges and `\d \w \s` (and their negations), groups
//! `(…)` and `(?:…)`, alternation, greedy and lazy `* + ? {n} {n,} {n,m}`, the
//! anchors `^ $ \b \B \A \z \Z`, `\Q…\E` quotes outside classes, and the inline
//! flags `i s m x` as flag groups `(?im-s)` and scoped groups `(?i:…)`
//! ([`super::flags`], #1244). Every other construct (lookaround, named and
//! atomic groups, backreferences, possessive quantifiers, class intersection,
//! Unicode properties) is rejected with a message naming it; the runtime
//! engine rejects lookaround, named and atomic groups too, so build-time
//! evaluation never guesses a semantics the runtime would not give.

use super::flags::{fold, is_comment_space, is_line_terminator, Anchor, Flags};

/// Predefined ASCII class of `\d`, `\w` or `\s`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Perl {
    Digit,
    Word,
    Space,
}

impl Perl {
    /// Whether `c` belongs to the class (ASCII only, as Java without flags).
    pub(super) fn contains(self, c: char) -> bool {
        match self {
            Perl::Digit => c.is_ascii_digit(),
            Perl::Word => c.is_ascii_alphanumeric() || c == '_',
            Perl::Space => matches!(c, ' ' | '\t' | '\n' | '\x0B' | '\x0C' | '\r'),
        }
    }
}

/// One member of a bracketed class.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum ClassItem {
    Range(char, char),
    Perl(Perl, bool),
}

/// A node of the parsed pattern; groups are numbered from 1 in source order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Node {
    Char(char),
    /// A character under `(?i)`, stored ASCII-lower-cased.
    FoldedChar(char),
    /// `.` without `s`: any character but a line terminator.
    Any,
    /// `.` under `(?s)`: any character.
    AnyChar,
    /// A bracketed or shorthand class; `fold` is set under `(?i)`.
    Class {
        negated: bool,
        items: Vec<ClassItem>,
        fold: bool,
    },
    Assert(Anchor),
    Group(Box<Node>, Option<usize>),
    Concat(Vec<Node>),
    Alt(Vec<Node>),
    Repeat {
        node: Box<Node>,
        min: u32,
        max: Option<u32>,
        greedy: bool,
    },
}

/// Recursive-descent parser over the pattern's code points.
pub(super) struct Parser {
    chars: Vec<char>,
    pos: usize,
    /// Number of capturing groups opened so far.
    pub(super) groups: usize,
    /// The inline flags in effect at `pos`.
    flags: Flags,
}

/// What follows `(?` in a group.
enum Prefix {
    /// `(?:…)`, or the scoped flag group `(?i:…)`.
    NonCapturing,
    /// `(?i)`: the flags change up to the end of the enclosing group.
    Flags,
}

/// A parse result with a Portuguese error message.
type Parsed<T> = Result<T, String>;

/// Error for a construct outside the build-time subset.
fn unsupported(what: &str) -> String {
    format!("regex em build-time não suporta {what}")
}

impl Parser {
    /// Creates a parser positioned at the start of `source`.
    pub(super) fn new(source: &str) -> Parser {
        Parser {
            chars: source.chars().collect(),
            pos: 0,
            groups: 0,
            flags: Flags::default(),
        }
    }

    /// Parses the whole pattern.
    ///
    /// # Errors
    ///
    /// Returns a Portuguese message for an unsupported or malformed construct.
    pub(super) fn parse(&mut self) -> Parsed<Node> {
        let node = self.alternation()?;
        match self.peek() {
            None => Ok(node),
            Some(')') => Err("regex inválida: `)` sem `(` correspondente".into()),
            Some(c) => Err(format!("regex inválida perto de `{c}`")),
        }
    }

    /// The next significant character, not consumed: under `(?x)` whitespace
    /// and `#` comments are skipped first.
    fn peek(&mut self) -> Option<char> {
        self.skip_comments();
        self.chars.get(self.pos).copied()
    }

    /// Consumes the next significant character; the end is an error.
    fn next(&mut self) -> Parsed<char> {
        self.skip_comments();
        self.next_raw()
    }

    /// Consumes the current character, whitespace included, as escapes and
    /// group prefixes read it; the end of the pattern is an error.
    fn next_raw(&mut self) -> Parsed<char> {
        let c = self.chars.get(self.pos).copied();
        let c = c.ok_or("regex inválida: padrão termina cedo")?;
        self.pos += 1;
        Ok(c)
    }

    /// Under `(?x)`, skips whitespace and `#` comments up to a line terminator.
    fn skip_comments(&mut self) {
        if !self.flags.comments {
            return;
        }
        let mut in_comment = false;
        while let Some(&c) = self.chars.get(self.pos) {
            in_comment = match c {
                '#' => true,
                c if in_comment => !is_line_terminator(c),
                c if is_comment_space(c) => false,
                _ => return,
            };
            self.pos += 1;
        }
    }

    /// Consumes `c` when it is next.
    fn eat(&mut self, c: char) -> bool {
        let found = self.peek() == Some(c);
        self.pos += usize::from(found);
        found
    }

    /// `a|b|...`; a single branch is returned unwrapped.
    fn alternation(&mut self) -> Parsed<Node> {
        let mut branches = vec![self.sequence()?];
        while self.eat('|') {
            branches.push(self.sequence()?);
        }
        Ok(if branches.len() == 1 {
            branches.remove(0)
        } else {
            Node::Alt(branches)
        })
    }

    /// Quantified atoms up to `|`, `)` or the end.
    fn sequence(&mut self) -> Parsed<Node> {
        let mut items = Vec::new();
        while let Some(c) = self.peek() {
            if c == '|' || c == ')' {
                break;
            }
            if self.at_quote() {
                self.quoted(&mut items)?;
                continue;
            }
            let atom = self.atom()?;
            items.push(self.quantified(atom)?);
        }
        Ok(Node::Concat(items))
    }

    /// Whether `\Q` starts at the current position.
    fn at_quote(&self) -> bool {
        self.chars.get(self.pos..self.pos + 2) == Some(&['\\', 'Q'][..])
    }

    /// Appends `\Q…\E` to `items`: its characters as literals, whitespace
    /// included, up to `\E` or the end of the pattern. A following quantifier
    /// applies to the last character, as in Java; an empty quote adds nothing.
    fn quoted(&mut self, items: &mut Vec<Node>) -> Parsed<()> {
        let start = self.pos + 2;
        let rest = &self.chars[start..];
        let len = rest
            .windows(2)
            .position(|pair| pair == ['\\', 'E'])
            .unwrap_or(rest.len());
        let quoted = rest[..len].to_vec();
        self.pos = (start + len + 2).min(self.chars.len());
        let Some((&last, init)) = quoted.split_last() else {
            return Ok(());
        };
        items.extend(init.iter().map(|&c| self.char_node(c)));
        let last = self.char_node(last);
        items.push(self.quantified(last)?);
        Ok(())
    }

    /// One atom; a quantifier without an operand is an error.
    fn atom(&mut self) -> Parsed<Node> {
        match self.next()? {
            '.' if self.flags.dotall => Ok(Node::AnyChar),
            '.' => Ok(Node::Any),
            '^' if self.flags.multiline => Ok(Node::Assert(Anchor::LineStart)),
            '^' => Ok(Node::Assert(Anchor::Begin)),
            '$' if self.flags.multiline => Ok(Node::Assert(Anchor::LineEnd)),
            '$' => Ok(Node::Assert(Anchor::EndLine)),
            '(' => self.group(),
            '[' => self.class(),
            '\\' => self.escape(),
            c @ ('*' | '+' | '?' | '{') => Err(format!("regex inválida: `{c}` sem operando")),
            c => Ok(self.char_node(c)),
        }
    }

    /// A literal character, folded under `(?i)`.
    fn char_node(&self, c: char) -> Node {
        match self.flags.icase {
            true => Node::FoldedChar(fold(c)),
            false => Node::Char(c),
        }
    }

    /// Group after `(`: capturing, numbered in source order, `(?:…)`, a scoped
    /// flag group `(?i:…)`, or a flag group `(?i)`, which matches the empty
    /// string. Flags set inside a group end with it.
    fn group(&mut self) -> Parsed<Node> {
        let saved = self.flags;
        let index = if self.chars.get(self.pos) == Some(&'?') {
            self.pos += 1;
            match self.group_prefix()? {
                Prefix::NonCapturing => None,
                Prefix::Flags => return Ok(Node::Concat(Vec::new())),
            }
        } else {
            self.groups += 1;
            Some(self.groups)
        };
        let inner = self.alternation()?;
        if !self.eat(')') {
            return Err("regex inválida: `(` sem `)`".into());
        }
        self.flags = saved;
        Ok(Node::Group(Box::new(inner), index))
    }

    /// What follows `(?`: `:`, or inline flags; lookaround, named and atomic
    /// groups are outside the dialect, as in the runtime engine.
    fn group_prefix(&mut self) -> Parsed<Prefix> {
        let after = self.chars.get(self.pos + 1).copied();
        match self.chars.get(self.pos) {
            Some(':') => {
                self.pos += 1;
                Ok(Prefix::NonCapturing)
            }
            Some('=' | '!') => Err(unsupported("lookaround")),
            Some('<') if matches!(after, Some('=' | '!')) => Err(unsupported("lookaround")),
            Some('<') => Err(unsupported("grupos nomeados")),
            Some('>') => Err(unsupported("grupos atômicos")),
            _ => self.inline_flags(),
        }
    }

    /// Applies the flag letters after `(?` up to `)` or `:`; a `-` turns the
    /// letters after it off.
    fn inline_flags(&mut self) -> Parsed<Prefix> {
        let mut on = true;
        loop {
            match self.next_raw()? {
                ')' => return Ok(Prefix::Flags),
                ':' => return Ok(Prefix::NonCapturing),
                '-' if on => on = false,
                c @ ('u' | 'd' | 'U') => return Err(unsupported(&format!("o modificador `{c}`"))),
                c => self
                    .flags
                    .set(c, on)
                    .ok_or("regex inválida: modificador desconhecido")?,
            }
        }
    }

    /// Escape after `\`: an anchor, else a character or shorthand class.
    fn escape(&mut self) -> Parsed<Node> {
        let c = self.next_raw()?;
        let anchor = match c {
            'b' => Anchor::Word,
            'B' => Anchor::NotWord,
            'A' => Anchor::Begin,
            'z' => Anchor::End,
            'Z' => Anchor::EndLine,
            _ => {
                return Ok(match escaped(c, self)? {
                    Escaped::Char(c) => self.char_node(c),
                    Escaped::Perl(class, negated) => Node::Class {
                        negated: false,
                        items: vec![ClassItem::Perl(class, negated)],
                        fold: self.flags.icase,
                    },
                })
            }
        };
        Ok(Node::Assert(anchor))
    }

    /// Bracketed class after `[`, optionally negated. A leading `]` is literal; nested
    /// classes and `&&` are unsupported.
    fn class(&mut self) -> Parsed<Node> {
        let negated = self.eat('^');
        let mut items = Vec::new();
        loop {
            match self.next()? {
                ']' if !items.is_empty() => {
                    let fold = self.flags.icase;
                    return Ok(Node::Class {
                        negated,
                        items,
                        fold,
                    });
                }
                '[' => return Err(unsupported("classes aninhadas")),
                '&' if self.peek() == Some('&') => return Err(unsupported("interseção `&&`")),
                c => items.push(self.class_item(c)?),
            }
        }
    }

    /// One class member starting with `first`: a shorthand class, a character, or a
    /// range `a-z`; a `-` before `]` is literal.
    fn class_item(&mut self, first: char) -> Parsed<ClassItem> {
        let low = match self.class_char(first)? {
            Escaped::Perl(class, negated) => return Ok(ClassItem::Perl(class, negated)),
            Escaped::Char(c) => c,
        };
        let is_range = self.peek() == Some('-') && self.chars.get(self.pos + 1) != Some(&']');
        if !is_range {
            return Ok(ClassItem::Range(low, low));
        }
        self.pos += 1;
        let next = self.next()?;
        match self.class_char(next)? {
            Escaped::Char(high) if high >= low => Ok(ClassItem::Range(low, high)),
            _ => Err("regex inválida: intervalo de classe ilegal".into()),
        }
    }

    /// A class character, decoding an escape.
    fn class_char(&mut self, c: char) -> Parsed<Escaped> {
        if c == '\\' {
            let escaped_char = self.next_raw()?;
            escaped(escaped_char, self)
        } else {
            Ok(Escaped::Char(c))
        }
    }

    /// Applies a following `*`, `+`, `?` or `{…}` to `atom`.
    fn quantified(&mut self, atom: Node) -> Parsed<Node> {
        let (min, max) = match self.peek() {
            Some('*') => (0, None),
            Some('+') => (1, None),
            Some('?') => (0, Some(1)),
            Some('{') => return self.counted(atom),
            _ => return Ok(atom),
        };
        self.pos += 1;
        self.finish_repeat(atom, min, max)
    }

    /// `{n}`, `{n,}` or `{n,m}` with `m >= n`.
    fn counted(&mut self, atom: Node) -> Parsed<Node> {
        self.pos += 1;
        let min = self.number()?;
        let max = if self.eat(',') {
            if self.peek() == Some('}') {
                None
            } else {
                Some(self.number()?)
            }
        } else {
            Some(min)
        };
        if !self.eat('}') || max.is_some_and(|max| max < min) {
            return Err("regex inválida: repetição `{…}` malformada".into());
        }
        self.finish_repeat(atom, min, max)
    }

    /// A decimal repetition bound.
    fn number(&mut self) -> Parsed<u32> {
        let start = self.pos;
        while self.peek().is_some_and(|c| c.is_ascii_digit()) {
            self.pos += 1;
        }
        let digits: String = self.chars[start..self.pos].iter().collect();
        digits
            .parse()
            .map_err(|_| "regex inválida: repetição `{…}` malformada".to_string())
    }

    /// Builds the repetition, lazy with a trailing `?`; a possessive `+` is unsupported.
    fn finish_repeat(&mut self, atom: Node, min: u32, max: Option<u32>) -> Parsed<Node> {
        if self.eat('+') {
            return Err(unsupported("quantificadores possessivos"));
        }
        let greedy = !self.eat('?');
        Ok(Node::Repeat {
            node: Box::new(atom),
            min,
            max,
            greedy,
        })
    }
}

/// The meaning of one escaped character.
enum Escaped {
    Char(char),
    Perl(Perl, bool),
}

/// Decodes the escape `\c`; `parser` supplies the digits of `\x` and `\u`.
fn escaped(c: char, parser: &mut Parser) -> Parsed<Escaped> {
    Ok(match c {
        'd' => Escaped::Perl(Perl::Digit, false),
        'D' => Escaped::Perl(Perl::Digit, true),
        'w' => Escaped::Perl(Perl::Word, false),
        'W' => Escaped::Perl(Perl::Word, true),
        's' => Escaped::Perl(Perl::Space, false),
        'S' => Escaped::Perl(Perl::Space, true),
        't' => Escaped::Char('\t'),
        'n' => Escaped::Char('\n'),
        'r' => Escaped::Char('\r'),
        'f' => Escaped::Char('\x0C'),
        'a' => Escaped::Char('\x07'),
        'e' => Escaped::Char('\x1B'),
        'x' => Escaped::Char(hex_char(parser, 2)?),
        'u' => Escaped::Char(hex_char(parser, 4)?),
        c if c.is_ascii_alphanumeric() => return Err(unsupported(&format!("o escape `\\{c}`"))),
        c => Escaped::Char(c),
    })
}

/// Character of the `digits` hex digits of `\x` or `\u`; surrogates are unsupported.
fn hex_char(parser: &mut Parser, digits: usize) -> Parsed<char> {
    let mut value = 0;
    for _ in 0..digits {
        let digit = parser
            .next_raw()?
            .to_digit(16)
            .ok_or("regex inválida: escape hexadecimal")?;
        value = value * 16 + digit;
    }
    char::from_u32(value).ok_or_else(|| unsupported("escapes de surrogate"))
}
