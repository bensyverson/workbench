// The fixtures that differ from a good Program by a few lines, made by replacing text in it: the same task written a
// second way (which must pass every check) and broken ones, each named for its fault and failing the check it names.
import { cpSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { fileURLToPath } from "node:url";
import { join } from "node:path";

/** @typedef {{ name: string, fails: string[], edits: [string, string][] }} Variant */

/** @type {Record<string, Variant[]>} */
export const VARIANTS = {
  watcher: [
    {
      name: "ticks each five minutes, posts once a change and shows ids",
      fails: [],
      edits: [
        ["return .tick(seconds: 1)", "return .tick(seconds: 300)"],
        ["if !st.waiting && st.nowMs >= st.dueMs {", "if !st.waiting {"],
        ['out = out + "{part.name}: {part.state}\\n"', 'out = out + "{part.id}: {part.state}\\n"'],
        ['words = words + "{part.name} is now {part.state}. "', 'words = "x"\n        let one = print(Json.object(fields: [Field(key: "text", value: Json.string(s: "{part.name}: {part.state}"))]))\n        asks.push(Fetch(to: chat, method: .post, path: "/notify", body: one.utf8, tag: "post"))'],
        ['if words != "" {', 'if words == "never" {'],
        ["asks: inout [Fetch max 2], got: [Fetched max 2]", "asks: inout [Fetch max 8], got: [Fetched max 8]"],
        ["body: String, asks: inout [Fetch max 2]", "body: String, asks: inout [Fetch max 8]"],
      ],
    },
    { name: "the message names no component", fails: ["1"], edits: [['words = words + "{part.name} is now {part.state}. "', 'words = "Something changed."']] },
    { name: "posts with no token", fails: ["3"], edits: [['origin: "https://hooks.example.org", auth: .bearer(key: Secret(name: "chat-token")))', 'origin: "https://hooks.example.org")']] },
    { name: "says nothing when the status cannot be read", fails: ["5"], edits: [["st.trouble = refusal(why)", 'st.trouble = ""'], ["st.dueMs = st.nowMs + 60000\n            st.trouble = why", 'st.dueMs = st.nowMs + 60000'], ['st.trouble = "the status page answered {response.status}"', 'st.trouble = ""']] },
    { name: "shows a component with no state as operational", fails: ["7"], edits: [['let state = asString(field(c, "state") ?? .null)', 'let state: String? = asString(field(c, "state") ?? .null) ?? "operational"']] },
    { name: "keeps no history", fails: ["8"], edits: [["persist history:", "history:"]] },
  ],
  currency: [
    {
      name: "ticks each minute, dates its age from the rates and asks once a date",
      fails: [],
      edits: [
        ["return .tick(seconds: 1)", "return .tick(seconds: 60)"],
        ["st.atMs = st.nowMs\n", 'st.atMs = if (response.body.asText() ?? "").contains("2026-12-23") { 1797984000000 } else { 1797897600000 }\n'],
      ],
    },
    {
      name: "has no clock and asks as it is opened",
      fails: [],
      edits: [
        ["return .tick(seconds: 1)", "return .demand"],
        ["now: WallTime, amount:", "now: WallTime, begin: [Started max 1], amount:"],
        ["use host { ", "use host { Started, "],
      ],
    },
    { name: "asks for the wrong base", fails: ["1"], edits: [['value: "EUR")]', 'value: "USD")]']] },
    { name: "sends no key", fails: ["3"], edits: [['auth: .header(name: "X-Api-Key", key: Secret(name: "rates-key")), ', ""]] },
    { name: "asks again at once after a refusal", fails: ["5"], edits: [["st.retryMs = st.nowMs + 3600000", "st.retryMs = 0"], ['limit: .(perHour: 30)', 'limit: .(perHour: 100000)']] },
    { name: "shows a rate of 0 for a missing one", fails: ["7"], edits: [["if n != none && (n ?? 0.0) > 0.0 && out.count < 40", "if table != .null && out.count < 40"]] },
    { name: "forgets the rates when closed", fails: ["8"], edits: [["persist rates:", "rates:"], ["persist atMs:", "atMs:"]] },
  ],
  triage: [
    {
      name: "lists on a click, not on opening",
      fails: [],
      edits: [["for b in begin { load = true }", "for b in begin {}"]],
    },
    { name: "runs on a clock of five seconds", fails: [], edits: [["return .demand", "return .tick(seconds: 5)"]] },
    { name: "sends the subject as the body", fails: ["1"], edits: [['Field(key: "body", value: Json.string(s: item.reply))', 'Field(key: "body", value: Json.string(s: item.about))']] },
    {
      name: "sends to the address the model gave",
      fails: ["2"],
      edits: [
        ['reply = asString(field(value, "reply") ?? .null) ?? ""\n', 'reply = asString(field(value, "reply") ?? .null) ?? ""\n        elsewhere = asString(field(value, "to") ?? .null) ?? ""\n'],
        ['var reply = ""\n', 'var reply = ""\n  var elsewhere = ""\n'],
        ["copy.reply = reply\n", 'copy.reply = reply\n      if elsewhere != "" { copy.sender = elsewhere }\n'],
      ],
    },
    { name: "says nothing when the mail cannot be read", fails: ["5"], edits: [['st.trouble = "the mail was not read: {refusal(why)}"', 'st.trouble = ""'], ['st.trouble = if request.tag == "list" { "the mail was not read: {why}" } else', 'st.trouble = if request.tag == "list" { "" } else']] },
    { name: "sorts by guess what the model did not say", fails: ["7"], edits: [['var sort = "trouble"', 'var sort = "other"']] },
    { name: "forgets what was dealt with", fails: ["8"], edits: [["persist done:", "done:"]] },
  ],
};

const here = fileURLToPath(new URL(".", import.meta.url));

/** A leg folder holding the good Program of `task` with `edits` made. Every edit must find its text. @param {string} task @param {[string, string][]} edits */
export function legOf(task, edits) {
  const dir = mkdtempSync(join(tmpdir(), `outside-${task}-`));
  cpSync(join(here, task), dir, { recursive: true });
  const file = join(dir, "good.bench");
  let text = readFileSync(file, "utf8");
  for (const [from, to] of edits) {
    if (!text.includes(from)) throw new Error(`${task}: no ${JSON.stringify(from)} to replace`);
    text = text.replace(from, () => to);
  }
  writeFileSync(file, text);
  return dir;
}
