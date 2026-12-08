//! The line form: `[@<T>] <verb> <arg>=<value>...`, with `#` comments and a `wb:` line read as the URL form.

use crate::command::{Arg, Command, Instant, Value};
use crate::error::{U004, U010, U011, VerbError};
use crate::url::{fence_refused, is_url, parse_url, verb_on};
use crate::verb::Surface;

/// Parses one script line: `None` for a blank line or a comment, else the command.
pub fn parse_line(line: &str, surface: Surface) -> Result<Option<Command>, VerbError> {
    let s = line.trim();
    if s.is_empty() || s.starts_with('#') {
        return Ok(None);
    }
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    let at = if chars[0] == '@' {
        let word = token(&chars, &mut i);
        let at = Instant::parse(&word[1..])?;
        skip_space(&chars, &mut i);
        if i >= chars.len() || chars[i] == '#' {
            return Err(VerbError::new(
                U011,
                format!("`{word}` has no command after it"),
                "write the command after the time: @1.5 press el=<view>/<key>",
            ));
        }
        Some(at)
    } else {
        None
    };
    let word = token(&chars, &mut i);
    let mut cmd = if is_url(&word) {
        skip_space(&chars, &mut i);
        if i < chars.len() && chars[i] != '#' {
            return Err(VerbError::new(
                U004,
                format!(
                    "`{}` comes after a wb: URL on the line",
                    chars[i..].iter().collect::<String>()
                ),
                "a wb: line is the URL alone (percent-encode spaces), then at most a # comment",
            ));
        }
        parse_url(&word, surface)?
    } else {
        words(&word, &chars, &mut i, surface)?
    };
    cmd.at = at;
    Ok(Some(cmd))
}

fn skip_space(chars: &[char], i: &mut usize) {
    while *i < chars.len() && chars[*i].is_whitespace() {
        *i += 1;
    }
}

/// The run of non-space characters at `i`.
fn token(chars: &[char], i: &mut usize) -> String {
    let start = *i;
    while *i < chars.len() && !chars[*i].is_whitespace() {
        *i += 1;
    }
    chars[start..*i].iter().collect()
}

fn words(verb_word: &str, chars: &[char], i: &mut usize, surface: Surface) -> Result<Command, VerbError> {
    let verb = verb_on(verb_word, surface)?;
    let spec = verb.spec();
    let mut args: Vec<Arg> = Vec::new();
    loop {
        skip_space(chars, i);
        if *i >= chars.len() || chars[*i] == '#' {
            break;
        }
        let start = *i;
        while *i < chars.len() && !chars[*i].is_whitespace() && chars[*i] != '=' {
            *i += 1;
        }
        let name: String = chars[start..*i].iter().collect();
        if *i >= chars.len() || chars[*i] != '=' || name.is_empty() {
            let rest: String = chars[start..].iter().take_while(|c| !c.is_whitespace()).collect();
            return Err(VerbError::new(
                U004,
                format!("argument `{rest}` is not name=value"),
                "write name=value; quote a value that has spaces: find=\"let f = 2\"",
            ));
        }
        *i += 1;
        spec.admit(&args, &name)?;
        let value = if *i < chars.len() && chars[*i] == '"' {
            quoted(chars, i)?
        } else if *i < chars.len() && chars[*i] == '#' {
            return Err(fence_refused(&name, &[]));
        } else {
            token(chars, i)
        };
        args.push(Arg {
            name,
            value: Value::Text(value),
        });
    }
    Command::from_args(verb, args)
}

/// A double-quoted value at `i` (on the opening quote): `\"`, `\\` and `\n` escape.
fn quoted(chars: &[char], i: &mut usize) -> Result<String, VerbError> {
    let never = || {
        VerbError::new(
            U010,
            "a quoted value never closes",
            "end it with a \" (write \\\" for a quote inside it)",
        )
    };
    *i += 1;
    let mut out = String::new();
    loop {
        let c = *chars.get(*i).ok_or_else(never)?;
        *i += 1;
        match c {
            '"' => break,
            '\\' => {
                let e = *chars.get(*i).ok_or_else(never)?;
                *i += 1;
                out.push(match e {
                    '"' => '"',
                    '\\' => '\\',
                    'n' => '\n',
                    other => {
                        return Err(VerbError::new(
                            U010,
                            format!("`\\{other}` is not an escape in a quoted value"),
                            "the escapes are \\\", \\\\ and \\n; write \\\\ for a backslash",
                        ));
                    }
                });
            }
            c => out.push(c),
        }
    }
    if *i < chars.len() && !chars[*i].is_whitespace() {
        return Err(VerbError::new(
            U010,
            "text after the closing quote of a value",
            "put a space after the closing quote, or quote the whole value",
        ));
    }
    Ok(out)
}

fn needs_quotes(v: &str) -> bool {
    v.is_empty() || v.starts_with('#') || v.chars().any(|c| c.is_whitespace() || matches!(c, '"' | '\\' | '='))
}

fn quote(v: &str) -> String {
    let mut out = String::with_capacity(v.len() + 2);
    out.push('"');
    for c in v.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

impl Command {
    /// The canonical line: `[@<T> ]<verb> <arg>=<value>...`, a value double-quoted when it needs it. A fence reference
    /// prints as `#<id>`, which a line refuses: a fence is a book's.
    pub fn to_line(&self) -> String {
        let mut out = String::new();
        if let Some(at) = &self.at {
            out.push('@');
            out.push_str(at.text());
            out.push(' ');
        }
        out.push_str(self.verb.name());
        for a in &self.args {
            out.push(' ');
            out.push_str(&a.name);
            out.push('=');
            match &a.value {
                Value::Text(t) if needs_quotes(t) => out.push_str(&quote(t)),
                Value::Text(t) => out.push_str(t),
                Value::Fence(id) => {
                    out.push('#');
                    out.push_str(id);
                }
            }
        }
        out
    }
}
