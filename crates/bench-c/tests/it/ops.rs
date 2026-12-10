//! Every scalar operation at every type it takes, over edge values, as emitted C against `bench_lir::ops`,
//! the meaning the interpreter runs. One LIR function per operation; a host written here reads
//! `op a b` lines and prints the result bits.

use crate::cc::{self, Cc};
use crate::harness::canon;
use bench_c::{Options, emit};
use bench_lir::lir::*;
use bench_lir::ops;
use std::io::Write;
use std::process::{Command, Stdio};

use ScalarTy::{F32, F64, I32, I64};

const BIN: &[BinKind] = &[
    BinKind::Add,
    BinKind::Sub,
    BinKind::Mul,
    BinKind::DivS,
    BinKind::DivU,
    BinKind::RemS,
    BinKind::RemU,
    BinKind::And,
    BinKind::Or,
    BinKind::Xor,
    BinKind::Shl,
    BinKind::ShrS,
    BinKind::ShrU,
    BinKind::Rotl,
    BinKind::Rotr,
    BinKind::Eq,
    BinKind::Ne,
    BinKind::LtS,
    BinKind::LtU,
    BinKind::GtS,
    BinKind::GtU,
    BinKind::LeS,
    BinKind::LeU,
    BinKind::GeS,
    BinKind::GeU,
    BinKind::Div,
    BinKind::Min,
    BinKind::Max,
    BinKind::Copysign,
    BinKind::Lt,
    BinKind::Gt,
    BinKind::Le,
    BinKind::Ge,
];
const UN: &[UnKind] = &[
    UnKind::Eqz,
    UnKind::Clz,
    UnKind::Ctz,
    UnKind::Popcnt,
    UnKind::Neg,
    UnKind::Abs,
    UnKind::Sqrt,
    UnKind::Floor,
    UnKind::Ceil,
    UnKind::Trunc,
    UnKind::Nearest,
];

enum Kind {
    Bin(BinKind, ScalarTy),
    Un(UnKind, ScalarTy),
    Convert(ScalarTy, ScalarTy, bool),
    Reinterpret(ScalarTy),
}

fn samples(ty: ScalarTy) -> Vec<u64> {
    match ty {
        I32 => [
            0u32,
            1,
            2,
            3,
            31,
            32,
            33,
            0x7fff_ffff,
            0x8000_0000,
            0xffff_ffff,
            0xdead_beef,
            0x0000_ffff,
        ]
        .iter()
        .map(|v| u64::from(*v))
        .collect(),
        I64 => vec![
            0,
            1,
            2,
            63,
            64,
            65,
            0x7fff_ffff,
            0x8000_0000,
            0xffff_ffff,
            0x7fff_ffff_ffff_ffff,
            0x8000_0000_0000_0000,
            u64::MAX,
            0xdead_beef_cafe_f00d,
        ],
        F64 => [
            0.0,
            -0.0,
            1.5,
            -1.5,
            2.5,
            0.5,
            -0.5,
            3.0,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NAN,
            1e300,
            -1e300,
            2147483648.0,
            -2147483649.0,
            4294967296.5,
            9.3e18,
            -9.3e18,
            1.9e19,
            5e-324,
        ]
        .iter()
        .map(|v| v.to_bits())
        .collect(),
        F32 => [
            0.0f32,
            -0.0,
            1.5,
            -1.5,
            2.5,
            0.5,
            -0.5,
            3.0,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NAN,
            1e30,
            -1e30,
            2147483648.0,
            -2147483904.0,
            4294967296.0,
            9.3e18,
            1e-45,
        ]
        .iter()
        .map(|v| u64::from(v.to_bits()))
        .collect(),
    }
}

fn kinds() -> Vec<Kind> {
    let mut v = Vec::new();
    for ty in [I32, I64, F32, F64] {
        for k in BIN {
            if k.takes(ty) {
                v.push(Kind::Bin(*k, ty));
            }
        }
        for k in UN {
            let int = matches!(k, UnKind::Eqz | UnKind::Clz | UnKind::Ctz | UnKind::Popcnt);
            if int == ty.is_int() {
                v.push(Kind::Un(*k, ty));
            }
        }
        v.push(Kind::Reinterpret(ty));
    }
    for (from, to) in [
        (I64, I32),
        (I32, I64),
        (F64, I32),
        (F64, I64),
        (F32, I32),
        (F32, I64),
        (I32, F64),
        (I64, F64),
        (I32, F32),
        (I64, F32),
        (F64, F32),
        (F32, F64),
    ] {
        for signed in [true, false] {
            v.push(Kind::Convert(from, to, signed));
        }
    }
    v
}

fn signature(k: &Kind) -> (Vec<ScalarTy>, ScalarTy) {
    match k {
        Kind::Bin(b, t) => (vec![*t, *t], ops::bin_result(*b, *t)),
        Kind::Un(u, t) => (vec![*t], ops::un_result(*u, *t)),
        Kind::Convert(_, to, _) => (vec![convert_from(k)], *to),
        Kind::Reinterpret(t) => (vec![*t], ops::reinterpreted(*t)),
    }
}

fn convert_from(k: &Kind) -> ScalarTy {
    match k {
        Kind::Convert(from, _, _) => *from,
        _ => unreachable!(),
    }
}

