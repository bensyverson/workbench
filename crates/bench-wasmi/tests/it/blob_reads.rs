//! A `Blob`'s reads on the compiled engine (bench/HOST.md `[host.blob-read]`): the same value as bench-eval, compiled.

use crate::common::ask;
use bench_rt::blob;

#[test]
fn a_blobs_reads_compile_and_agree_with_bench_eval() {
    let (hash, size) = blob::put(b"hello".to_vec());
    let arg = format!(r#"{{"size": {size}, "hash": "{hash}"}}"#);
    let main = |body: &str, ret: &str| {
        format!("bench 1\nuse host {{ Blob, asBytes, window, asText }}\nfn f(b: Blob) -> {ret} {{ {body} }}")
    };
    for (body, ret) in [
        ("var s = 0\nfor x in b.asBytes() { s += int(x) }\nreturn s", "int"),
        ("return b.window(1, 3)", "Bytes"),
        ("return b.window(4, 10).count + b.window(9, 1).count", "int"),
        ("return b.asText() ?? \"no\"", "String"),
        ("return b.size", "i64"),
    ] {
        let got = ask(&main(body, ret), "f", &format!("\"args\": [{arg}]"));
        assert!(got.starts_with("ok compiled"), "{body}\n{got}");
    }
}

#[test]
fn a_blobs_read_edges_agree_with_bench_eval() {
    let bytes: [&[u8]; 5] = [b"", b"hello", b"\xEF\xBB\xBFhi", b"\xFF\xFEA", b"\xC3\xA9 caf\xC3\xA9"];
    let main = |body: &str, ret: &str| {
        format!("bench 1\nuse host {{ Blob, asBytes, window, asText }}\nfn f(b: Blob) -> {ret} {{ {body} }}")
    };
    for raw in bytes {
        let (hash, size) = blob::put(raw.to_vec());
        let arg = format!(r#"{{"size": {size}, "hash": "{hash}"}}"#);
        for (body, ret) in [
            ("return b.asBytes()", "Bytes"),
            ("return b.window(-1, 3)", "Bytes"),
            ("return b.window(0, 0)", "Bytes"),
            ("return b.window(0, -4)", "Bytes"),
            ("return b.window(2, 2147483647)", "Bytes"),
            ("return b.window(9223372036854775807, 5)", "Bytes"),
            ("return b.window(-9223372036854775807, 5)", "Bytes"),
            ("return b.window(b.size, 1)", "Bytes"),
            ("return b.asText()", "String?"),
            ("return b.asText() ?? \"none\"", "String"),
            ("return b.size", "i64"),
        ] {
            let got = ask(&main(body, ret), "f", &format!("\"args\": [{arg}]"));
            assert!(got.starts_with("ok compiled"), "{raw:?} {body}\n{got}");
        }
    }
}
