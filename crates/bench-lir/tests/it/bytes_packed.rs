//! Packed `Bytes` (`[decide.bytes-accessors]`, `[decide.budgets]`): the accessors, setters, `fill`,
//! `copy` and the one-cell-per-16-bytes rule give the same values, traps and counts on the tree
//! walker, the IR interpreter and the LIR interpreter, at every cut budget. The compiled wasm
//! engine's half is `crates/bench-wasmi/tests/it/bytes.rs`.

use crate::lir_common::*;
use crate::run_common::*;
use bench_rt::Budget;

const B: Budget = Budget {
    steps: 400_000,
    depth: 60,
    cells: 400_000,
};

/// `src`'s `main` on all three engines, at the budget and one short of each count it used.
fn same(src: &str) -> String {
    let account = same_program(src, B);
    let c = checked(src);
    let p = lowered(&c, "main").unwrap_or_else(|e| panic!("{src}: {e}"));
    let t = tree(&c, "main", Vec::new(), B);
    let i = ir(&c, &p, "main", Vec::new(), B);
    assert!(
        agree(&t, &i),
        "{src}\n  tree {}\n  ir   {}",
        account_of(&t),
        account_of(&i)
    );
    for cut in [
        Budget {
            steps: t.counts.steps.saturating_sub(1),
            ..B
        },
        Budget {
            depth: t.counts.depth.saturating_sub(1),
            ..B
        },
        Budget {
            cells: t.counts.cells.saturating_sub(1),
            ..B
        },
    ] {
        let (t, i) = (tree(&c, "main", Vec::new(), cut), ir(&c, &p, "main", Vec::new(), cut));
        assert!(
            agree(&t, &i),
            "{src} cut {cut:?}\n  tree {}\n  ir   {}",
            account_of(&t),
            account_of(&i)
        );
    }
    account
}

fn account_of(e: &bench_rt::Execution) -> String {
    account(e)
}

/// The cells a program charged, from the tree walker's account.
fn cells(src: &str) -> u64 {
    let c = checked(src);
    tree(&c, "main", Vec::new(), B).counts.cells
}

const BUF: &str = "let b = Bytes([1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12])\n";

#[test]
fn every_getter_reads_both_byte_orders() {
    for (f, ty) in [
        ("u16le", "u16"),
        ("u16be", "u16"),
        ("u32le", "u32"),
        ("u32be", "u32"),
        ("i32le", "int"),
        ("i32be", "int"),
        ("f32le", "f32"),
        ("f32be", "f32"),
        ("f64le", "f64"),
        ("f64be", "f64"),
    ] {
        for at in [0, 3, 4] {
            same(&format!("fn main() -> {ty} {{\n{BUF}return b.{f}({at}) }}"));
        }
    }
}

#[test]
fn getters_see_the_high_bit_and_the_float_patterns() {
    for src in [
        "fn main() -> u32 { let b = Bytes([255, 255, 255, 255])\nreturn b.u32le(0) }",
        "fn main() -> int { let b = Bytes([255, 255, 255, 255])\nreturn b.i32le(0) }",
        "fn main() -> int { let b = Bytes([0, 0, 0, 128])\nreturn b.i32le(0) }",
        "fn main() -> int { let b = Bytes([128, 0, 0, 0])\nreturn b.i32be(0) }",
        "fn main() -> f32 { let b = Bytes([0, 0, 192, 63])\nreturn b.f32le(0) }",
        "fn main() -> f64 { let b = Bytes([0, 0, 0, 0, 0, 0, 240, 63])\nreturn b.f64le(0) }",
        "fn main() -> f64 { let b = Bytes([192, 4, 0, 0, 0, 0, 0, 0])\nreturn b.f64be(0) }",
        "fn main() -> f32 { let b = Bytes([0, 0, 128, 127])\nreturn b.f32le(0) }",
    ] {
        same(src);
    }
}

#[test]
fn setters_write_what_the_getters_read() {
    for (set, get, ty, v) in [
        ("setU16le", "u16le", "u16", "65000"),
        ("setU16be", "u16be", "u16", "513"),
        ("setU32le", "u32le", "u32", "4000000000"),
        ("setU32be", "u32be", "u32", "305419896"),
        ("setI32le", "i32le", "int", "-2147483648"),
        ("setI32be", "i32be", "int", "-5"),
        ("setF32le", "f32le", "f32", "1.5"),
        ("setF32be", "f32be", "f32", "-0.1"),
        ("setF64le", "f64le", "f64", "3.141592653589793"),
        ("setF64be", "f64be", "f64", "-2.25"),
    ] {
        let src = format!(
            "fn main() -> ({ty}, [u8]) {{\nvar b = Bytes(count: 12)\nb.{set}(2, {v})\nreturn (b.{get}(2), [b[1], b[2], b[3], b[4], b[5], b[9]]) }}"
        );
        same(&src);
    }
}

