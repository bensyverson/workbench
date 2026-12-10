// Which `#[ignore]`d Rust tests the prerelease run skips: every one whose reason is not "prerelease".
import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { ignoredTests, skipsFor } from "../ignored.js";

const SOURCE = `
#[test]
fn fast() {}

#[test]
#[ignore = "prerelease"]
fn slow_sweep() {}

#[test]
#[ignore = "to file: a red probe (rev1)"]
fn red_depth() {}

#[test]
#[ignore]
fn bare() {}

#[test]
#[ignore = "timing only"]
#[allow(clippy::x)]
fn timing() {}

macro_rules! m { ($name:ident) => { #[test] #[ignore = "prerelease"] fn $name() {} }; }
`;

test("ignoredTests reads each ignore attribute's reason and the function it marks", () => {
  assert.deepEqual(ignoredTests(SOURCE), [
    { name: "slow_sweep", reason: "prerelease" },
    { name: "red_depth", reason: "to file: a red probe (rev1)" },
    { name: "bare", reason: "" },
    { name: "timing", reason: "timing only" },
  ]);
});

test("skipsFor names every ignored test that is not a prerelease one, across the crates' sources", () => {
  const root = mkdtempSync(join(tmpdir(), "ignored-test-"));
  mkdirSync(join(root, "crates", "a", "tests"), { recursive: true });
  writeFileSync(join(root, "crates", "a", "tests", "x.rs"), SOURCE);
  assert.deepEqual(skipsFor(root).sort(), ["bare", "red_depth", "timing"]);
});

test("a skip name that is inside a prerelease test's name is an error: --skip matches substrings", () => {
  const root = mkdtempSync(join(tmpdir(), "ignored-test-"));
  mkdirSync(join(root, "crates", "a"), { recursive: true });
  writeFileSync(
    join(root, "crates", "a", "x.rs"),
    '#[ignore = "prerelease"]\nfn timing_sweep() {}\n#[ignore = "timing only"]\nfn timing() {}\n',
  );
  assert.throws(() => skipsFor(root), /timing.*timing_sweep/);
});

test("the release run also keeps the tests ignored as \"release\"", () => {
  const root = mkdtempSync(join(tmpdir(), "ignored-test-"));
  mkdirSync(join(root, "crates", "a"), { recursive: true });
  writeFileSync(join(root, "crates", "a", "x.rs"), '#[ignore = "release"]\nfn only_release() {}\n#[ignore = "timing only"]\nfn timing() {}\n');
  assert.deepEqual(skipsFor(root).sort(), ["only_release", "timing"]);
  assert.deepEqual(skipsFor(root, true), ["timing"]);
});
