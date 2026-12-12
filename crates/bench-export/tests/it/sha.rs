//! `c/hash.c`'s sha256 and its build: NIST's vectors, every length around a block, a long input split
//! many ways; warning-free under `-std=c11 -Wall -Wextra -Werror` (and `-pedantic`); no allocation and no
//! writable global.

use crate::cc::{compile, compilers, hash_c, scratch};
use std::io::Write;
use std::process::{Command, Stdio};

const MAIN: &str = r#"
#include <stdio.h>
#include "hash.h"
/* reads stdin; argv[1] is the chunk size the input is fed in */
int main(int argc, char **argv) {
  static uint8_t in[1 << 20];
  size_t n = fread(in, 1, sizeof in, stdin), chunk = argc > 1 ? (size_t)atoi(argv[1]) : n, i;
  uint8_t out[32];
  bh_sha s;
  bh_sha_init(&s);
  for (i = 0; i < n; i += chunk) bh_sha_update(&s, in + i, n - i < chunk ? n - i : chunk);
  bh_sha_final(&s, out);
  for (i = 0; i < 32; i++) printf("%02x", out[i]);
  printf("\n");
  return 0;
}
"#;

fn driver(exe: &str, flags: &[&str]) -> std::path::PathBuf {
    let dir = scratch("sha");
    let main = dir.join("main.c");
    std::fs::write(&main, format!("#include <stdlib.h>\n{MAIN}")).unwrap();
    let bin = dir.join("sha");
    // the driver includes <stdlib.h> for atoi: -Wall is still clean
    compile(exe, &[&main, &hash_c()], &bin, flags).unwrap_or_else(|e| panic!("{e}"));
    bin
}

fn run(bin: &std::path::Path, input: &[u8], chunk: Option<usize>) -> String {
    let mut cmd = Command::new(bin);
    if let Some(c) = chunk {
        cmd.arg(c.to_string());
    }
    let mut child = cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().expect("spawn");
    let mut stdin = child.stdin.take().expect("stdin");
    let data = input.to_vec();
    let t = std::thread::spawn(move || {
        let _ = stdin.write_all(&data);
    });
    let out = child.wait_with_output().expect("wait");
    t.join().unwrap();
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

#[test]
fn sha256_matches_the_nist_vectors_and_the_rust_digest_at_every_block_edge() {
    let Some((_, exe)) = compilers().into_iter().next() else {
        eprintln!("skipping: no C compiler");
        return;
    };
    let bin = driver(&exe, &["-O1"]);
    // FIPS 180-4 examples
    let cases: [(&[u8], &str); 3] = [
        (
            b"abc",
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        ),
        (b"", "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"),
        (
            b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq",
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1",
        ),
    ];
    for (input, want) in cases {
        assert_eq!(run(&bin, input, None), want, "{:?}", String::from_utf8_lossy(input));
    }
    // one million 'a'
    let million = vec![b'a'; 1_000_000];
    assert_eq!(
        run(&bin, &million, Some(997)),
        "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
    );
    // every length around the padding and block edges, fed whole and in odd chunks, against bench-base
    for n in (0..200).chain([255, 256, 257, 1000, 4095, 4096]) {
        let input: Vec<u8> = (0..n).map(|i| (i * 31 + 7) as u8).collect();
        let want = wb_base::sha256_hex(&input);
        assert_eq!(run(&bin, &input, None), want, "length {n}");
        assert_eq!(run(&bin, &input, Some(1 + n % 13)), want, "length {n} in chunks");
    }
}

#[test]
fn hash_c_is_warning_free_and_has_no_allocation_or_writable_global() {
    let found = compilers();
    if found.is_empty() {
        eprintln!("skipping: no C compiler");
        return;
    }
    if !found.iter().any(|c| c.0 == "gcc") {
        eprintln!("skipping the gcc cases: no gcc (a real one, not clang under that name) on PATH");
    }
    for (name, exe) in &found {
        for flags in [&["-O0"][..], &["-O2"], &["-O1", "-pedantic"]] {
            let dir = scratch("flags");
            let mut f = flags.to_vec();
            f.push("-c");
            compile(exe, &[&hash_c()], &dir.join("hash.o"), &f).unwrap_or_else(|e| panic!("{name} {flags:?}: {e}"));
        }
        // no allocator call, and no section a writable global would sit in
        let dir = scratch("asm");
        let asm = dir.join("hash.s");
        compile(exe, &[&hash_c()], &asm, &["-O1", "-S"]).unwrap_or_else(|e| panic!("{name}: {e}"));
        let text = std::fs::read_to_string(&asm).unwrap();
        for line in text.lines() {
            let l = line.trim();
            assert!(
                !(l.starts_with(".data") || l.starts_with(".bss") || l.starts_with(".comm") || l.contains("__DATA")),
                "{name}: a writable global in hash.c: {l}"
            );
            for call in ["malloc", "calloc", "realloc", "free"] {
                assert!(
                    !(l.starts_with("call") || l.starts_with("bl")) || !l.contains(call),
                    "{name}: hash.c calls the allocator: {l}"
                );
            }
        }
    }
}
