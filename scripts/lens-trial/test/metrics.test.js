// The leg metrics on a made-up transcript: reads, commands, a refused call, a path outside the leg's folder, and the
// result line's turns, cost and tokens.
import { test } from "node:test";
import assert from "node:assert/strict";
import { metricsOf } from "../metrics.js";

const ROOT = "/private/tmp/leg-x";
const lines = [
  { type: "assistant", message: { content: [
    { type: "tool_use", id: "a", name: "Read", input: { file_path: `${ROOT}/docs/kit/API.md`, offset: 120 } },
    { type: "tool_use", id: "b", name: "Bash", input: { command: `cat /Users/someone/.claude/projects/x/tool-results/1.txt` } },
    { type: "tool_use", id: "c", name: "Write", input: { file_path: `${ROOT}/REPORT.md`, content: "…" } },
  ] } },
  { type: "user", message: { content: [{ type: "tool_result", tool_use_id: "c", is_error: true, content: "Subagents should return findings as text" }] } },
  { type: "result", subtype: "success", num_turns: 7, duration_ms: 9000, total_cost_usd: 0.5, usage: { input_tokens: 10, cache_creation_input_tokens: 200, cache_read_input_tokens: 3000, output_tokens: 40 }, result: "3. The hardest part…" },
];

test("metricsOf reads the reads, commands, refusals, outside paths and the result line", () => {
  const m = metricsOf(lines, ROOT);
  assert.deepEqual(m.reads, [`${ROOT}/docs/kit/API.md @120`]);
  assert.equal(m.commands.length, 1);
  assert.deepEqual(m.refused.map((r) => r.tool), ["Write"]);
  assert.deepEqual(m.outside, ["/Users/someone/.claude/projects/x/tool-results/1.txt"]);
  assert.equal(m.turns, 7);
  assert.equal(m.cost, 0.5);
  assert.deepEqual(m.usage, { input: 10, cacheCreation: 200, cacheRead: 3000, output: 40 });
  assert.equal(m.reply, "3. The hardest part…");
});
