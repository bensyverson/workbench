// The host draft's rules that today's checker cannot see (HOST.md, "The rules", codes HD01 to
// HD10), and the capability set a Program declares by using it ([host.by-use]).
import { existsSync } from 'node:fs';
import { dirname, isAbsolute, normalize, resolve } from 'node:path';
import { binding, closing, fnDecls, mask, place, splitTop, typeDecls } from './scan.mjs';

/** @typedef {{ path: string, line: number, col: number, code: string, message: string, tip?: string }} Finding */

/** Each host request type, and the outcome union its answers come back as ([host.outcome]). */
export const REQUESTS = /** @type {Record<string, string>} */ ({ Save: 'Saved', Decode: 'Decoded', Encode: 'Encoded' });
const OUTCOMES = new Set(Object.values(REQUESTS));
/** The host types that hold a `Blob`, which a `persist` field may not ([host.persist-types]). */
const HOLDS_BLOB = ['Blob', 'File', 'Decode', 'Decoded'];
/** The arguments a `.file` Control takes ([host.file-control]). */
const FILE_ARGS = new Set(['accept', 'max', 'multiple', 'perFrame', 'latency']);

/** @param {string} type */
const bare = (type) => type.replace(/\bhost\./g, '');

/**
 * A port's item type and form: `[<T> max <n>]` or `[<T> last <n>]`, `inout` or not.
 * @param {string} type
 */
