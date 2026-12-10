//! Differential fuzz of the ported string and list primitives against bench-eval (review of 8b6b0d90).
use crate::lir_common::*;
use bench_rt::Budget;

const B: Budget = Budget {
    steps: 400_000,
    depth: 60,
    cells: 400_000,
};

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

const ALPHA: [&str; 30] = [
    "a", "b", ",", " ", "\t", "é", "日", "😀", "\u{a0}", "\u{2028}", "0", "1", "-", "+", ".", "e", "E", "x", "\n",
    "\u{1680}", "\u{200b}", "\u{85}", "\u{180e}", "\u{feff}", "\u{202f}", "\u{205f}", "\u{2009}", "\u{ffff}",
    "\u{e000}", "ab",
];

fn q(s: &str) -> String {
    let mut out = String::from("\"");
    for ch in s.chars() {
        match ch {
            '\\' | '"' | '{' | '}' => {
                out.push('\\');
                out.push(ch);
            }
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            _ => out.push(ch),
        }
    }
    out.push('"');
    out
}

fn text(r: &mut Rng, max: u64) -> String {
    (0..r.below(max))
        .map(|_| ALPHA[r.below(ALPHA.len() as u64) as usize])
        .collect()
}

fn num(r: &mut Rng) -> String {
    let digs = |r: &mut Rng, n: u64| -> String { (0..n).map(|_| char::from(b'0' + r.below(10) as u8)).collect() };
    let mut s = String::new();
    match r.below(4) {
        0 => s.push('-'),
        1 => s.push('+'),
        _ => {}
    }
    if r.below(8) == 0 {
        s.push_str(["  ", "\t", "\u{a0}"][r.below(3) as usize]);
    }
    let n = [0, 1, 3, 9, 10, 11, 17, 19, 20, 25, 40, 400, 800, 801, 1200, 3000][r.below(16) as usize];
    s.push_str(&digs(r, n));
    if r.below(2) == 0 {
        s.push('.');
        let n = [0, 1, 5, 17, 25, 400, 800, 1100][r.below(8) as usize];
        s.push_str(&digs(r, n));
    }
    if r.below(3) == 0 {
        s.push(['e', 'E'][r.below(2) as usize]);
        s.push_str(["", "-", "+"][r.below(3) as usize]);
        let n = [0, 1, 2, 3, 4, 9, 10, 12, 19, 25][r.below(10) as usize];
        s.push_str(&digs(r, n));
    }
    if r.below(12) == 0 {
        s = [
            "inf",
            "-inf",
            "nan",
            "NaN",
            "Infinity",
            "-Infinity",
            "+inf",
            "infinity",
            "INF",
        ][r.below(9) as usize]
            .into();
    }
    s
}

fn int(r: &mut Rng) -> String {
    let v = [-3, -2, -1, 0, 1, 2, 3, 4, 5, 6, 8, 100, 2147483647, -2147483648][r.below(14) as usize];
    format!("{v}")
}

fn prog(r: &mut Rng) -> String {
    let s = q(&text(r, 9));
    let t = q(&text(r, 4));
    match r.below(16) {
        0 => format!("fn main() -> String {{ return {s}.slice({}, {}) }}", int(r), int(r)),
        1 => format!("fn main() -> String {{ return {s}.slice({}) }}", int(r)),
        2 => format!("fn main() -> [String] {{ return {s}.split({t}) }}"),
        3 => format!("fn main() -> [String] {{ return {s}.split({}) }}", q(&text(r, 2))),
        4 => format!(
            "fn main() -> String {{ return {s}.repeat({}) }}",
            ["-1", "0", "1", "2", "5", "300", "100000", "1000000"][r.below(8) as usize]
        ),
        5 => format!("fn main() -> [bool] {{ return [{s}.contains({t}), {s}.endsWith({t}), {s}.startsWith({t})] }}"),
        6 => format!("fn main() -> int? {{ return {s}.indexOf({t}) }}"),
        7 => format!("fn main() -> [String] {{ return [{s}.trim(), {s}.trimStart(), {s}.trimEnd()] + {s}.words() }}"),
        8 => format!("fn main() -> int? {{ return {}.toInt() }}", q(&num(r))),
        9 => format!("fn main() -> f64? {{ return {}.toF64() }}", q(&num(r))),
        10 => format!(
            "fn main() -> String {{ let x = {}.toF64() ?? 7.25\nlet y = f32(x)\nreturn \"{{x}} {{y}}\" }}",
            q(&num(r))
        ),
        11 => {
            let n = r.below(6);
            let items: Vec<String> = (0..n).map(|_| q(&text(r, 4))).collect();
            format!(
                "fn main() -> String {{ let xs: [String] = [{}]\nreturn xs.join({t}) }}",
                items.join(", ")
            )
        }
        12 => format!(
            "fn main() -> [bool] {{ var o: [bool] = []\nfor c in {s}.chars {{ o.push(c.isSpace)\no.push(c.isDigit) }}\nreturn o }}"
        ),
        13 => format!(
            "fn main() -> [int] {{ var o: [int] = []\nfor c in {s}.chars {{ o.push(c.code) }}\nfor u in {s}.units {{ o.push(int(u)) }}\nfor u in {s}.utf8 {{ o.push(int(u)) }}\nreturn o }}"
        ),
        14 => format!(
            "fn main() -> [String?] {{ return [String(units: {s}.units), String(utf8: {s}.utf8), String({s}.chars)] }}"
        ),
        _ => {
            let n = r.below(7);
            let b: Vec<String> = (0..n)
                .map(|_| {
                    format!(
                        "{}",
                        [
                            0, 97, 127, 128, 194, 195, 224, 225, 237, 240, 241, 244, 245, 255, 160, 191
                        ][r.below(16) as usize]
                    )
                })
                .collect();
            format!(
                "fn main() -> String? {{ return String(utf8: Bytes([{}])) }}",
                b.join(", ")
            )
        }
    }
}