fn op_of(k: &Kind) -> Op {
    let (a, b) = (Operand::Local(LocalId(0)), Operand::Local(LocalId(1)));
    match k {
        Kind::Bin(k, t) => Op::Bin(*k, *t, a, b),
        Kind::Un(k, t) => Op::Un(*k, *t, a),
        Kind::Convert(from, to, signed) => Op::Convert {
            from: *from,
            to: *to,
            signed: *signed,
            a,
        },
        Kind::Reinterpret(t) => Op::Reinterpret { from: *t, a },
    }
}

fn expect(k: &Kind, a: u64, b: u64) -> Option<u64> {
    match k {
        Kind::Bin(k, t) => ops::bin(*k, *t, a, b).ok(),
        Kind::Un(k, t) => ops::un(*k, *t, a).ok(),
        Kind::Convert(from, to, signed) => ops::convert(*from, *to, *signed, a).ok(),
        Kind::Reinterpret(t) => Some(match t {
            I32 => a & 0xffff_ffff,
            F32 => a & 0xffff_ffff,
            _ => a,
        }),
    }
}

fn load(ty: ScalarTy, e: &str) -> String {
    match ty {
        I32 => format!("(u32){e}"),
        I64 => e.to_string(),
        F32 => format!("f32_of_bits((u32){e})"),
        F64 => format!("f64_of_bits({e})"),
    }
}

fn store(ty: ScalarTy, e: &str) -> String {
    match ty {
        I32 | I64 => format!("(unsigned long long){e}"),
        F32 => format!("(unsigned long long)bits_of_f32({e})"),
        F64 => format!("(unsigned long long)bits_of_f64({e})"),
    }
}

fn run(cc: &Cc, flags: &[&str]) {
    let ks = kinds();
    let mut p = Program::default();
    for (i, k) in ks.iter().enumerate() {
        let (params, result) = signature(k);
        let mut b = FuncBuilder::new(&format!("op{i}"), &params, &[result], false);
        let r = b.let_(result, op_of(k));
        b.emit(Stmt::Return(vec![r.into()]));
        p.add_func(b.finish());
    }
    assert!(bench_lir::verify::verify(&p).is_empty());
    let em = emit(&p, &Options::default()).unwrap();
    let mut main = String::from(
        "\n#include <stdio.h>\nstatic Cx x;\nint main(void) {\n  unsigned long long i, a, b;\n  while (scanf(\"%llu %llx %llx\", &i, &a, &b) == 3) {\n    switch (i) {\n",
    );
    for (i, k) in ks.iter().enumerate() {
        let (params, result) = signature(k);
        let args: Vec<String> = params
            .iter()
            .zip(["a", "b"])
            .map(|(t, v)| format!(", {}", load(*t, v)))
            .collect();
        main.push_str(&format!(
            "    case {i}: printf(\"%llx\\n\", {}); break;\n",
            store(result, &format!("{}(&x{}).r0", em.functions[i].symbol, args.concat()))
        ));
    }
    main.push_str("    default: return 1;\n    }\n  }\n  (void)b; return 0;\n}\n");
    let dir = cc::scratch("ops");
    let src = dir.join("unit.c");
    std::fs::write(&src, format!("{}{}", em.c, main)).unwrap();
    let exe = dir.join("unit");
    cc::compile(cc, &[&src], &exe, flags).unwrap_or_else(|e| panic!("{} {flags:?}: {e}", cc.name));
    let mut input = String::new();
    let mut want = Vec::new();
    for (i, k) in ks.iter().enumerate() {
        let (params, result) = signature(k);
        let sa = samples(params[0]);
        let sb = if params.len() == 2 { samples(params[1]) } else { vec![0] };
        for a in &sa {
            for b in &sb {
                if let Some(v) = expect(k, *a, *b) {
                    input.push_str(&format!("{i} {a:x} {b:x}\n"));
                    want.push((i, *a, *b, canon(v, result)));
                }
            }
        }
    }
    let mut child = Command::new(&exe)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    // write on a thread: the child's output fills its pipe before all the input is in
    let mut stdin = child.stdin.take().unwrap();
    let writer = std::thread::spawn(move || stdin.write_all(input.as_bytes()).unwrap());
    let out = child.wait_with_output().unwrap();
    writer.join().unwrap();
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    let got: Vec<&str> = text.lines().collect();
    assert_eq!(got.len(), want.len());
    for (g, (i, a, b, w)) in got.iter().zip(&want) {
        let (_, result) = signature(&ks[*i]);
        let g = canon(u64::from_str_radix(g, 16).unwrap(), result);
        assert_eq!(g, *w, "{} {flags:?} op {i} {a:x} {b:x}", cc.name);
    }
    assert!(want.len() > 5000, "{} cases", want.len());
    let _ = std::fs::remove_dir_all(dir);
}

fn every(flags: &[&str]) {
    for cc in cc::compilers() {
        run(&cc, flags);
    }
}

#[test]
fn every_scalar_operation_matches_ops_at_o0() {
    every(&["-O0"]);
}

#[test]
fn every_scalar_operation_matches_ops_at_o2() {
    every(&["-O2"]);
}

#[test]
fn every_scalar_operation_is_free_of_undefined_behavior() {
    // clang's sanitizers, including its checks of implicit integer conversions and shifts
    every(&[
        "-O1",
        "-fsanitize=undefined,float-cast-overflow,implicit-conversion,address",
        "-fno-sanitize-recover=all",
        "-fno-sanitize=implicit-integer-sign-change,implicit-unsigned-integer-truncation,implicit-signed-integer-truncation",
    ]);
}
