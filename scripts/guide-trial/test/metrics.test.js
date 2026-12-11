// metrics.js: tokens and `wb` calls read from a leg's transcript, one small fixture per harness.
import { test } from "node:test";
import assert from "node:assert/strict";
import { isWbCommand, parseTranscript } from "../metrics.js";

/** @param {unknown[]} events */
const jsonl = (events) => events.map((e) => JSON.stringify(e)).join("\n") + "\n";

test("isWbCommand finds wb in command position, however the line is built", () => {
  for (const c of [
    "wb check x.bench",
    "./bin/wb check x.bench",
    "/Users/x/leg/bin/wb show a",
    "cd work && wb bench check a.bench",
    "wb bench play a.bench | head -20",
    "ls; wb help",
    "FOO=1 wb check a",
    "x=$(wb show a)",
    "for f in *.bench; do wb bench check $f; done",
    "if wb check a; then echo ok; fi",
    "time wb bundle a --out page.html",
    "echo hi\nwb check a",
    "cat > f <<'EOF'\nbody\nEOF\nwb check f",
  ]) assert.equal(isWbCommand(c), true, c);
});

test("isWbCommand ignores wb as an argument, a path, a quoted word or a heredoc body", () => {
  for (const c of [
    "ls wb/",
    "cat wb/SETUP.md",
    "cd wb && ls",
    'echo "now run wb check"',
    "echo 'wb check'",
    "grep -r wb .",
    "wbx check",
    "ls bin/wb.bin",
    "cat > notes.md <<'EOF'\nwb check a.bench\nEOF",
    "python3 -c 'import os; os.system(\"wb check\")'",
  ]) assert.equal(isWbCommand(c), false, c);
});

/** Claude Code stream-json: one assistant event per content block, usage repeated; totals in `result`. */
function claudeFixture(withResult = true) {
  const use = (/** @type {string} */ id, /** @type {string} */ cmd, /** @type {object} */ extra = {}) => ({
    type: "tool_use",
    sessionID: "s",
    id,
    name: "Bash",
    input: { command: cmd, ...extra },
  });
  const usage = (/** @type {number} */ i, /** @type {number} */ cr, /** @type {number} */ cc) => ({
    input_tokens: i,
    cache_read_input_tokens: cr,
    cache_creation_input_tokens: cc,
    output_tokens: 7,
  });
  const result = (/** @type {string} */ id, /** @type {string} */ content, /** @type {boolean} */ isError) => ({
    type: "user",
    message: { role: "user", content: [{ type: "tool_result", tool_use_id: id, content, is_error: isError }] },
  });
  /** @type {object[]} */
  const events = [
    { type: "system", subtype: "init" },
    { type: "assistant", message: { id: "m1", usage: usage(2, 100, 50), content: [{ type: "thinking", thinking: "" }] } },
    { type: "assistant", message: { id: "m1", usage: usage(2, 100, 50), content: [use("t1", "wb check a.bench")] } },
    result("t1", "Exit code 1\nA012 bad", true),
    { type: "assistant", message: { id: "m2", usage: usage(1, 200, 10), content: [use("t2", "cd work && wb bench check a.bench"), use("t3", "ls wb/")] } },
    result("t2", "ok a.bench", false),
    result("t3", "SETUP.md", false),
    { type: "assistant", message: { id: "m3", usage: usage(3, 300, 0), content: [use("t4", "wb help", { run_in_background: true }), use("t5", "wb show x")] } },
    result("t5", "Permission to use Bash has been denied.", true),
  ];
  if (withResult)
    events.push({
      type: "result",
      usage: { input_tokens: 6, cache_read_input_tokens: 600, cache_creation_input_tokens: 60, output_tokens: 900 },
    });
  return jsonl(events);
}

test("Claude: totals come from the result event, the final context from the last message, wb calls from Bash results", () => {
  const m = parseTranscript(claudeFixture());
  assert.equal(m.harness, "claude");
  assert.equal(m.inputFresh, 6);
  assert.equal(m.cacheRead, 600);
  assert.equal(m.cacheWrite, 60);
  assert.equal(m.inputTotal, 666);
  assert.equal(m.finalContext, 303);
  assert.equal(m.output, 900);
  assert.equal(m.complete, true);
  assert.equal(m.wbErr, 1, "the Exit code 1 line");
  assert.equal(m.wbOk, 1, "the cd && wb line; ls wb/ is no wb call; a background launch has no status");
  assert.equal(m.wbNotRun, 1, "refused by the harness: neither ok nor error");
});