#[test]
fn fuzz_ported_agree_with_tree() {
    let n: u64 = std::env::var("FUZZ87_N")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(300);
    let mut r = Rng(std::env::var("FUZZ87_SEED")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0x1234_5678_9ABC_DEF1));
    for _ in 0..n {
        let src = prog(&mut r);
        same_program(&src, B);
    }
}

fn list_prog(r: &mut Rng) -> String {
    let n = r.below(6);
    let ints: Vec<String> = (0..n).map(|_| int(r)).collect();
    let strs: Vec<String> = (0..n).map(|_| q(&text(r, 4))).collect();
    let nest: Vec<String> = (0..n)
        .map(|_| format!("[{}]", (0..r.below(3)).map(|_| int(r)).collect::<Vec<_>>().join(", ")))
        .collect();
    let i = int(r);
    match r.below(8) {
        0 => format!(
            "fn main() -> [int?] {{ let xs: [int] = [{}]\nreturn [xs.get({i}), xs.first, xs.last] }}",
            ints.join(", ")
        ),
        1 => format!(
            "fn main() -> [String?] {{ let xs: [String] = [{}]\nreturn [xs.get({i}), xs.first, xs.last] }}",
            strs.join(", ")
        ),
        2 => format!(
            "fn main() -> [[int]] {{ let xs: [[int]] = [{}]\nreturn xs.reversed() + xs }}",
            nest.join(", ")
        ),
        3 => format!(
            "fn main() -> [(int, [int])] {{ let xs: [[int]] = [{}]\nreturn xs.indexed() }}",
            nest.join(", ")
        ),
        4 => format!(
            "fn main() -> [(int, String)] {{ let xs: [String] = [{}]\nreturn xs.indexed() }}",
            strs.join(", ")
        ),
        5 => format!(
            "fn main() -> [String] {{ let xs: [String] = [{}]\nreturn xs.reversed() }}",
            strs.join(", ")
        ),
        6 => format!(
            "fn main() -> [[int]?] {{ let xs: [[int]] = [{}]\nreturn [xs.get({i}), xs.first, xs.last] }}",
            nest.join(", ")
        ),
        _ => format!(
            "fn main() -> String {{ let xs: [String] = [{}]\nreturn xs.join({}) }}",
            strs.join(", "),
            q(&text(r, 3))
        ),
    }
}

#[test]
fn fuzz_lists_and_small_budgets() {
    use crate::run_common::*;
    let n: u64 = std::env::var("FUZZ87_N")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(300);
    let mut r = Rng(0xABCD_EF01_2345_6789);
    for _ in 0..n {
        let src = if r.below(3) == 0 {
            list_prog(&mut r)
        } else {
            prog(&mut r)
        };
        let full = format!("bench 1\n{src}\n");
        let c = bench_check::check_source(&full);
        assert!(c.ok(), "{src}: {:?}", c.diagnostics);
        let p = lowered(&c, "main").unwrap_or_else(|e| panic!("{src}: {e}"));
        for _ in 0..4 {
            let b = Budget {
                steps: [3, 8, 20, 60, 400_000][r.below(5) as usize],
                depth: 60,
                cells: [0, 1, 2, 3, 5, 8, 13, 21, 40, 100, 400_000][r.below(11) as usize],
            };
            let t = tree(&c, "main", Vec::new(), b);
            let l = lir_run(&c, &p, "main", Vec::new(), b).unwrap_or_else(|e| panic!("{src}: {e}"));
            assert!(
                agree_n(&t, &l),
                "{src} {b:?}\n  tree {}\n  lir  {}",
                account_n(&t),
                account_n(&l)
            );
        }
    }
}

#[test]
fn fuzz_units_with_lone_surrogates() {
    let mut r = Rng(0x5555_1234_9999_0001);
    for _ in 0..3000 {
        let u: Vec<String> = (0..r.below(7))
            .map(|_| {
                format!(
                    "{}",
                    [
                        0x41, 0xD800, 0xDBFF, 0xDC00, 0xDFFF, 0xD83D, 0xDE00, 0xFFFF, 0, 0xE000, 0x7FF, 0x800
                    ][r.below(12) as usize]
                )
            })
            .collect();
        let src = format!(
            "fn main() -> [String?] {{ let u: [u16] = [{}]\nlet s = String(units: u)\nreturn [s, String(units: u.reversed())] }}",
            u.join(", ")
        );
        same_program(&src, B);
    }
}
