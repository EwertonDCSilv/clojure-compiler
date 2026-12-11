//! Backtracking matcher over a parsed [`Node`] tree.
//!
//! Alternatives and repetitions are tried in priority order and the first
//! successful path wins, which gives Java's leftmost-first semantics (ADR-0022:
//! `a|ab` on `ab` matches `a`). Matching works on code points.
//!
//! INVARIANT: a repetition whose body matched the empty string does not iterate
//! again, so every recursion consumes input or ends; this bounds the search for
//! nullable loops such as `(a*)*`. Backtracking is exponential in the worst case;
//! build-time inputs are the short strings of macro helpers.

use super::parse::{ClassItem, Node};

/// Capture spans in code-point offsets; index 0 is the whole match.
pub(super) type Captures = Vec<Option<(usize, usize)>>;

/// Continuation called with the position reached and the captures so far.
type Next<'k> = &'k mut dyn FnMut(usize, &mut Captures) -> bool;

/// Matching state over one input text.
pub(super) struct Matcher<'t> {
    pub(super) text: &'t [char],
}

/// Java's line terminators, which `.` does not match and `$` may precede.
fn is_line_terminator(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}')
}

impl Matcher<'_> {
    /// Tries `node` at `pos`, calling `next` on each way it can match.
    pub(super) fn node(&self, node: &Node, pos: usize, caps: &mut Captures, next: Next) -> bool {
        match node {
            Node::Char(c) => self.single(pos, |x| x == *c, caps, next),
            Node::Any => self.single(pos, |x| !is_line_terminator(x), caps, next),
            Node::Class { negated, items } => {
                self.single(pos, |x| class_contains(items, x) != *negated, caps, next)
            }
            Node::Start => pos == 0 && next(pos, caps),
            Node::End => self.at_end(pos) && next(pos, caps),
            Node::WordBoundary(expected) => self.at_boundary(pos) == *expected && next(pos, caps),
            Node::Group(inner, index) => self.group(inner, *index, pos, caps, next),
            Node::Concat(items) => self.sequence(items, pos, caps, next),
            Node::Alt(branches) => branches.iter().any(|b| self.node(b, pos, caps, next)),
            Node::Repeat {
                node,
                min,
                max,
                greedy,
            } => {
                let rule = Repeat {
                    node,
                    min: *min,
                    max: *max,
                    greedy: *greedy,
                };
                self.repeat(&rule, 0, pos, caps, next)
            }
        }
    }

    /// Consumes one character that satisfies `ok`, then continues.
    fn single(
        &self,
        pos: usize,
        ok: impl Fn(char) -> bool,
        caps: &mut Captures,
        next: Next,
    ) -> bool {
        self.text.get(pos).is_some_and(|&c| ok(c)) && next(pos + 1, caps)
    }

    /// `$` without MULTILINE: the end, or before one final line terminator.
    fn at_end(&self, pos: usize) -> bool {
        let rest = &self.text[pos..];
        match rest {
            [] => true,
            ['\r', '\n'] => true,
            [c] => is_line_terminator(*c),
            _ => false,
        }
    }

    /// Whether `pos` separates a word and a non-word character (ASCII word class).
    fn at_boundary(&self, pos: usize) -> bool {
        let word = |i: usize| {
            self.text
                .get(i)
                .is_some_and(|&c| c.is_ascii_alphanumeric() || c == '_')
        };
        let before = pos > 0 && word(pos - 1);
        before != word(pos)
    }

    /// Matches `inner`; a capturing group records its span for the continuation and
    /// restores the previous span when the continuation fails.
    fn group(
        &self,
        inner: &Node,
        index: Option<usize>,
        pos: usize,
        caps: &mut Captures,
        next: Next,
    ) -> bool {
        let Some(index) = index else {
            return self.node(inner, pos, caps, next);
        };
        self.node(inner, pos, caps, &mut |end, caps: &mut Captures| {
            let saved = caps[index];
            caps[index] = Some((pos, end));
            next(end, caps) || {
                caps[index] = saved;
                false
            }
        })
    }

    /// Matches `items` in order through nested continuations.
    fn sequence(&self, items: &[Node], pos: usize, caps: &mut Captures, next: Next) -> bool {
        match items.split_first() {
            None => next(pos, caps),
            Some((first, rest)) => self.node(first, pos, caps, &mut |p, c: &mut Captures| {
                self.sequence(rest, p, c, next)
            }),
        }
    }

    /// Matches iteration `count` onward of `rule`; see the module invariant.
    fn repeat(
        &self,
        rule: &Repeat,
        count: u32,
        pos: usize,
        caps: &mut Captures,
        next: Next,
    ) -> bool {
        let may_stop = count >= rule.min;
        let may_continue = rule.max.is_none_or(|max| count < max);
        let again = |caps: &mut Captures, next: Next| {
            may_continue
                && self.node(rule.node, pos, caps, &mut |p, c: &mut Captures| {
                    (p != pos || count < rule.min) && self.repeat(rule, count + 1, p, c, next)
                })
        };
        // Greedy repetition tries another iteration before stopping; lazy
        // repetition tries stopping first. The first success wins.
        let order = if rule.greedy {
            [Step::Iterate, Step::Stop]
        } else {
            [Step::Stop, Step::Iterate]
        };
        order.into_iter().any(|step| match step {
            Step::Iterate => again(caps, next),
            Step::Stop => may_stop && next(pos, caps),
        })
    }
}

/// The two choices of a repetition, in the order its greediness tries them.
#[derive(Clone, Copy)]
enum Step {
    Iterate,
    Stop,
}

/// One quantified node and its bounds.
struct Repeat<'n> {
    node: &'n Node,
    min: u32,
    max: Option<u32>,
    greedy: bool,
}

/// Whether `c` is in any member of a bracketed class.
fn class_contains(items: &[ClassItem], c: char) -> bool {
    items.iter().any(|item| match item {
        ClassItem::Range(low, high) => (*low..=*high).contains(&c),
        ClassItem::Perl(class, negated) => class.contains(c) != *negated,
    })
}