test("Claude: a leg whose stream holds two result events (a trailing follow-up turn) counts both, not the last alone", () => {
  const events = claudeFixture().trim().split("\n").map((l) => JSON.parse(l));
  events.push({ type: "result", usage: { input_tokens: 1, cache_read_input_tokens: 70, cache_creation_input_tokens: 9, output_tokens: 5 } });
  const m = parseTranscript(jsonl(events));
  assert.equal(m.inputFresh, 7);
  assert.equal(m.cacheRead, 670);
  assert.equal(m.cacheWrite, 69);
  assert.equal(m.output, 905);
});

test("Claude with no result event (a running leg): input summed once per message id, output a lower bound, not complete", () => {
  const m = parseTranscript(claudeFixture(false));
  assert.equal(m.complete, false);
  assert.equal(m.inputTotal, 2 + 100 + 50 + 1 + 200 + 10 + 3 + 300 + 0);
  assert.equal(m.output, 21, "7 per message, the stream's early count");
  assert.equal(m.wbErr, 1);
});

/** OpenCode `--format json`: a step_finish per step, tool_use events with the status and the exit. */
function opencodeFixture() {
  const tool = (/** @type {string} */ cmd, /** @type {object} */ state) => ({
    type: "tool_use",
    sessionID: "s",
    part: { type: "tool", tool: "shell", state: { input: { command: cmd }, ...state } },
  });
  const fin = (/** @type {number} */ i, /** @type {number} */ o, /** @type {number} */ r, /** @type {number} */ cr, /** @type {number} */ cw) => ({
    type: "step_finish",
    sessionID: "s",
    part: { type: "step-finish", tokens: { input: i, output: o, reasoning: r, cache: { read: cr, write: cw } } },
  });
  return jsonl([
    { type: "step_start", sessionID: "s", part: { type: "step-start" } },
    tool("wb check a.bench", { status: "completed", metadata: { metadata: { exit: 2 } } }),
    tool("wb bench check a.bench", { status: "completed", metadata: { metadata: { exit: 0 } } }),
    tool("cat wb/SETUP.md", { status: "completed", metadata: { metadata: { exit: 1 } } }),
    tool("wb show a", { status: "error", error: "Permission denied: shell" }),
    { type: "tool_use", part: { type: "tool", tool: "read", state: { status: "completed", input: { path: "wb" } } } },
    fin(1000, 100, 50, 2000, 10),
    fin(500, 20, 300, 3000, 0),
  ]);
}

test("OpenCode: reasoning is added to output, cache read and write to input, the last step is the final context", () => {
  const m = parseTranscript(opencodeFixture());
  assert.equal(m.harness, "opencode");
  assert.equal(m.inputFresh, 1500);
  assert.equal(m.cacheRead, 5000);
  assert.equal(m.cacheWrite, 10);
  assert.equal(m.inputTotal, 6510);
  assert.equal(m.finalContext, 3500);
  assert.equal(m.output, 100 + 50 + 20 + 300);
  assert.equal(m.wbErr, 1);
  assert.equal(m.wbOk, 1);
  assert.equal(m.wbNotRun, 1);
  assert.equal(m.complete, true);
});

/** pi `--mode json`: assistant message_end carries usage (output includes reasoning); tool results carry exit_code. */
function piFixture() {
  const asst = (/** @type {number} */ i, /** @type {number} */ o, /** @type {number} */ cr) => ({
    type: "message_end",
    message: { role: "assistant", usage: { input: i, output: o, cacheRead: cr, cacheWrite: 0, reasoning: o - 1 } },
  });
  const start = (/** @type {string} */ id, /** @type {string} */ cmd) => ({ type: "tool_execution_start", toolCallId: id, toolName: "bash", args: { command: cmd } });
  const end = (/** @type {string} */ id, /** @type {object} */ result, /** @type {boolean} */ isError) => ({
    type: "tool_execution_end",
    toolCallId: id,
    toolName: "bash",
    result,
    isError,
  });
  return jsonl([
    { type: "session" },
    { type: "message_end", message: { role: "user" } },
    asst(280, 148, 1856),
    start("a", "wb check x"),
    end("a", { structuredContent: { exit_code: 1 }, content: [] }, true),
    start("b", "ls wb"),
    end("b", { structuredContent: { exit_code: 0 }, content: [] }, false),
    asst(100, 50, 3000),
    start("c", "./bin/wb bench check x"),
    end("c", { structuredContent: { exit_code: 0 }, content: [] }, false),
    start("d", "wb show x"),
    end("d", { content: [{ type: "text", text: "Command timed out" }] }, true),
    { type: "message_update", usage: { input: 9999, output: 9999 } },
  ]);
}