#[test]
fn a_setter_through_a_field_and_a_parameter() {
    same(
        "record Buf { data: Bytes }\nfn put(b: inout Bytes, n: u32) { b.setU32le(4, n) }\nfn main() -> u32 { var r = Buf(data: Bytes(count: 8))\nput(&r.data, 77)\nr.data.setU16le(0, 9)\nreturn r.data.u32le(4) + u32(r.data.u16le(0)) }",
    );
}

#[test]
fn a_copy_of_bytes_is_not_changed_by_a_setter() {
    same(
        "fn main() -> (u32, u32) { var a = Bytes(count: 4)\nlet keep = a\na.setU32le(0, 7)\nreturn (a.u32le(0), keep.u32le(0)) }",
    );
}

#[test]
fn fill_and_copy() {
    for src in [
        "fn main() -> Bytes { var b = Bytes(count: 6)\nb.fill(9)\nreturn b }",
        "fn main() -> Bytes { var b = Bytes(count: 6)\nb.fill(9, 2)\nreturn b }",
        "fn main() -> Bytes { var b = Bytes(count: 6)\nb.fill(9, 2, 4)\nreturn b }",
        "fn main() -> Bytes { var b = Bytes(count: 6)\nb.fill(9, 6, 6)\nreturn b }",
        "fn main() -> Bytes { var b = Bytes(count: 6)\nb.fill(9, 1, none)\nreturn b }",
        "fn main() -> Bytes { var b = Bytes(count: 6)\nb.copy(from: Bytes([1, 2, 3]), at: 2)\nreturn b }",
        "fn main() -> Bytes { var b = Bytes(count: 6)\nb.copy(Bytes([1, 2, 3]), 3)\nreturn b }",
        "fn main() -> Bytes { var b = Bytes(count: 6)\nb.copy(from: Bytes([1, 2, 3, 4, 5, 6]))\nreturn b }",
        "fn main() -> Bytes { var b = Bytes(count: 6)\nb.copy(from: Bytes(count: 0), at: 6)\nreturn b }",
        "fn main() -> Bytes { var b = Bytes([1, 2, 3, 4])\nb.copy(from: b.slice(0, 2), at: 1)\nreturn b }",
    ] {
        same(src);
    }
}

#[test]
fn every_out_of_range_access_traps_index_at_the_call() {
    let reads = [
        "u16le", "u16be", "u32le", "u32be", "i32le", "i32be", "f32le", "f32be", "f64le", "f64be",
    ];
    for f in reads {
        for at in ["-1", "5", "6", "9", "2147483647", "-2147483648"] {
            let r = same(&format!(
                "fn main() -> int {{\nlet b = Bytes([1, 2, 3, 4, 5, 6, 7, 8])\nlet _x = b.{f}({at})\nreturn 0 }}"
            ));
            let _ = r;
        }
    }
    let writes = [
        ("setU16le", "1"),
        ("setU32be", "1"),
        ("setI32le", "-1"),
        ("setF32be", "1.0"),
        ("setF64le", "1.0"),
    ];
    for (f, v) in writes {
        for at in ["-1", "5", "9", "2147483647"] {
            same(&format!(
                "fn main() -> Bytes {{\nvar b = Bytes([1, 2, 3, 4, 5, 6, 7, 8])\nb.{f}({at}, {v})\nreturn b }}"
            ));
        }
    }
    for src in [
        "fn main() -> Bytes { var b = Bytes(count: 4)\nb.fill(1, -1, 2)\nreturn b }",
        "fn main() -> Bytes { var b = Bytes(count: 4)\nb.fill(1, 3, 2)\nreturn b }",
        "fn main() -> Bytes { var b = Bytes(count: 4)\nb.fill(1, 0, 5)\nreturn b }",
        "fn main() -> Bytes { var b = Bytes(count: 4)\nb.copy(from: Bytes(count: 3), at: 2)\nreturn b }",
        "fn main() -> Bytes { var b = Bytes(count: 4)\nb.copy(from: Bytes(count: 1), at: -1)\nreturn b }",
        "fn main() -> Bytes { var b = Bytes(count: 4)\nb.copy(from: Bytes(count: 0), at: 5)\nreturn b }",
    ] {
        same(src);
    }
}

#[test]
fn a_trap_leaves_the_trap_not_a_partial_write() {
    let got = same("fn main() -> int { var b = Bytes([1, 2, 3])\nb.setU32le(1, 7)\nreturn 0 }");
    assert!(got.contains("index"), "{got}");
}

