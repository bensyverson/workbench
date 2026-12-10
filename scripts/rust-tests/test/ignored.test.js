// Which `#[ignore]`d Rust tests the prerelease run skips: every one whose reason is not "prerelease".
import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { ignoredPlan, ignoredTests, skipsFor } from "../ignored.js";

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

test("a doc comment or comment between the ignore and the function does not hide the test", () => {
  const found = ignoredTests('#[test]\n#[ignore = "to file: x"]\n/// Why.\n// and more\nfn red_one() {}\n');
  assert.deepEqual(found, [{ name: "red_one", reason: "to file: x" }]);
});

test("ignoredPlan counts the tests the run must pass, so a run that dropped one can be told", () => {
  const root = mkdtempSync(join(tmpdir(), "ignored-test-"));
  mkdirSync(join(root, "crates", "a"), { recursive: true });
  writeFileSync(join(root, "crates", "a", "x.rs"), SOURCE);
  assert.equal(ignoredPlan(root).expected, 1);
  assert.deepEqual(ignoredPlan(root).skips.sort(), ["bare", "red_depth", "timing"]);
});

test("an ignore attribute the reader cannot place is an error, not a test that runs by default", () => {
  const root = mkdtempSync(join(tmpdir(), "ignored-test-"));
  mkdirSync(join(root, "crates", "a"), { recursive: true });
  writeFileSync(join(root, "crates", "a", "x.rs"), '#[ignore = "to file: x"]\nconst _: () = ();\nfn red() {}\n');
  assert.throws(() => skipsFor(root), /x\.rs.*1 ignore.*0/s);
});