test("pi: usage read once per assistant message_end, wb exit codes from the tool result", () => {
  const m = parseTranscript(piFixture());
  assert.equal(m.harness, "pi");
  assert.equal(m.inputFresh, 380);
  assert.equal(m.cacheRead, 4856);
  assert.equal(m.inputTotal, 5236);
  assert.equal(m.finalContext, 3100);
  assert.equal(m.output, 198, "pi's output already includes reasoning");
  assert.equal(m.wbErr, 2, "exit_code 1, and a flagged error with no exit code");
  assert.equal(m.wbOk, 1);
});

test("an empty or half-written transcript parses without crashing", () => {
  assert.equal(parseTranscript("").harness, "unknown");
  const m = parseTranscript(claudeFixture(false) + '{"type":"assistant","mess');
  assert.equal(m.harness, "claude");
  assert.equal(m.wbErr, 1);
});

test("a wb line that echoes its own status ($?) reports that status, though the shell tool exited 0", () => {
  const call = (/** @type {string} */ id, /** @type {string} */ cmd) => ({
    type: "assistant",
    message: { id, usage: {}, content: [{ type: "tool_use", id, name: "Bash", input: { command: cmd } }] },
  });
  const res = (/** @type {string} */ id, /** @type {string} */ out) => ({
    type: "user",
    message: { content: [{ type: "tool_result", tool_use_id: id, content: out, is_error: false }] },
  });
  const m = parseTranscript(
    jsonl([
      call("a", 'wb check a.bench; echo "exit $?"'),
      res("a", "A054 bad\nexit 1"),
      call("b", 'wb check b.bench; echo "exit $?"'),
      res("b", "ok b.bench\nexit 0"),
      call("c", "wb show x; echo done"),
      res("c", "exit 3 is in the text"),
      { type: "result", usage: {} },
    ]),
  );
  assert.equal(m.wbErr, 1);
  assert.equal(m.wbOk, 2, "no $? in the command: the output is not read for a status");
});

test("dreamSeconds: the time from the first event to the first read of a wb/ guide file, in all three harnesses", () => {
  const claude = jsonl([
    { type: "assistant", timestamp: "2026-12-08T10:00:00.000Z", message: { id: "a", usage: {}, content: [{ type: "tool_use", id: "1", name: "Write", input: { file_path: "/l/dream/x.js", content: "see wb/SETUP.md later" } }] } },
    { type: "assistant", timestamp: "2026-12-08T10:01:10.000Z", message: { id: "b", usage: {}, content: [{ type: "tool_use", id: "2", name: "Bash", input: { command: "ls wb/" } }] } },
    { type: "assistant", timestamp: "2026-12-08T10:02:30.000Z", message: { id: "c", usage: {}, content: [{ type: "tool_use", id: "3", name: "Read", input: { file_path: "/Users/x/leg/wb/SETUP.md" } }] } },
  ]);
  assert.equal(parseTranscript(claude).dreamSeconds, 150);
  const opencode = jsonl([
    { type: "step_start", timestamp: 1000000, sessionID: "s" },
    { type: "tool_use", timestamp: 1045000, sessionID: "s", part: { tool: "shell", state: { status: "completed", input: { command: "cat wb/guide/start.md" }, output: "" } } },
  ]);
  assert.equal(parseTranscript(opencode).dreamSeconds, 45);
  const pi = jsonl([
    { type: "session", timestamp: "2026-12-08T10:00:00.000Z" },
    { type: "message_end", message: { role: "assistant", timestamp: Date.parse("2026-12-08T10:00:20.000Z"), durationMs: 5000, usage: {}, content: [] } },
    { type: "tool_execution_start", toolCallId: "p", toolName: "read", args: { path: "wb/SETUP.md" } },
  ]);
  assert.equal(parseTranscript(pi).dreamSeconds, 25);
});

test("dreamSeconds is null with no read of wb/, and the default line ends with it", () => {
  const t = jsonl([
    { type: "assistant", timestamp: "2026-12-08T10:00:00.000Z", message: { id: "a", usage: {}, content: [{ type: "tool_use", id: "1", name: "Bash", input: { command: "ls wb/" } }] } },
  ]);
  assert.equal(parseTranscript(t).dreamSeconds, null);
});
