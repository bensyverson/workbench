// A leg's measured metrics, read from the transcript the runner keeps (`<leg>.run/transcript.jsonl`): tokens in and out,
// the last turn's context size, and the `wb` shell calls that exited nonzero or 0. Three harnesses, three formats:
// Claude Code `--output-format stream-json`, OpenCode `--format json`, pi `--mode json`. See README.md ("What tally
// measures") for each column's meaning and limits.
// Usage: node metrics.js <transcript.jsonl> [--json]
//   default: one tab-separated line `inputTotal finalContext output wbErr wbOk errPercent dreamSeconds`, "-" for what is unknown.
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

/**
 * @typedef {object} Metrics
 * @property {"claude" | "opencode" | "pi" | "unknown"} harness
 * @property {number} inputFresh input tokens not served from a cache
 * @property {number} cacheRead input tokens read from the prompt cache
 * @property {number} cacheWrite input tokens written to the prompt cache (Claude, OpenCode; 0 where a harness gives none)
 * @property {number} inputTotal inputFresh + cacheRead + cacheWrite, summed over turns (repeated context counts each turn)
 * @property {number} finalContext the last turn's input size: the context the model last held
 * @property {number} output output tokens including thinking, summed
 * @property {number} wbErr `wb` shell calls that exited nonzero
 * @property {number} wbOk `wb` shell calls that exited 0
 * @property {number} wbNotRun `wb` calls the harness refused or that gave no status (neither ok nor error)
 * @property {number | null} dreamSeconds seconds from the transcript's first timestamp to the first tool call that reads a `wb/` guide file (arm B's dream phase); null when no such call
 * @property {boolean} complete false when the totals are a lower bound (a Claude leg with no `result` event: still running)
 */

const SHELL_TOOLS = new Set(["Bash", "bash", "shell"]);
const KEYWORDS = new Set(["then", "do", "else", "elif", "if", "while", "until", "!", "time", "exec", "command"]);

/**
 * A command line with heredoc bodies, quoted text and comments removed, so only words that could run remain.
 * @param {string} cmd
 */