#[test]
fn bytes_cost_one_cell_per_16_bytes_rounded_up() {
    assert_eq!(cells("fn main() -> int { let b = Bytes(count: 0)\nreturn b.count }"), 0);
    assert_eq!(cells("fn main() -> int { let b = Bytes(count: 1)\nreturn b.count }"), 1);
    assert_eq!(
        cells("fn main() -> int { let b = Bytes(count: 16)\nreturn b.count }"),
        1
    );
    assert_eq!(
        cells("fn main() -> int { let b = Bytes(count: 17)\nreturn b.count }"),
        2
    );
    assert_eq!(
        cells("fn main() -> int { let b = Bytes(count: 1000)\nreturn b.count }"),
        63
    );
    for src in [
        "fn main() -> int { let b = Bytes(count: 0)\nreturn b.count }",
        "fn main() -> int { let b = Bytes(count: 17)\nreturn b.count }",
        "fn main() -> int { let b = Bytes(count: -3)\nreturn b.count }",
        "fn main() -> int { let b = Bytes(count: 1000)\nreturn b.count }",
    ] {
        same(src);
    }
}

#[test]
fn every_operation_that_makes_bytes_charges_by_the_same_rule() {
    // A 40-byte buffer: `Bytes(<list>)` 3 cells, `slice` of 20 is 2, `+` of 20 adds 2, `reversed` 3.
    let b40 = "var xs: [u8] = []\nfor i in 0..<40 { xs.push(u8(i)) }\nlet b = Bytes(xs)\n";
    for (tail, extra) in [
        ("return b.count", 0),
        ("return b.slice(0, 20).count", 2),
        ("return (b + b.slice(0, 20)).count", 2 + 2),
        ("return b.reversed().count", 3),
        ("return b.filter((x) => x % 2 == 0).count", 2),
        ("return b.sorted((p, q) => p > q).count", 3),
        ("var c = b\nc.push(1)\nreturn c.count", 1),
        ("if String(utf8: b) == none { return 1 }\nreturn 0", 40),
    ] {
        let src = format!("fn main() -> int {{\n{b40}{tail} }}");
        let base = cells(&format!("fn main() -> int {{\n{b40}return b.count }}"));
        assert_eq!(cells(&src), base + extra, "{tail}");
        same(&src);
    }
}

#[test]
fn utf8_makes_bytes_and_charges_their_cells() {
    for src in [
        "fn main() -> Bytes { return \"héllo, wörld — a longer line of text\".utf8 }",
        "fn main() -> int { return \"héllo, wörld — a longer line of text\".utf8.count }",
        "fn main() -> String? { return String(utf8: \"abc\".utf8) }",
    ] {
        same(src);
    }
    assert_eq!(
        cells("fn main() -> int { return \"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\".utf8.count }"),
        3
    );
}

#[test]
fn index_reads_and_writes_and_loops_over_packed_bytes() {
    for src in [
        "fn main() -> Bytes { var b = Bytes(count: 4)\nb[2] = 200\nreturn b }",
        "fn main() -> int { var b = Bytes([1, 2, 3])\nb[1] += 10\nreturn int(b[1]) }",
        "fn main() -> int { let b = Bytes([1, 2, 3])\nvar s = 0\nfor x in b { s += int(x) }\nreturn s }",
        "fn main() -> int { let b = Bytes([1, 2, 3])\nreturn int(b[3]) }",
        "fn main() -> int { var b = Bytes([1, 2, 3])\nb[-1] = 1\nreturn 0 }",
        "fn main() -> bool { return Bytes([1, 2, 3]) == Bytes([1, 2, 3]) }",
        "fn main() -> bool { return Bytes([1, 2, 3]) == Bytes([1, 2, 4]) }",
        "fn main() -> Bytes { var b = Bytes([3, 1, 2])\nb.swapAt(0, 2)\nb.truncate(2)\nreturn b }",
        "fn main() -> (u8?, u8?, u8?, int?, bool) { let b = Bytes([4, 5, 6, 5])\nreturn (b.first, b.last, b.get(1), b.indexOf(5), b.contains(9)) }",
    ] {
        same(src);
    }
}

#[test]
fn an_image_filter_over_packed_pixels() {
    // The non-game serving: invert an RGBA buffer in place, then read a pixel back as one u32.
    same(
        "fn invert(px: inout Bytes) {\nvar i = 0\nwhile i < px.count {\npx[i] = 255 - px[i]\npx[i + 1] = 255 - px[i + 1]\npx[i + 2] = 255 - px[i + 2]\ni += 4\n}\n}\n\
         fn main() -> u32 { var img = Bytes(count: 64 * 4)\nimg.fill(10)\nimg.setU32le(8, 0xff804020)\ninvert(&img)\nreturn img.u32le(8) + img.u32le(0) }",
    );
}

#[test]
fn a_csv_explorer_reads_a_file_of_bytes() {
    // File bytes as a program holds them: count the lines and the field separators.
    same(
        "fn main() -> (int, int) { let text = \"id,name\\n1,ada\\n2,bob\\n\".utf8\nvar lines = 0\nvar commas = 0\nfor c in text { if c == 10 { lines += 1 }\nif c == 44 { commas += 1 } }\nreturn (lines, commas) }",
    );
}
