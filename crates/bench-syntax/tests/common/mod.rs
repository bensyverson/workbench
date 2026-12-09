//! Shared by the integration tests: the JSON dump, the golden readers and the mutation generator.
#![allow(dead_code)]

pub mod dump;
pub mod goldens;
pub mod mutate;

use bench_syntax::parse;
use wb_base::{canonical, sha256_sri};

/// Runs `f` on a thread with a big stack: dumping and writing a 150-deep tree recurses deeper than a
/// test thread's default 2 MiB allows in a debug build. The parser itself has its own depth cap.
pub fn big_stack(f: impl FnOnce() + Send) {
    std::thread::scope(|s| {
        let h = std::thread::Builder::new()
            .stack_size(256 << 20)
            .spawn_scoped(s, f)
            .expect("spawn");
        if let Err(e) = h.join() {
            std::panic::resume_unwind(e);
        }
    });
}

/// The canonical text of `parseBench`'s result shape for `src`.
pub fn canonical_dump(src: &str) -> String {
    canonical(&dump::dump(src, &parse(src)))
}

pub fn dump_hash(src: &str) -> String {
    sha256_sri(canonical_dump(src).as_bytes())
}

/// `canonical` text laid out one value per line: the layout the retired JS `bench-parse.js dump` printed.
pub fn pretty(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let (mut depth, mut in_string, mut i) = (0usize, false, 0usize);
    let newline = |out: &mut String, depth: usize| {
        out.push('\n');
        out.extend(std::iter::repeat_n(' ', depth));
    };
    while i < chars.len() {
        let c = chars[i];
        if in_string {
            out.push(c);
            if c == '\\' {
                i += 1;
                out.push(chars[i]);
            } else if c == '"' {
                in_string = false;
            }
        } else if c == '"' {
            in_string = true;
            out.push(c);
        } else if c == '{' || c == '[' {
            let close = if c == '{' { '}' } else { ']' };
            if chars.get(i + 1) == Some(&close) {
                out.push(c);
                out.push(close);
                i += 1;
            } else {
                depth += 1;
                out.push(c);
                newline(&mut out, depth);
            }
        } else if c == '}' || c == ']' {
            depth -= 1;
            newline(&mut out, depth);
            out.push(c);
        } else if c == ',' {
            out.push(',');
            newline(&mut out, depth);
        } else if c == ':' {
            out.push_str(": ");
        } else {
            out.push(c);
        }
        i += 1;
    }
    out
}

/// Writes the Rust dump of `src`, indented, under `target/` and says where, for a failure message.
pub fn save_dump(name: &str, src: &str) -> String {
    let path = goldens::scratch(name);
    std::fs::write(&path, pretty(&canonical_dump(src))).expect("write the Rust dump");
    format!(
        "the Rust dump is in {}; diff it against the golden in tests/golden/",
        path.display()
    )
}

/// Why a source counts as stage 2 module syntax (which the retired JS parser module refused, E006), or `None`.
/// Read from the lexer's tokens, so comments and strings do not count and a word is a whole word:
/// `"range"` for an infix `...` (a prefix one is JS spread, which stage 1 parses) or a ranged type
/// (`f64 in`, `int in`); `"declaration"` for `name`, `builder`, `language` or `file` that starts a line
/// (after an optional `pub` or `export`) and is followed by an identifier or the end; `"new"` for
/// `[new`; `"generic"` for `Name<T` written with no space after an uppercase name (`Set<T>` is stage 1).
/// The generic spelling is shared with the JS idiom `Map<K, V>`, so a source flagged for it alone may
/// still match its golden by chance.
pub fn stage2_reason(src: &str) -> Option<&'static str> {
    use bench_syntax::lexer::{Kind, lex};
    let lexed = lex(src, 0, src.len());
    let t = &lexed.tokens;
    let is = |i: usize, kinds: &[Kind], text: &str| t.get(i).is_some_and(|x| kinds.contains(&x.kind) && x.text == text);
    let mut generic = false;
    for (i, tok) in t.iter().enumerate() {
        if tok.kind == Kind::Punct
            && tok.text == "..."
            && i > 0
            && (matches!(t[i - 1].kind, Kind::Int | Kind::Float | Kind::Ident) || t[i - 1].text == ")")
        {
            return Some("range");
        }
        if tok.kind == Kind::Ident
            && is(i + 1, &[Kind::Ident, Kind::Kw], "in")
            && (tok.text == "f64" || tok.text == "int")
        {
            return Some("range");
        }
        if is(i, &[Kind::Punct], "[") && is(i + 1, &[Kind::Ident, Kind::Kw], "new") {
            return Some("new");
        }
        if tok.kind == Kind::Ident
            && tok.text.starts_with(|c: char| c.is_ascii_uppercase())
            && tok.text != "Set"
            && is(i + 1, &[Kind::Punct], "<")
            && t[i + 1].start == tok.end
            && t.get(i + 2)
                .is_some_and(|x| x.kind == Kind::Ident && x.start == t[i + 1].end)
        {
            generic = true;
        }
        if tok.kind == Kind::Punct && tok.text == "@" {
            return Some("tag");
        }
        let word = matches!(tok.text, "name" | "builder" | "language" | "file" | "frame")
            && matches!(tok.kind, Kind::Ident | Kind::Kw);
        if word
            && t.get(i + 1)
                .is_none_or(|x| x.kind == Kind::Ident || x.kind == Kind::Eof)
        {
            let mut j = i;
            if j > 0 && matches!(t[j - 1].text, "pub" | "export") {
                j -= 1;
            }
            if j == 0 || t[j].nl {
                return Some("declaration");
            }
        }
    }
    generic.then_some("generic")
}

/// Whether a source is written in stage 2 module syntax (`stage2_reason`).
pub fn stage2(src: &str) -> bool {
    stage2_reason(src).is_some()
}
