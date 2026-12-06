// The stale-wasm check's idea of "the sources the wasm builds from" (review 54d, F4).
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, utimesSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import test from "node:test";
import { newestSource } from "./harness.mjs";

/** A workspace of old files; `touch` makes one newer, and returns its time. */
function fixture() {
  const dir = mkdtempSync(`${tmpdir()}/bench-wasm-check-newest-`);
  const at = (rel, secs) => {
    const p = `${dir}/${rel}`;
    mkdirSync(p.slice(0, p.lastIndexOf("/")), { recursive: true });
    writeFileSync(p, "");
    utimesSync(p, secs, secs);
  };
  for (const f of ["Cargo.toml", "Cargo.lock", "rust-toolchain.toml", ".cargo/config.toml", "crates/c/Cargo.toml", "crates/c/src/lib.rs"]) at(f, 1000);
  return { dir, at };
}

test("a root Cargo.toml or rust-toolchain.toml edit makes the wasm stale", () => {
  for (const f of ["Cargo.toml", "rust-toolchain.toml"]) {
    const { dir, at } = fixture();
    at(f, 2000);
    assert.equal(newestSource(dir), 2000 * 1000, f);
  }
});

test("a tests folder inside src is source; a crate's own tests folder is not", () => {
  const a = fixture();
  a.at("crates/c/src/tests/mod.rs", 3000);
  assert.equal(newestSource(a.dir), 3000 * 1000);
  const b = fixture();
  b.at("crates/c/tests/it.rs", 3000);
  assert.equal(newestSource(b.dir), 1000 * 1000);
});
