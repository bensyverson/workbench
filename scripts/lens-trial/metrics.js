// A leg's metrics from its stream-json transcript (plain or gzipped) and its folder:
//   node scripts/lens-trial/metrics.js <leg dir> [--leg-root <the folder the leg ran in>]
// Prints JSON: turns, wall and API time, cost, tokens (input, cache creation, cache read, output), every file the leg
// read, every shell command, each refused or failed tool call, every absolute path it touched outside its folder (a
// blindness breach to read by hand), and the line count of each file of its package folder by kind. `--leg-root`
// names the folder the leg ran in when the transcript has been moved (a frozen run).

import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { gunzipSync } from "node:zlib";
import { join, relative } from "node:path";
import { pathToFileURL } from "node:url";

/** The transcript's lines as objects. @param {string} dir */
export function readTranscript(dir) {
  const plain = join(dir, "transcript.jsonl");
  const text = existsSync(plain) ? readFileSync(plain, "utf8") : gunzipSync(readFileSync(`${plain}.gz`)).toString("utf8");
  return text.split("\n").filter((l) => l.trim()).flatMap((l) => { try { return [JSON.parse(l)]; } catch { return []; } });
}

/**
 * The metrics of a transcript's lines.
 * @param {any[]} lines @param {string} root  the folder the leg ran in
 */
export function metricsOf(lines, root) {
  const result = lines.find((l) => l.type === "result") ?? null;
  /** @type {Map<string, any>} */
  const calls = new Map();
  /** @type {string[]} */
  const reads = [];
  /** @type {string[]} */
  const commands = [];
  /** @type {Array<{ tool: string, input: string, error: string }>} */
  const refused = [];
  /** @type {Set<string>} */
  const outside = new Set();
  const usage = { input: 0, cacheCreation: 0, cacheRead: 0, output: 0 };
  /** @param {string} text */
  const scan = (text) => {
    for (const m of text.matchAll(/(?:^|[\s"'=(])(\/(?:Users|private|tmp|var|opt|etc|home)[^\s"'`)<>|;]*)/g)) {
      const p = m[1].replace(/[.,:]+$/, "");
      if (!p.startsWith(root) && !/^\/(private\/)?tmp\/claude-\d+\/?$/.test(p)) outside.add(p);
    }
  };
  for (const l of lines) {
    if (l.type === "assistant") {
      const u = l.message?.usage;
      for (const c of l.message?.content ?? []) {
        if (c.type !== "tool_use") continue;
        calls.set(c.id, c);
        const input = c.input ?? {};
        if (c.name === "Read") reads.push(`${input.file_path}${input.offset ? ` @${input.offset}` : ""}`);
        if (c.name === "Bash") commands.push(String(input.command));
        scan(JSON.stringify(input));
      }
      void u;
    }
    if (l.type === "user") {
      for (const c of l.message?.content ?? []) {
        if (c.type === "tool_result" && c.is_error) {
          const call = calls.get(c.tool_use_id);
          const text = typeof c.content === "string" ? c.content : JSON.stringify(c.content);
          refused.push({ tool: call?.name ?? "?", input: JSON.stringify(call?.input ?? {}).slice(0, 200), error: text.slice(0, 300) });
        }
      }
    }
  }
  const ru = result?.usage ?? {};
  usage.input = ru.input_tokens ?? 0;
  usage.cacheCreation = ru.cache_creation_input_tokens ?? 0;
  usage.cacheRead = ru.cache_read_input_tokens ?? 0;
  usage.output = ru.output_tokens ?? 0;
  return {
    turns: result?.num_turns ?? null, apiMs: result?.duration_api_ms ?? null, durationMs: result?.duration_ms ?? null,
    cost: result?.total_cost_usd ?? null, subtype: result?.subtype ?? null, stop: result?.stop_reason ?? null,
    usage, modelUsage: result?.modelUsage ?? null, permissionDenials: result?.permission_denials ?? [],
    reads, commands, refused, outside: [...outside].sort(), reply: result?.result ?? null,
  };
}

/** Each file of each package folder in a leg folder, with its line count. @param {string} dir */
export function packageLines(dir) {
  /** @type {Record<string, number>} */
  const out = {};
  for (const e of readdirSync(dir, { withFileTypes: true })) {
    if (!e.isDirectory() || !existsSync(join(dir, e.name, "wb-package.json"))) continue;
    /** @param {string} d */
    const walk = (d) => {
      for (const f of readdirSync(d)) {
        const p = join(d, f);
        if (statSync(p).isDirectory()) walk(p);
        else out[relative(dir, p)] = readFileSync(p, "utf8").split("\n").length;
      }
    };
    walk(join(dir, e.name));
  }
  if (existsSync(join(dir, "workbench.js"))) out["workbench.js"] = readFileSync(join(dir, "workbench.js"), "utf8").split("\n").length;
  return out;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const args = process.argv.slice(2);
  const at = args.indexOf("--leg-root");
  const dir = at >= 0 ? args.filter((_, i) => i !== at && i !== at + 1)[0] : args[0];
  const root = at >= 0 ? args[at + 1] : args[0];
  if (!dir || !root) { console.error("usage: node scripts/lens-trial/metrics.js <leg dir> [--leg-root <dir>]"); process.exit(2); }
  const wall = existsSync(join(dir, "wall.txt")) ? readFileSync(join(dir, "wall.txt"), "utf8").trim().split("\n").map(Number) : [];
  console.log(JSON.stringify({ ...metricsOf(readTranscript(dir), root), wallSeconds: wall.length === 2 ? wall[1] - wall[0] : null, lines: packageLines(dir) }, null, 2));
}
