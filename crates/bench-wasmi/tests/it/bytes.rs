//! Packed `Bytes` on the compiled engine: the accessors, setters, `fill`, `copy` and the cell rule
//! (one per 16 bytes) must give bench-eval's value or trap, place and counts, on the budget and
//! with each of steps, depth and cells cut one short, and must run compiled
//! (`crates/bench-lir/tests/it/bytes_packed.rs` holds the same cases for the tree, IR and LIR).

use crate::common::ask;

fn compiled(src: &str) {
    let got = ask(src, "main", "");
    assert!(got.starts_with("ok compiled"), "{src}\n{got}");
}

#[test]
fn accessors_setters_fill_and_copy_agree_with_bench_eval() {
    for src in [
        "bench 1\nfn main() -> u32 { let b = Bytes([1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12])\nreturn b.u32le(1) + b.u32be(2) }",
        "bench 1\nfn main() -> f64 { let b = Bytes([0, 0, 0, 0, 0, 0, 240, 63])\nreturn b.f64le(0) }",
        "bench 1\nfn main() -> f32 { let b = Bytes([0, 0, 192, 63])\nreturn b.f32le(0) + b.f32be(0) }",
        "bench 1\nfn main() -> int { let b = Bytes([255, 255, 255, 255, 128, 0, 0, 0])\nreturn b.i32le(0) + b.i32be(4) }",
        "bench 1\nfn main() -> Bytes { var b = Bytes(count: 24)\nb.setU16le(0, 65535)\nb.setU32be(2, 305419896)\nb.setI32le(6, -2)\nb.setF32le(10, 1.5)\nb.setF64be(14, -0.1)\nreturn b }",
        "bench 1\nfn main() -> Bytes { var b = Bytes(count: 12)\nb.fill(7, 2, 9)\nb.copy(from: Bytes([1, 2, 3]), at: 9)\nb.fill(1, 11)\nreturn b }",
        "bench 1\nfn main() -> u32 { var img = Bytes(count: 4 * 100)\nvar i = 0\nwhile i < img.count { img.setU32le(i, u32(i) * 3)\ni += 4 }\nvar s: u32 = 0\ni = 0\nwhile i < img.count { s = s +% img.u32le(i)\ni += 4 }\nreturn s }",
    ] {
        compiled(src);
    }
}

#[test]
fn traps_and_cells_agree_with_bench_eval() {
    for src in [
        "bench 1\nfn main() -> u32 { let b = Bytes([1, 2, 3, 4])\nreturn b.u32le(1) }",
        "bench 1\nfn main() -> u16 { let b = Bytes([1, 2, 3, 4])\nreturn b.u16be(-1) }",
        "bench 1\nfn main() -> Bytes { var b = Bytes([1, 2, 3, 4])\nb.setF64le(0, 1.0)\nreturn b }",
        "bench 1\nfn main() -> Bytes { var b = Bytes(count: 4)\nb.fill(1, 3, 2)\nreturn b }",
        "bench 1\nfn main() -> Bytes { var b = Bytes(count: 4)\nb.copy(from: Bytes(count: 3), at: 2)\nreturn b }",
        "bench 1\nfn main() -> int { let b = Bytes(count: 1000)\nreturn b.count }",
        "bench 1\nfn main() -> int { let b = Bytes(count: 100)\nreturn (b + b.slice(10, 40)).count + b.reversed().count }",
        "bench 1\nfn main() -> int { let b = Bytes(count: 100)\nreturn b.filter((x) => x == 0).count + b.sorted((p, q) => p < q).count }",
        "bench 1\nfn main() -> int { var b = Bytes(count: 20)\nb.push(1)\nb.push(2)\nreturn b.count + \"héllo\".utf8.count }",
    ] {
        compiled(src);
    }
}

/// `[u8] == Bytes` compares (`[decide.bytes-lists]`) on the compiled engine, in both orders and
/// with `!=`, past and at unequal lengths, empty, nested in lists and tuples, and against an
/// optional; maps whose keys differ in form compare by content too.
#[test]
fn bytes_and_u8_lists_compare_on_the_compiled_engine() {
    for src in [
        "bench 1\nfn main() -> (bool, bool, bool) { let a: [u8] = [1, 2, 3]\nlet b = Bytes([1, 2, 3])\nreturn (a == b, b == a, a != b) }",
        "bench 1\nfn main() -> (bool, bool, bool) { let a: [u8] = [1, 2, 3, 4]\nlet b = Bytes([1, 2, 3])\nreturn (a == b, b == a, a != b) }",
        "bench 1\nfn main() -> (bool, bool) { let a: [u8] = List(300, (i) => u8(i % 256))\nlet b = Bytes(List(300, (i) => u8(i % 256)))\nlet c = Bytes(List(300, (i) => u8((i + 1) % 256)))\nreturn (a == b, a == c) }",
        "bench 1\nfn main() -> (bool, bool) { let a: [u8] = []\nlet b = Bytes(count: 0)\nreturn (a == b, b == a) }",
        "bench 1\nfn main() -> (bool, bool) { let a: [[u8]] = [[1, 2], [3]]\nlet b: [Bytes] = [Bytes([1, 2]), Bytes([3])]\nreturn (a == b, b == a) }",
        "bench 1\nfn main() -> (bool, bool) { let a: ([u8], int) = ([1, 2], 3)\nlet b: (Bytes, int) = (Bytes([1, 2]), 3)\nreturn (a == b, a != b) }",
        "bench 1\nfn main() -> bool { var a: [u8 max 5] = [1, 2, 3]\nlet b = Bytes([1, 2, 3])\nreturn a == b }",
        "bench 1\nfn main() -> (bool, bool, bool, bool) { let a: [u8]? = [1, 2]\nlet b = Bytes([1, 2])\nlet c: [u8]? = none\nlet d: Bytes? = b\nreturn (a == b, b == a, c == b, a == d) }",
        "bench 1\nfn main() -> (bool, bool) { let a: [int: [u8]] = [1: [2, 3], 4: [5]]\nlet b: [int: Bytes] = [1: Bytes([2, 3]), 4: Bytes([5])]\nlet c: [int: Bytes] = [1: Bytes([2, 3]), 4: Bytes([6])]\nreturn (a == b, a == c) }",
        "bench 1\nfn main() -> bool { let a: [[u8]: int] = [[1]: 2]\nlet b: [Bytes: int] = [Bytes([1]): 2]\nreturn a == b }",
    ] {
        compiled(src);
    }
}
