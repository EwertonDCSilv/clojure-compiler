//! Parser of the build-time regex subset into a [`Node`] tree.
//!
//! The subset is part of the ADR-0022 dialect: literals and escapes, `.`,
//! character classes with ranges and `\d \w \s` (and their negations), groups
//! `(…)` and `(?:…)`, alternation, greedy and lazy `* + ? {n} {n,} {n,m}`, and
//! the anchors `^ $ \b \B`. Every other construct (flags, lookaround,
//! backreferences, `\Q…\E`, possessive quantifiers, class intersection,
//! Unicode properties) is rejected with a message naming it, so build-time
//! evaluation never guesses a semantics the runtime engine would not give.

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
    Any,
    Class {
        negated: bool,
        items: Vec<ClassItem>,
    },
    Start,
    End,
    WordBoundary(bool),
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

    /// The current character, not consumed.
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    /// Consumes the current character; the end of the pattern is an error.
    fn next(&mut self) -> Parsed<char> {
        let c = self.peek().ok_or("regex inválida: padrão termina cedo")?;
        self.pos += 1;
        Ok(c)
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
            let atom = self.atom()?;
            items.push(self.quantified(atom)?);
        }
        Ok(Node::Concat(items))
    }

    /// One atom; a quantifier without an operand is an error.
    fn atom(&mut self) -> Parsed<Node> {
        match self.next()? {
            '.' => Ok(Node::Any),
            '^' => Ok(Node::Start),
            '$' => Ok(Node::End),
            '(' => self.group(),
            '[' => self.class(),
            '\\' => self.escape(),
            c @ ('*' | '+' | '?' | '{') => Err(format!("regex inválida: `{c}` sem operando")),
            c => Ok(Node::Char(c)),
        }
    }

    /// Group after `(`: capturing, numbered in source order, or `(?:…)`; other `(?`
    /// forms are unsupported.
    fn group(&mut self) -> Parsed<Node> {
        let index = if self.eat('?') {
            if !self.eat(':') {
                return Err(unsupported("grupos `(?…)` além de `(?:…)`"));
            }
            None
        } else {
            self.groups += 1;
            Some(self.groups)
        };
        let inner = self.alternation()?;
        if !self.eat(')') {
            return Err("regex inválida: `(` sem `)`".into());
        }
        Ok(Node::Group(Box::new(inner), index))
    }

    /// Escape after `\`: `\b` or `\B`, else a character or shorthand class.
    fn escape(&mut self) -> Parsed<Node> {
        let c = self.next()?;
        Ok(match c {
            'b' => Node::WordBoundary(true),
            'B' => Node::WordBoundary(false),
            _ => match escaped(c, self)? {
                Escaped::Char(c) => Node::Char(c),
                Escaped::Perl(class, negated) => Node::Class {
                    negated: false,
                    items: vec![ClassItem::Perl(class, negated)],
                },
            },
        })
    }

    /// Bracketed class after `[`, optionally negated. A leading `]` is literal; nested
    /// classes and `&&` are unsupported.
    fn class(&mut self) -> Parsed<Node> {
        let negated = self.eat('^');
        let mut items = Vec::new();
        loop {
            match self.next()? {
                ']' if !items.is_empty() => return Ok(Node::Class { negated, items }),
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
            let escaped_char = self.next()?;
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
            .next()?
            .to_digit(16)
            .ok_or("regex inválida: escape hexadecimal")?;
        value = value * 16 + digit;
    }
    char::from_u32(value).ok_or_else(|| unsupported("escapes de surrogate"))
}
