//! Generated scalar programs over `int`, `u32` and `f32`, held to the IR interpreter bit for bit.
//! The generator only writes what the GPU takes (wrapping operators, no integer division, no
//! float-to-int), from a fixed seed, so a failure names the program that reproduces it.

use crate::lir_interp::V;
use crate::scalar::rig;

struct Gen(u64);

impl Gen {
    fn next(&mut self) -> u64 {
        // xorshift64*
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 11
    }
    fn pick(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    fn int(&mut self, d: u32) -> String {
        if d == 0 {
            return ["a", "b", "a", "b", "7", "(-3)", "255"][self.pick(7)].to_string();
        }
        let (x, y) = (self.int(d - 1), self.int(d - 1));
        match self.pick(13) {
            0 => format!("({x} +% {y})"),
            1 => format!("({x} -% {y})"),
            2 => format!("({x} *% {y})"),
            3 => format!("({x} & {y})"),
            4 => format!("({x} | {y})"),
            5 => format!("({x} ^ {y})"),
            6 => format!("(~{x})"),
            7 => format!("({x} << {y})"),
            8 => format!("({x} >> {y})"),
            9 => format!("min({x}, {y})"),
            10 => format!("max({x}, {y})"),
            11 => format!("(if {} {{ {x} }} else {{ {y} }})", self.cond(d - 1)),
            _ => x,
        }
    }

    fn uint(&mut self, d: u32) -> String {
        if d == 0 {
            return ["u", "v", "u", "(v ^ 3)", "(u +% 7)"][self.pick(5)].to_string();
        }
        let (x, y) = (self.uint(d - 1), self.uint(d - 1));
        let c = self.int(d - 1);
        match self.pick(13) {
            0 => format!("({x} +% {y})"),
            1 => format!("({x} -% {y})"),
            2 => format!("({x} *% {y})"),
            3 => format!("({x} & {y})"),
            4 => format!("({x} | {y})"),
            5 => format!("({x} ^ {y})"),
            6 => format!("(~{x})"),
            7 => format!("({x} << {c})"),
            8 => format!("({x} >> {c})"),
            9 => format!("min({x}, {y})"),
            10 => format!("max({x}, {y})"),
            11 => format!("(if {} {{ {x} }} else {{ {y} }})", self.cond(d - 1)),
            _ => x,
        }
    }

    fn float(&mut self, d: u32) -> String {
        if d == 0 {
            return ["x", "y", "x", "f32(0.5)", "f32(1.25)", "f32(3.0)", "f32(0.1)"][self.pick(7)].to_string();
        }
        let (x, y) = (self.float(d - 1), self.float(d - 1));
        match self.pick(24) {
            0 => format!("({x} + {y})"),
            1 => format!("({x} - {y})"),
            2 => format!("({x} * {y})"),
            3 => format!("({x} / {y})"),
            4 => format!("(-{x})"),
            5 => format!("sin({x})"),
            6 => format!("cos({x})"),
            7 => format!("sqrt({x})"),
            8 => format!("abs({x})"),
            9 => format!("floor({x})"),
            10 => format!("ceil({x})"),
            11 => format!("trunc({x})"),
            12 => format!("sign({x})"),
            13 => format!("roundHalfUp({x})"),
            14 => format!("roundHalfAway({x})"),
            15 => format!("roundHalfEven({x})"),
            16 => format!("atan2({x}, {y})"),
            17 => format!("pow({x}, {y})"),
            18 => format!("hypot({x}, {y})"),
            19 => format!("min({x}, {y})"),
            20 => format!("max({x}, {y})"),
            21 => format!("mix({x}, {y}, {})", self.float(d - 1)),
            22 => format!(
                "f32({})",
                if self.pick(2) == 0 {
                    self.int(d - 1)
                } else {
                    self.uint(d - 1)
                }
            ),
            _ => format!("(if {} {{ {x} }} else {{ {y} }})", self.cond(d - 1)),
        }
    }

    fn cond(&mut self, d: u32) -> String {
        let d = d.min(2);
        match self.pick(8) {
            0 => format!("({} < {})", self.int(d), self.int(d)),
            1 => format!("({} >= {})", self.uint(d), self.uint(d)),
            2 => format!("({} < {})", self.float(d), self.float(d)),
            3 => format!("({} == {})", self.float(d), self.float(d)),
            4 => format!(
                "({} && {})",
                self.cond(d.saturating_sub(1)),
                self.cond(d.saturating_sub(1))
            ),
            5 => format!(
                "({} || {})",
                self.cond(d.saturating_sub(1)),
                self.cond(d.saturating_sub(1))
            ),
            6 => format!("(!{})", self.cond(d.saturating_sub(1))),
            _ => format!("({} != {})", self.int(d), self.int(d)),
        }
    }

    /// One function `g<n>` and the type it returns.
    fn function(&mut self, n: usize) -> (String, &'static str) {
        let head = |t: &str| format!("fn g{n}(a: int, b: int, u: u32, v: u32, x: f32, y: f32) -> {t}");
        let d = 3;
        match self.pick(5) {
            0 => (format!("{} {{ return {} }}", head("f32"), self.float(d)), "f32"),
            1 => (format!("{} {{ return {} }}", head("int"), self.int(d)), "int"),
            2 => (format!("{} {{ return {} }}", head("u32"), self.uint(d)), "u32"),
            _ => {
                let t = ["f32", "int", "u32"][self.pick(3)];
                let result = match t {
                    "f32" => "acc + f32(n) + f32(m)",
                    "int" => "n",
                    _ => "m",
                };
                let body = format!(
                    "  var acc: f32 = {}
  var n: int = {}
  var m: u32 = {}
  for k in 0 ..< 4 {{
    if {} {{ acc = acc + {} }} else {{ n = n +% {} }}
    if {} {{ continue }}
    m = m ^ {}
    if {} {{ break }}
    acc = acc * f32(k)
  }}
  return {result}",
                    self.float(2),
                    self.int(2),
                    self.uint(2),
                    self.cond(2),
                    self.float(2),
                    self.int(2),
                    self.cond(2),
                    self.uint(2),
                    self.cond(2),
                );
                (
                    format!("{} {{\n{body}\n}}", head(t)),
                    if t == "f32" {
                        "f32"
                    } else if t == "int" {
                        "int"
                    } else {
                        "u32"
                    },
                )
            }
        }
    }
}

fn inputs(g: &mut Gen) -> Vec<Vec<V>> {
    let ints = [0, 1, -1, 5, 33, -77, 1 << 20, i32::MAX, i32::MIN];
    let uints = [0u32, 1, 2, 31, 0xffff, 0xdead_beef, u32::MAX];
    let floats = [0.0f32, -0.0, 0.5, -1.5, 2.0, 3.7, 100.25, -1e-3, f32::NAN];
    (0..6)
        .map(|_| {
            vec![
                V::I(ints[g.pick(ints.len())]),
                V::I(ints[g.pick(ints.len())]),
                V::U(uints[g.pick(uints.len())]),
                V::U(uints[g.pick(uints.len())]),
                V::F(floats[g.pick(floats.len())]),
                V::F(floats[g.pick(floats.len())]),
            ]
        })
        .collect()
}

#[test]
fn generated_scalar_programs_agree_with_the_ir_interpreter() {
    let mut g = Gen(0x9e37_79b9_7f4a_7c15);
    let mut count = 0;
    for _ in 0..60 {
        let mut src = String::new();
        let mut calls = Vec::new();
        for n in 0..8 {
            let (text, ty) = g.function(n);
            src.push_str(&text);
            src.push('\n');
            let call = format!("g{n}(1, 2, 3, 4, 0.5, 1.5)");
            calls.push(if ty == "f32" { call } else { format!("f32({call})") });
        }
        let reach = format!("let s = {}\nreturn vec4f(s, 0.0, 0.0, 1.0)", calls.join(" + "));
        let r = rig(&src, &reach);
        for n in 0..8 {
            for args in inputs(&mut g) {
                r.agree(&format!("g{n}"), &args);
            }
            count += 1;
        }
    }
    assert_eq!(count, 480);
}
