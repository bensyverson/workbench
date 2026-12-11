//! A small Wadler-style document and its printer.
//!
//! Two departures from the textbook, both for blocks that sit inside a list (`f(a, (x) => { .. })`):
//! [`Doc::Indent`] indents only while its group is broken, so a block hugged by flat parentheses
//! keeps the statement's own indent; and a group fits when the text up to the first hard line fits,
//! so the lambda's first line decides, not its body.

#[derive(Clone, Debug)]
pub enum Doc {
    Nil,
    /// Text without a newline.
    Text(String),
    Concat(Vec<Doc>),
    /// Two more spaces while the enclosing group is broken; nothing while it is flat.
    Indent(Box<Doc>),
    /// Two more spaces always, and its contents lay out broken (a block body).
    Nest(Box<Doc>),
    /// A space when flat, a newline when broken.
    Line,
    /// Nothing when flat, a newline when broken.
    SoftLine,
    /// Always a newline.
    HardLine,
    /// Flat when it fits the width, or broken. A forced group is always broken.
    Group(Box<Doc>, bool),
    /// The first when the enclosing group is broken, else the second.
    IfBreak(Box<Doc>, Box<Doc>),
    /// The first when it fits the width flat, else the second, a block body that is broken. The
    /// width check of an enclosing group sees only the second one's first line, so a lambda that
    /// is too long for one line still hugs its call's parentheses.
    Choice(Box<Doc>, Box<Doc>),
    /// Text that goes at the end of the current line, whatever else is printed there, and counts
    /// for no width (a trailing comment).
    Suffix(String),
}

pub fn text(s: impl Into<String>) -> Doc {
    Doc::Text(s.into())
}

pub fn concat(parts: Vec<Doc>) -> Doc {
    Doc::Concat(parts)
}

pub fn group(d: Doc) -> Doc {
    Doc::Group(Box::new(d), false)
}

/// Whether the document has a line of its own in it, however it is laid out: a hard line, a
/// forced group, a block body, or text with a newline.
pub fn has_hard_break(d: &Doc) -> bool {
    match d {
        Doc::Nil | Doc::Line | Doc::SoftLine | Doc::Suffix(_) => false,
        Doc::Text(s) => s.contains('\n'),
        Doc::HardLine | Doc::Nest(_) => true,
        Doc::Group(x, forced) => *forced || has_hard_break(x),
        Doc::Indent(x) => has_hard_break(x),
        Doc::Concat(parts) => parts.iter().any(has_hard_break),
        Doc::IfBreak(a, b) => has_hard_break(a) || has_hard_break(b),
        Doc::Choice(..) => true,
    }
}

pub fn indent(d: Doc) -> Doc {
    Doc::Indent(Box::new(d))
}

pub fn nest(d: Doc) -> Doc {
    Doc::Nest(Box::new(d))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Flat,
    Break,
}

struct Printer {
    out: String,
    width: usize,
    /// Column of the next character, once the indent is written.
    col: usize,
    /// Indent owed by a line that has no text yet.
    owed: Option<usize>,
    /// Line-end comments owed to the current line, in source order.
    suffix: Vec<String>,
    /// Indent of the line being written.
    line_indent: usize,
}

impl Printer {
    fn write(&mut self, s: &str) {
        if s.is_empty() {
            return;
        }
        if let Some(i) = self.owed.take() {
            self.out.push_str(&" ".repeat(i));
            self.col = i;
        }
        self.out.push_str(s);
        self.col += s.chars().count();
    }

    fn newline(&mut self, indent: usize) {
        // A line comment runs to the line's end, so the next one starts a line of its own; a `///`
        // there would document what follows, so a blank line follows it.
        for (i, s) in std::mem::take(&mut self.suffix).iter().enumerate() {
            if i == 0 {
                self.out.push_str(s);
                continue;
            }
            while self.out.ends_with(' ') {
                self.out.pop();
            }
            self.out.push('\n');
            self.out.push_str(&" ".repeat(self.line_indent));
            self.out.push_str(s.trim_start());
            if s.trim_start().starts_with("///") && !s.trim_start().starts_with("////") {
                while self.out.ends_with(' ') {
                    self.out.pop();
                }
                self.out.push('\n');
            }
        }
        while self.out.ends_with(' ') {
            self.out.pop();
        }
        self.out.push('\n');
        self.col = 0;
        self.owed = Some(indent);
        self.line_indent = indent;
    }
}

