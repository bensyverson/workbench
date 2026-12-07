//! Review 64 fuzzer of the trap proof's list index: every random program the GPU lowering admits runs on the IR
//! interpreter without a trap, for every list length.

use bench_check::check_source;
use bench_gpu::*;
use bench_ir::lower as lower_ir;

struct Rng(u64);
impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }
    fn pick<'a>(&mut self, xs: &[&'a str]) -> &'a str {
        xs[self.below(xs.len() as u64) as usize]
    }
}

fn gen_body(r: &mut Rng, depth: u32, out: &mut String, loops: &mut Vec<&'static str>) {
    for _ in 0..1 + r.below(3) {
        let var = loops.last().copied();
        match r.below(14) {
            0..=4 if var.is_some() => {
                let v = var.unwrap_or("i");
                let l = r.pick(&["ds", "ds", "es"]);
                let ix = r.pick(&[
                    v, v, v, v, v, v, v, v, "0", "n", "VAR +% 1", "VAR -% 1", "VAR *% 2", "i +% j",
                ]);
                let ix = ix.replace("VAR", v);
                out.push_str(&format!("    s += {l}[{ix}].r\n"));
            }
            5..=7 if depth < 2 => {
                let v = ["i", "j"][loops.len().min(1)];
                let start = r.pick(&["0", "0", "0", "0", "1", "-1", "n", "es.count"]);
                let end = r.pick(&[
                    "ds.count",
                    "ds.count",
                    "ds.count",
                    "es.count",
                    "ds.count +% 1",
                    "ds.count -% 1",
                    "3",
                    "es.count +% ds.count",
                ]);
                out.push_str(&format!("  for {v} in {start} ..< {end} {{\n"));
                loops.push(v);
                gen_body(r, depth + 1, out, loops);
                loops.pop();
                out.push_str("  }\n");
            }
            8 => out.push_str("    ds = es\n"),
            9 => out.push_str("    es = [D(r: 9.0)]\n"),
            10 => out.push_str("    let ds = es\n    s += ds[0].r\n"),
            _ => out.push_str("    s += 1.0\n"),
        }
    }
}

#[test]
#[ignore = "prerelease"]
fn fuzz_admitted_list_indexes_never_trap() {
    let mut r = Rng(0x9e37_79b9_7f4a_7c15);
    let (mut admitted, mut programs, mut indexed) = (0, 0, 0);
    for _ in 0..12000 {
        let mut body = String::new();
        let mut loops = Vec::new();
        gen_body(&mut r, 0, &mut body, &mut loops);
        let src = format!(
            "fn f(n: int) -> f32 {{\n  var ds: [D max 4] = if n == 0 {{ [] }} else if n == 1 {{ [D(r: 1.0)] }} else if n == 2 {{ [D(r: 1.0), D(r: 2.0)] }} else {{ [D(r: 1.0), D(r: 2.0), D(r: 3.0)] }}\n  var es: [D max 4] = if n == 3 {{ [] }} else {{ [D(r: 5.0), D(r: 6.0)] }}\n  var s: f32 = 0.0\n{body}  return s\n}}\n"
        );
        let text = format!(
            "bench 1\nrecord D {{ r: f32 }}\n{src}\nfn p(uv: vec2f) -> vec4f {{\n  return vec4f(f(2), 0.0, 0.0, 1.0)\n}}\n"
        );
        let c = check_source(&text);
        if !c.ok() {
            continue;
        }
        programs += 1;
        let prog = lower_ir(&c, &["p"]).expect("lowers");
        let b = crate::common::Built { text, prog };
        if let Err(e) = lower(&b.prog, b.entry("p", 0)) {
            let _ = e;
            continue;
        }
        admitted += 1;
        indexed += usize::from(body.contains("[i]") || body.contains("[j]"));
        for n in 0..=4 {
            let b = &b;
            let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                b.ir_run(b.func("f"), vec![bench_rt::Val::Int(n)])
            }));
            assert!(ran.is_ok(), "ADMITTED but traps at n = {n}:\n{src}");
        }
    }
    println!("programs {programs}, admitted {admitted}, admitted with a counter index {indexed}");
    assert!(
        indexed > 30,
        "the fuzzer admits too few programs to mean anything: {admitted}"
    );
}
