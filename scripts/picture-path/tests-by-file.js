// A node:test reporter that counts tests per file: one row per test file, `<pass>\t<fail>\t<file>`, then a total
// row. It answers "which test files does this change break, and how many tests are in each", which the default
// reporters do not say for a passing test. README.md has the usage.

import { relative } from "node:path";

/** @param {AsyncIterable<{ type: string, data: any }>} source */
export default async function* testsByFile(source) {
  /** @type {Map<string, { pass: number, fail: number }>} */
  const files = new Map();
  for await (const event of source) {
    if (event.type !== "test:pass" && event.type !== "test:fail") continue;
    // a suite (describe) is a group, not a test; the runner's own totals leave it out too
    if (event.data.details?.type === "suite") continue;
    const file = relative(process.cwd(), String(event.data.file ?? "(no file)"));
    const row = files.get(file) ?? { pass: 0, fail: 0 };
    if (event.type === "test:pass") row.pass += 1; else row.fail += 1;
    files.set(file, row);
  }
  let pass = 0, fail = 0;
  for (const [file, row] of [...files].sort(([a], [b]) => a.localeCompare(b))) {
    pass += row.pass;
    fail += row.fail;
    yield `${row.pass}\t${row.fail}\t${file}\n`;
  }
  yield `${pass}\t${fail}\t(total: ${files.size} files)\n`;
}