type Cmd<'a> = (usize, Mode, &'a Doc);

/// Whether the commands, from `first` on, put the rest of the current line within `room`.
fn fits(room: isize, first: Cmd<'_>, rest: &[Cmd<'_>]) -> bool {
    let mut room = room;
    let mut stack: Vec<Cmd<'_>> = vec![first];
    let mut rest_at = rest.len();
    loop {
        let (ind, mode, doc) = match stack.pop() {
            Some(c) => c,
            None => {
                if rest_at == 0 {
                    // Nothing follows: the last line's own width still has to fit.
                    return room >= 0;
                }
                rest_at -= 1;
                rest[rest_at]
            }
        };
        if room < 0 {
            return false;
        }
        match doc {
            Doc::Nil | Doc::Suffix(_) => {}
            Doc::Text(s) => room -= s.chars().count() as isize,
            Doc::Concat(parts) => stack.extend(parts.iter().rev().map(|d| (ind, mode, d))),
            Doc::Indent(d) | Doc::Nest(d) => stack.push((ind, mode, d)),
            Doc::Line => {
                if mode == Mode::Break {
                    return true;
                }
                room -= 1;
            }
            Doc::SoftLine => {
                if mode == Mode::Break {
                    return true;
                }
            }
            Doc::HardLine => return true,
            Doc::Group(d, forced) => {
                if *forced && mode == Mode::Flat {
                    return false;
                }
                stack.push((ind, if *forced { Mode::Break } else { mode }, d));
            }
            Doc::IfBreak(b, f) => stack.push((ind, mode, if mode == Mode::Break { b } else { f })),
            Doc::Choice(_, broken) => stack.push((ind, mode, broken)),
        }
    }
}

pub fn print(doc: &Doc, width: usize) -> String {
    let mut p = Printer {
        out: String::new(),
        width,
        col: 0,
        owed: None,
        suffix: Vec::new(),
        line_indent: 0,
    };
    let mut stack: Vec<Cmd<'_>> = vec![(0, Mode::Break, doc)];
    while let Some((ind, mode, d)) = stack.pop() {
        match d {
            Doc::Nil => {}
            Doc::Text(s) => p.write(s),
            Doc::Concat(parts) => stack.extend(parts.iter().rev().map(|x| (ind, mode, x))),
            Doc::Indent(x) => stack.push((if mode == Mode::Break { ind + 2 } else { ind }, mode, x)),
            Doc::Nest(x) => stack.push((ind + 2, Mode::Break, x)),
            Doc::Line => match mode {
                Mode::Flat => p.write(" "),
                Mode::Break => p.newline(ind),
            },
            Doc::SoftLine => {
                if mode == Mode::Break {
                    p.newline(ind);
                }
            }
            Doc::HardLine => p.newline(ind),
            Doc::Group(x, forced) => {
                let broken = *forced || {
                    let room = p.width as isize - p.col.max(p.owed.unwrap_or(0)) as isize;
                    !fits(room, (ind, Mode::Flat, x), &stack)
                };
                stack.push((ind, if broken { Mode::Break } else { Mode::Flat }, x));
            }
            Doc::IfBreak(b, f) => stack.push((ind, mode, if mode == Mode::Break { b } else { f })),
            Doc::Choice(flat, broken) => {
                let room = p.width as isize - p.col.max(p.owed.unwrap_or(0)) as isize;
                if fits(room, (ind, Mode::Flat, flat), &stack) {
                    stack.push((ind, Mode::Flat, flat));
                } else {
                    stack.push((ind, Mode::Break, broken));
                }
            }
            Doc::Suffix(s) => p.suffix.push(s.clone()),
        }
    }
    p.newline(0);
    p.out.truncate(p.out.trim_end_matches('\n').len());
    p.out.push('\n');
    p.out
}