function portOf(type) {
  const hit = /^(inout\s+)?\[\s*([\w.]+)\s+(max|last)\b/.exec(type);
  if (hit === null) return null;
  return { out: hit[1] !== undefined, item: bare(hit[2]) };
}

/**
 * The parameters of `fn step`, each with its offset.
 * @param {string} m
 */
function stepParams(m) {
  const step = fnDecls(m, 'step')[0];
  if (step === undefined || step.close < 0) return [];
  return splitTop(m, step.open + 1, step.close).flatMap((p) => {
    const b = binding(p.text);
    return b === null ? [] : [{ ...b, type: bare(b.type), at: p.at }];
  });
}

/**
 * Every `control <name> = .file…` entry: its name, offset and argument labels.
 * @param {string} m
 */
function fileControls(m) {
  return [...m.matchAll(/\bcontrol\s+([A-Za-z_]\w*)\s*=\s*\.file\b(\s*\()?/g)].map((hit) => {
    const at = hit.index ?? 0;
    /** @type {{ label: string, at: number }[]} */
    let args = [];
    if (hit[2] !== undefined) {
      const open = at + hit[0].length - 1;
      args = splitTop(m, open + 1, closing(m, open)).map((a) => ({ label: a.text.split(':')[0].trim(), at: a.at }));
    }
    return { name: hit[1], at, args };
  });
}

/**
 * The local type names whose declaration holds a `Blob`, directly or through another, with the
 * host's own.
 * @param {string} m
 */
function blobHolders(m) {
  const held = new Set(HOLDS_BLOB);
  const decls = typeDecls(m).map((d) => ({ name: d.name, body: bare(m.slice(d.open, d.close)) }));
  for (const hit of m.matchAll(/\btype\s+([A-Za-z_]\w*)\s*=\s*([^\n]*)/g)) decls.push({ name: hit[1], body: bare(hit[2]) });
  let grew = true;
  while (grew) {
    grew = false;
    for (const d of decls) {
      if (held.has(d.name)) continue;
      if ([...held].some((h) => new RegExp(`\\b${h}\\b`).test(d.body))) { held.add(d.name); grew = true; }
    }
  }
  return held;
}

/**
 * The host draft's rules over one Program file.
 * @param {string} path the file's path, for findings and for its `file` constants' paths
 * @param {string} src
 * @returns {Finding[]}
 */
export function checkRules(path, src) {
  const m = mask(src);
  /** @type {Finding[]} */
  const found = [];
  /** @param {number} at @param {string} code @param {string} message @param {string} [tip] */
  const report = (at, code, message, tip) => found.push({ path, ...place(src, at), code, message, ...(tip ? { tip } : {}) });

  // HD01 to HD03: `persist` fields ([host.persist])
  const init = /\bfn\s+init\s*\([^)]*\)\s*->\s*([A-Za-z_]\w*)/.exec(m);
  const state = init === null ? null : init[1];
  const holders = blobHolders(m);
  for (const d of typeDecls(m)) {
    if (d.kind !== 'record' || d.close < 0) continue;
    for (const f of splitTop(m, d.open + 1, d.close)) {
      const b = binding(f.text);
      if (b === null || !b.words.includes('persist')) continue;
      if (d.name !== state) {
        report(f.at, 'HD01', `\`persist\` marks a field of the state record${state ? ` (\`${state}\`, what \`init\` returns)` : ''}; \`${d.name}\` is not it.`,
          state ? `Move \`${b.name}\` into \`${state}\`, or drop \`persist\`.` : 'A language with no `init` has no state to keep.');
      }
      const held = [...holders].find((h) => new RegExp(`\\b${h}\\b`).test(bare(b.type)));
      if (held !== undefined) {
        report(f.at, 'HD02', `A \`persist\` field may not hold a \`Blob\`; \`${b.name}\`'s type holds one (through \`${held}\`).`,
          'Keep what you need of it instead: its name, its text, numbers read from it.');
      } else if (/->|\bNode\b/.test(b.type)) {
        report(f.at, 'HD02', `A \`persist\` field holds plain data; \`${b.name}\`'s type holds a function or a \`Node\`.`);
      }
      if (b.words.includes('out')) {
        report(f.at, 'HD03', `\`persist\` and \`out\` do not go together on \`${b.name}\`.`, 'Keep the value in one field and output it from another.');
      }
    }
  }

  // HD04, HD07, HD08: `step`'s host parameters
  const params = stepParams(m);
  const walls = params.filter((p) => /^(inout\s+)?WallTime$/.test(p.type));
  for (const w of walls.slice(1)) report(w.at, 'HD04', '`step` takes at most one `WallTime`.', `Read the one you have, \`${walls[0].name}\`.`);
  for (const w of walls) if (w.type.startsWith('inout')) report(w.at, 'HD04', 'A `WallTime` is read, never changed: it is not `inout`.');
  for (const p of params) {
    const port = portOf(p.type);
    if (port === null) continue;
    if (port.out && port.item in REQUESTS) {
      const answer = REQUESTS[port.item];
      if (!params.some((q) => { const r = portOf(q.type); return r !== null && !r.out && r.item === answer; })) {
        report(p.at, 'HD07', `\`${p.name}\` sends \`${port.item}\` requests, and \`step\` takes no \`${answer}\` input for their outcomes.`,
          `Add \`<answers>: [${answer} max <n>]\` and handle \`.done\`, \`.refused\` and \`.failed\`.`);
      }
    }
    if (!port.out && port.item in REQUESTS) {
      report(p.at, 'HD08', `\`${port.item}\` is a request a Program sends; an input of it never receives anything.`, `Send it on \`inout [${port.item} max <n>]\`; its outcomes arrive as \`${REQUESTS[port.item]}\`.`);
    }
    if (port.out && OUTCOMES.has(port.item)) {
      report(p.at, 'HD08', `\`${port.item}\` is an outcome the host sends; a Program does not send one.`);
    }
  }

  // HD05, HD06: the `.file` Control and its gestures ([host.file-control], [host.gestures])
  const files = fileControls(m);
  for (const c of files) {
    for (const a of c.args) {
      if (!FILE_ARGS.has(a.label)) report(a.at, 'HD05', `A \`.file\` Control takes no \`${a.label}:\`.`, `Its arguments: ${[...FILE_ARGS].map((x) => `\`${x}:\``).join(', ')}.`);
    }
    const input = params.find((p) => p.name === c.name);
    const port = input === undefined ? null : portOf(input.type);
    if (input === undefined || port === null || port.out || port.item !== 'File') {
      report(input?.at ?? c.at, 'HD05', `The \`.file\` Control \`${c.name}\` plays the Event input \`${c.name}: [File max <n>]\` of \`step\`${input ? `, not \`${input.type}\`` : ', which is missing'}.`);
    }
  }
  const fileNames = new Set(files.map((c) => c.name));
  for (const hit of m.matchAll(/\b(on|drop)\s*:\s*(pick|drop)\s*\(\s*([A-Za-z_]\w*)\s*\)/g)) {
    const [, label, gesture, name] = hit;
    const at = hit.index ?? 0;
    if (label === 'on' && gesture === 'drop') report(at, 'HD06', '`drop(<input>)` goes in the `drop:` attribute, not `on:`.', 'Write `drop: drop(<input>)`; it may sit beside an `on:`.');
    else if (label === 'drop' && gesture === 'pick') report(at, 'HD06', '`pick(<input>)` is a click: it goes in `on:`.');
    else if (!fileNames.has(name)) report(at, 'HD06', `\`${gesture}(${name})\` names no \`.file\` Control of this file.`, fileNames.size ? `The \`.file\` Controls: ${[...fileNames].join(', ')}.` : 'Declare one: `control <input> = .file(…)`.');
  }

  // HD09: code never makes a Blob ([host.blob])
  for (const hit of m.matchAll(/(?<![\w.])(?:host\.)?Blob\s*\(/g)) {
    report(hit.index ?? 0, 'HD09', 'Code never makes a `Blob`: one arrives from the host, inside a `File` or an outcome.', 'Hold `Bytes` for bytes you make.');
  }

  // HD10: `file <c>: Bytes = "<path>"` ([host.file-bytes])
  for (const hit of m.matchAll(/\bfile\s+([A-Za-z_]\w*)\s*:\s*([\w.]+)\s*=\s*"/g)) {
    const at = hit.index ?? 0;
    const type = bare(hit[2]);
    if (type === 'Blob') { report(at, 'HD10', 'A `file` constant of bytes is `Bytes`, not `Blob`.', `Write \`file ${hit[1]}: Bytes = "<path>"\`.`); continue; }
    if (type !== 'Bytes') continue;
    const open = at + hit[0].length;
    const rel = src.slice(open, src.indexOf('"', open));
    const target = resolve(dirname(path), rel);
    if (isAbsolute(rel) || normalize(rel).startsWith('..')) report(at, 'HD10', `\`${rel}\` leaves the Program's folder.`);
    else if (!existsSync(target)) report(at, 'HD10', `There is no file \`${rel}\` beside this one.`);
  }

  return found.sort((a, b) => a.line - b.line || a.col - b.col);
}

/**
 * The capabilities a Program uses, as `wb check` would print them ([host.by-use]).
 * @param {string} src
 * @returns {string[]}
 */
export function capabilities(src) {
  const m = mask(src);
  const types = stepParams(m).map((p) => p.type).join(' ');
  const hostUse = /\buse\s+host\s*\{([^}]*)\}/.exec(m);
  const imported = new Set(hostUse === null ? [] : hostUse[1].split(',').map((s) => s.trim().split(/\s+/)[0]));
  /** @type {string[]} */
  const set = [];
  if (fileControls(m).length > 0 || /\bFile\b/.test(types)) set.push('host.file.pick');
  if (/\bWallTime\b/.test(types)) set.push('host.date');
  if (/\bpersist\s+[A-Za-z_]/.test(m)) set.push('host.store');
  if (/\bSave\b/.test(types)) set.push('host.file.save');
  if (/\b(Decode|Encode)\b/.test(types)) set.push('host.image');
  const calls = ['lower', 'upper'].filter((f) => (imported.has(f) && new RegExp(`\\b${f}\\s*\\(`).test(m)) || new RegExp(`\\bhost\\.${f}\\s*\\(`).test(m));
  if (calls.length > 0) set.push('host.text');
  return set.sort();
}