function skeleton(cmd) {
  const kept = [];
  let end = null;
  for (const line of cmd.split("\n")) {
    if (end !== null) {
      if (line.trim() === end) end = null;
      continue;
    }
    kept.push(line);
    const h = /<<-?\s*(['"]?)([A-Za-z_][\w]*)\1/.exec(line);
    if (h) end = h[2];
  }
  const s = kept.join("\n");
  let out = "";
  let quote = "";
  for (let i = 0; i < s.length; i++) {
    const c = s[i];
    if (quote) {
      if (quote === '"' && c === "\\") i++;
      else if (c === quote) quote = "";
    } else if (c === "'" || c === '"') {
      quote = c;
      out += "Q";
    } else if (c === "#" && (i === 0 || /\s/.test(s[i - 1]))) {
      while (i < s.length && s[i] !== "\n") i++;
      out += "\n";
    } else out += c;
  }
  return out;
}

/**
 * Whether a shell command line runs `wb` (bare, by path, after `&&`, in a pipe, in a loop or `$(...)`).
 * Quoted text and heredoc bodies do not count; a `bash -c '...'` body is quoted, so it does not either.
 * @param {string} command
 */
export function isWbCommand(command) {
  for (const seg of skeleton(command).split(/[;&|\n(){}`]+/)) {
    const words = seg.trim().split(/\s+/);
    let i = 0;
    while (i < words.length && (KEYWORDS.has(words[i]) || /^[A-Za-z_]\w*=\S*$/.test(words[i]))) i++;
    if (i < words.length && /^(?:.*\/)?wb$/.test(words[i])) return true;
  }
  return false;
}

/**
 * The status a line printed for itself (`...; echo "exit $?"`), which the shell tool's own exit code hides: the
 * largest number on a line that ends `exit N`, `rc N` or `status N`. null unless the command reads `$?`.
 * @param {string} command
 * @param {string} output
 * @returns {number | null}
 */
function echoedStatus(command, output) {
  if (!command.includes("$?")) return null;
  let code = null;
  for (const line of output.split("\n")) {
    const m = /^.{0,30}?\b(?:exit|rc|status)\b[ :=]*(\d+)\s*$/i.exec(line);
    if (m) code = Math.max(code ?? 0, Number(m[1]));
  }
  return code;
}

/**
 * The call's status when the shell tool reported success: an echoed `$?` overrides it.
 * @param {string} command
 * @param {string} output
 * @returns {"ok" | "err"}
 */
function okStatus(command, output) {
  return echoedStatus(command, output) ? "err" : "ok";
}

/** @returns {Metrics} */
function blank() {
  return { harness: "unknown", inputFresh: 0, cacheRead: 0, cacheWrite: 0, inputTotal: 0, finalContext: 0, output: 0, wbErr: 0, wbOk: 0, wbNotRun: 0, dreamSeconds: null, complete: true };
}

/**
 * Counts one finished `wb` call.
 * @param {Metrics} m
 * @param {"ok" | "err" | "none"} status
 */
function tick(m, status) {
  if (status === "ok") m.wbOk++;
  else if (status === "err") m.wbErr++;
  else m.wbNotRun++;
}

/** @param {unknown} c a tool result's content: text, or an array of blocks */
function textOf(c) {
  if (typeof c === "string") return c;
  if (Array.isArray(c)) return c.map((b) => (typeof b?.text === "string" ? b.text : "")).join("\n");
  return "";
}

/**
 * @param {any[]} events
 * @returns {Metrics}
 */
function claude(events) {
  const m = blank();
  m.harness = "claude";
  /** @type {Map<string, any>} the last usage per message id: the stream repeats it on each content block */
  const usage = new Map();
  /** @type {Map<string, {command: string, background: boolean}>} */
  const calls = new Map();
  /** @type {any[]} every `result` event: a leg can end with a follow-up turn (a background task answering) that reports only its own usage */
  const results = [];
  let last = null;
  for (const o of events) {
    if (o.type === "assistant" && o.message?.id) {
      usage.set(o.message.id, o.message.usage ?? {});
      last = o.message.usage ?? {};
      for (const b of o.message.content ?? [])
        if (b.type === "tool_use" && SHELL_TOOLS.has(b.name) && typeof b.input?.command === "string")
          calls.set(b.id, { command: b.input.command, background: Boolean(b.input.run_in_background) });
    } else if (o.type === "user") {
      for (const b of o.message?.content ?? []) {
        const call = b.type === "tool_result" ? calls.get(b.tool_use_id) : undefined;
        if (!call || call.background || !isWbCommand(call.command)) continue;
        const out = textOf(b.content);
        const code = /^Exit code (\d+)/.exec(out);
        if (code) tick(m, Number(code[1]) === 0 ? "ok" : "err");
        else tick(m, b.is_error ? "none" : okStatus(call.command, out));
      }
    } else if (o.type === "result") results.push(o);
  }
  // Per-message `output_tokens` in the stream are the count at the start of the message, not the final one;
  // the `result` event's usage holds the true totals (thinking included).
  let fresh = 0, read = 0, write = 0, out = 0;
  for (const u of usage.values()) {
    fresh += u.input_tokens ?? 0;
    read += u.cache_read_input_tokens ?? 0;
    write += u.cache_creation_input_tokens ?? 0;
    out += u.output_tokens ?? 0;
  }
  const sum = (/** @type {string} */ key) => results.reduce((n, r) => n + (r.usage?.[key] ?? 0), 0);
  const t = results.some((r) => r.usage);
  m.inputFresh = t ? sum("input_tokens") : fresh;
  m.cacheRead = t ? sum("cache_read_input_tokens") : read;
  m.cacheWrite = t ? sum("cache_creation_input_tokens") : write;
  m.output = t ? sum("output_tokens") : out;
  m.complete = Boolean(t);
  if (last) m.finalContext = (last.input_tokens ?? 0) + (last.cache_read_input_tokens ?? 0) + (last.cache_creation_input_tokens ?? 0);
  return m;
}

/**
 * @param {any[]} events
 * @returns {Metrics}
 */
function opencode(events) {
  const m = blank();
  m.harness = "opencode";
  for (const o of events) {
    if (o.type === "step_finish" && o.part?.tokens) {
      const t = o.part.tokens;
      m.inputFresh += t.input ?? 0;
      m.cacheRead += t.cache?.read ?? 0;
      m.cacheWrite += t.cache?.write ?? 0;
      m.output += (t.output ?? 0) + (t.reasoning ?? 0); // OpenCode reports reasoning apart from output
      m.finalContext = (t.input ?? 0) + (t.cache?.read ?? 0) + (t.cache?.write ?? 0);
    } else if (o.type === "tool_use" && SHELL_TOOLS.has(o.part?.tool)) {
      const s = o.part.state ?? {};
      const cmd = s.input?.command;
      if (typeof cmd !== "string" || !isWbCommand(cmd)) continue;
      if (s.status === "completed") {
        const exit = s.metadata?.metadata?.exit ?? s.metadata?.exit;
        tick(m, typeof exit === "number" && exit !== 0 ? "err" : okStatus(cmd, String(s.output ?? "")));
      } else if (s.status === "error") tick(m, "none");
    }
  }
  m.inputTotal = m.inputFresh + m.cacheRead + m.cacheWrite;
  return m;
}

/**
 * @param {any[]} events
 * @returns {Metrics}
 */
function pi(events) {
  const m = blank();
  m.harness = "pi";
  /** @type {Map<string, string>} */
  const commands = new Map();
  for (const o of events) {
    if (o.type === "message_end" && o.message?.role === "assistant" && o.message.usage) {
      const u = o.message.usage;
      m.inputFresh += u.input ?? 0;
      m.cacheRead += u.cacheRead ?? 0;
      m.cacheWrite += u.cacheWrite ?? 0;
      m.output += u.output ?? 0; // pi's output already includes reasoning
      m.finalContext = (u.input ?? 0) + (u.cacheRead ?? 0) + (u.cacheWrite ?? 0);
    } else if (o.type === "tool_execution_start" && SHELL_TOOLS.has(o.toolName)) {
      commands.set(o.toolCallId, String(o.args?.command ?? ""));
    } else if (o.type === "tool_execution_end" && commands.has(o.toolCallId)) {
      if (!isWbCommand(commands.get(o.toolCallId) ?? "")) continue;
      const code = o.result?.structuredContent?.exit_code;
      if (typeof code === "number") tick(m, code === 0 ? okStatus(commands.get(o.toolCallId) ?? "", textOf(o.result?.content)) : "err");
      else tick(m, o.isError ? "err" : okStatus(commands.get(o.toolCallId) ?? "", textOf(o.result?.content)));
    }
  }
  m.inputTotal = m.inputFresh + m.cacheRead + m.cacheWrite;
  return m;
}

/** A tool call's own words (a command or a path) that open a file of the assembled guide tree. Written content is not scanned. */
const GUIDE_READ = /(^|[^\w.-])wb\/(SETUP\.md|guide\/|reference\/)/;
const INPUT_FIELDS = ["command", "file_path", "path", "filePath", "pattern"];

/** @param {unknown} v a Claude or pi timestamp (ISO text) or an OpenCode or pi one (epoch ms) */
function toMs(v) {
  const t = typeof v === "number" ? v : typeof v === "string" ? Date.parse(v) : NaN;
  return Number.isFinite(t) ? t : null;
}

/** @param {any} input a tool call's input */
function readsGuide(input) {
  return INPUT_FIELDS.some((f) => typeof input?.[f] === "string" && GUIDE_READ.test(input[f]));
}

/**
 * Arm B's dream phase: seconds from the first timestamp to the first tool call that reads `wb/SETUP.md`, `wb/guide/` or
 * `wb/reference/` (a call is stamped when the harness records it; pi's at the end of the turn that issued it).
 * @param {any[]} events
 * @returns {number | null}
 */
function dreamSeconds(events) {
  let start = null;
  let issued = null;
  for (const o of events) {
    const t = toMs(o.timestamp);
    if (start === null && t !== null) start = t;
    let at = null;
    if (o.type === "assistant") {
      if ((o.message?.content ?? []).some((/** @type {any} */ b) => b.type === "tool_use" && readsGuide(b.input))) at = t;
    } else if (o.type === "tool_use" && readsGuide(o.part?.state?.input)) at = t;
    else if (o.type === "message_end" && o.message?.role === "assistant") {
      const s = toMs(o.message.timestamp);
      issued = s === null ? issued : s + (typeof o.message.durationMs === "number" ? o.message.durationMs : 0);
    } else if (o.type === "tool_execution_start" && readsGuide(o.args)) at = issued;
    if (at !== null && start !== null) return Math.round((at - start) / 1000);
  }
  return null;
}

/**
 * Parses a transcript's text; a half-written last line (a leg still running) is skipped.
 * @param {string} text
 * @returns {Metrics}
 */
export function parseTranscript(text) {
  /** @type {any[]} */
  const events = [];
  for (const line of text.split("\n")) {
    if (!line.trim()) continue;
    try {
      events.push(JSON.parse(line));
    } catch {
      /* a partial line */
    }
  }
  const first = events.find((e) => e && typeof e.type === "string");
  if (!first) return blank();
  const m = events.some((e) => e.type === "session" || e.type === "agent_start")
    ? pi(events)
    : events.some((e) => typeof e.sessionID === "string")
      ? opencode(events)
      : events.some((e) => e.type === "system" || e.type === "assistant" || e.type === "result")
        ? claude(events)
        : blank();
  m.inputTotal = m.inputFresh + m.cacheRead + m.cacheWrite;
  m.dreamSeconds = dreamSeconds(events);
  return m;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const [file, flag] = process.argv.slice(2);
  if (!file) {
    console.error("usage: node metrics.js <transcript.jsonl> [--json]");
    process.exit(2);
  }
  const m = parseTranscript(readFileSync(file, "utf8"));
  if (flag === "--json") console.log(JSON.stringify(m));
  else if (m.harness === "unknown") console.log(["-", "-", "-", "-", "-", "-", "-"].join("\t"));
  else {
    const calls = m.wbErr + m.wbOk;
    const rate = calls ? `${Math.round((100 * m.wbErr) / calls)}%` : "-";
    // A Claude leg with no `result` event is a lower bound: mark its output with a trailing "+".
    const out = m.complete ? String(m.output) : `${m.output}+`;
    console.log([m.inputTotal, m.finalContext, out, m.wbErr, m.wbOk, rate, m.dreamSeconds ?? "-"].join("\t"));
  }
}
