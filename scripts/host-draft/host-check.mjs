// The host draft's checker, which check.sh runs: for each Program file, the draft's own rules
// (lib/rules.mjs, HD01 to HD10), then `wb bench check` over a copy of its folder written in
// today's Bench (lib/desugar.mjs), with the checker's findings moved back to the Program's own
// lines. Prints the capability set each Program uses. Exit 0 clean, 1 on any finding, 2 usage.
// Usage: node host-check.mjs <wb> <program.bench>...
import { cpSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync, mkdirSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { basename, dirname, join, relative, resolve } from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { capabilities, checkRules } from './lib/rules.mjs';
import { desugar } from './lib/desugar.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const SKIP = new Set(['.git', 'node_modules', 'target']);

/**
 * Findings of today's checker that the draft lifts, each with the rule that lifts it: shown as
 * `accepted`, never failing. A finding in a stand-in is never one.
 */
const GAPS = [
  // [port.union] makes an input per case, so two outcome unions' `.done` clash; a host port is never wired
  { code: 'A072', message: /^The port name `(done|refused|failed)` is used twice/, rule: '[host.outcome-port]' },
];

/** @param {string} dir @returns {string[]} every `.bench` file under `dir` */
function benchFiles(dir) {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    if (SKIP.has(name)) return [];
    if (statSync(path).isDirectory()) return benchFiles(path);
    return name.endsWith('.bench') ? [path] : [];
  });
}

/** @param {string} from @param {string} to a `use` path from the file `from` to `to` */
const usePath = (from, to) => relative(dirname(from), to).split('\\').join('/');

/**
 * The checker's findings on today's-Bench copies, moved back to the Program's files and lines.
 * @param {string} wb
 * @param {string} program the Program file, as the person named it
 */
function wbCheck(wb, program) {
  const folder = dirname(resolve(program));
  const temp = mkdtempSync(join(tmpdir(), 'host-draft-'));
  try {
    const work = join(temp, 'work');
    const stubDir = join(work, 'host-stub');
    cpSync(folder, work, { recursive: true, filter: (src) => !SKIP.has(basename(src)) });
    rmSync(stubDir, { recursive: true, force: true });
    mkdirSync(stubDir);
    const hostStub = join(stubDir, 'host.bench');
    const plusStub = join(stubDir, 'plus.bench');
    const draft = desugar(readFileSync(join(here, 'host.bench'), 'utf8'), { host: 'host.bench', plus: 'plus.bench' }).text;
    writeFileSync(hostStub, draft.replace(/^export /gm, 'pub '));
    writeFileSync(plusStub, readFileSync(join(here, 'stub', 'plus.bench'), 'utf8'));
    for (const file of benchFiles(work)) {
      if (file.startsWith(stubDir)) continue;
      const { text } = desugar(readFileSync(file, 'utf8'), { host: usePath(file, hostStub), plus: usePath(file, plusStub) });
      writeFileSync(file, text);
    }
    const target = relative(work, join(work, relative(folder, resolve(program))));
    const run = spawnSync(wb, ['bench', 'check', target], { cwd: work, encoding: 'utf8' });
    if (run.error) throw run.error;
    /** @param {string} path a path as wb printed it, from `work` */
    const shown = (path) => {
      const abs = resolve(work, path);
      if (abs.startsWith(stubDir)) return `[stand-in] ${relative(stubDir, abs)}`;
      return relative(process.cwd(), join(folder, relative(work, abs))) || path;
    };
    /** @type {string[]} */
    const lines = [];
    let failing = 0;
    let accepted = 0;
    let skipTip = false;
    for (const line of `${run.stdout}${run.stderr}`.split('\n')) {
      const hit = /^(.+?\.bench):(\d+):(\d+) ([A-Z]+\d+) (.*)$/.exec(line);
      if (hit === null) {
        if (/^\s+tip:/.test(line)) { if (!skipTip) lines.push(line); continue; }
        if (line === '' || /^(ok |\d+ findings? in )/.test(line)) continue;
        lines.push(line.replace(/(\S+\.bench)/g, (p) => shown(p)));
        continue;
      }
      const [, file, row, col, code, message] = hit;
      const stub = resolve(work, file).startsWith(stubDir);
      const n = Number(row);
      const at = stub || n < 2 ? n : n - 1;
      const where = `${shown(file)}:${at}:${col}`;
      const gap = stub ? undefined : GAPS.find((g) => g.code === code && g.message.test(message));
      skipTip = gap !== undefined;
      if (gap !== undefined) {
        accepted++;
        lines.push(`${where} accepted (${gap.rule}): ${code} ${message}`);
        continue;
      }
      if (!code.startsWith('W')) failing++;
      let note = !stub && n === 2 ? ' (on the line check.sh adds: a stand-in lacks a name; report it)' : '';
      if (!stub && /`(f64|u32)`/.test(message)) {
        const original = readFileSync(join(folder, relative(work, resolve(work, file))), 'utf8').split('\n')[at - 1] ?? '';
        if (/\b[iu]64\b/.test(original)) note = ' (check.sh reads `i64` as `f64` and `u64` as `u32`)';
      }
      lines.push(`${where} ${code} ${message}${note}`);
    }
    const ok = run.status === 0 || (failing === 0 && lines.every((l) => !/^\S+\.bench:\d+:\d+ [A-Z]/.test(l) || / accepted \(/.test(l) || / W\d+ /.test(l)));
    lines.push(ok ? `wb bench check: ok${accepted > 0 ? ` (${accepted} accepted as the draft allows)` : ''}` : `wb bench check: ${failing} finding${failing === 1 ? '' : 's'}`);
    return { ok, lines };
  } finally {
    rmSync(temp, { recursive: true, force: true });
  }
}

function main() {
  const [wb, ...programs] = process.argv.slice(2);
  if (wb === undefined || programs.length === 0) {
    console.error('usage: node host-check.mjs <wb> <program.bench>...');
    return 2;
  }
  let status = 0;
  for (const program of programs) {
    let src;
    try { src = readFileSync(program, 'utf8'); } catch { console.error(`cannot read ${program}`); status = 1; continue; }
    console.log(`== ${program}`);
    const uses = capabilities(src);
    console.log(`uses: ${uses.length > 0 ? uses.join(', ') : 'nothing of the host'}`);
    const draft = checkRules(program, src);
    for (const f of draft) {
      console.log(`${relative(process.cwd(), resolve(f.path))}:${f.line}:${f.col} ${f.code} ${f.message}`);
      if (f.tip !== undefined) console.log(`  tip: ${f.tip}`);
    }
    if (draft.length > 0) status = 1;
    const checked = wbCheck(wb, program);
    for (const line of checked.lines) console.log(line);
    if (!checked.ok) status = 1;
  }
  return status;
}

process.exitCode = main();
