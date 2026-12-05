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

/// Whether a source is written in stage 2 module syntax, which the retired JS parser refused (E006):
/// a module declaration word at the start of a line, a `...` or a `new` type. Deliberately wide: a
/// source wrongly skipped loses a parity check, one wrongly compared fails it.
pub fn stage2(src: &str) -> bool {
    let generic = src
        .as_bytes()
        .windows(3)
        .any(|w| w[0].is_ascii_alphanumeric() && w[1] == b'<' && w[2].is_ascii_alphabetic());
    generic
        || src.contains("...")
        || src.contains("f64 in ")
        || src.contains("int in ")
        || src.contains("[new ")
        || src.lines().any(|l| {
            let l = l.trim_start();
            let l = l
                .strip_prefix("pub ")
                .or_else(|| l.strip_prefix("export "))
                .unwrap_or(l);
            ["name", "builder", "language", "file"].iter().any(|w| l.starts_with(w))
        })
}
