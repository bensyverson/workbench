// What was read (read.js), as rows: a row per field under the path a package test reads, the text view under it, and a
// row per record a tapped output pushed.

/** @typedef {import("./read.js").Read} Read */

/** The most rows one part's state, or one output's records, print; --json has the rest. */
const MAX_ROWS = 200;
/** The most characters one value prints. */
const MAX_VALUE = 200;

/** @param {unknown} v */
function shown(v) {
  const text = JSON.stringify(v);
  return text.length <= MAX_VALUE ? text : `${text.slice(0, MAX_VALUE)}… (${text.length} characters: --json has all)`;
}

/**
 * A row per field: a list of plain items that fits a row is one field, and any other list is walked by index.
 * @param {string} path @param {unknown} v @param {Array<[string, string]>} out
 */
function fields(path, v, out) {
  const inside = v !== null && typeof v === "object" ? Object.entries(v) : [];
  const flat = Array.isArray(v) && v.every((x) => x === null || typeof x !== "object") && JSON.stringify(v).length <= MAX_VALUE;
  if (!inside.length || flat) { out.push([path, shown(v)]); return out; }
  for (const [key, x] of inside) fields(Array.isArray(v) ? `${path}[${key}]` : `${path}.${key}`, x, out);
  return out;
}

/** @param {import("./read.js").PartRead} p @returns {Array<[string, string] | string>} a pair is a path and its value, padded together */
function partRows(p) {
  /** @type {Array<[string, string] | string>} */
  let rows;
  if (p.state === null) rows = [[p.part, "no state: its init failed"]];
  else {
    const all = /** @type {Array<[string, unknown]>} */ (typeof p.state === "object" && !Array.isArray(p.state) ? Object.entries(p.state) : []);
    const found = all.length ? all.reduce((out, [key, x]) => fields(`${p.part}.${key}`, x, out), /** @type {Array<[string, string]>} */ ([])) : [/** @type {[string, string]} */ ([p.part, shown(p.state)])];
    rows = found.length > MAX_ROWS ? [...found.slice(0, MAX_ROWS), `${p.part}  … ${found.length - MAX_ROWS} more fields are not printed: --json has all`] : found;
  }
  if (p.text !== null) rows.push(`text      ${p.part}`, ...p.text.replace(/\n$/, "").split("\n").map((line) => `  | ${line}`));
  if (p.stopped) rows.push(`stopped   ${p.part} at ${p.stopped.at === null ? "init" : `T=${p.stopped.at}`}: this is its last state`);
  return rows;
}

/** @param {import("./read.js").TapRead} tap @param {string} at @returns {Array<[string, string] | string>} */
function tapRows(tap, at) {
  if (tap.kind === "value") return [[tap.address, shown(tap.value)]];
  const n = tap.records.length;
  const head = `tap       ${tap.address}: ${n ? `${n} record${n === 1 ? "" : "s"}` : "no records"} by T=${at}`;
  const width = Math.max(0, ...tap.records.map((r) => r.T.length));
  const row = (/** @type {{ T: string, record: unknown }} */ r) => `${tap.address}  T=${r.T.padEnd(width)}  ${shown(r.record)}`;
  if (n <= MAX_ROWS) return [head, ...tap.records.map(row)];
  const half = MAX_ROWS / 2;
  return [head, ...tap.records.slice(0, half).map(row), `${tap.address}  … ${n - MAX_ROWS} records between are not printed: --json has all, and --at <T> ends sooner`, ...tap.records.slice(-half).map(row)];
}

/** @param {Read} read @returns {string[]} */
export function readRows(read) {
  const rows = [...(read.state ?? []).flatMap(partRows), ...(read.taps ?? []).flatMap((t) => tapRows(t, read.at))];
  const width = Math.max(0, ...rows.map((r) => (typeof r === "string" ? 0 : r[0].length)));
  return [
    `read      at T=${read.at}: every instant at or before it${read.asked === undefined ? "" : ` (the play was cut before --at ${read.asked})`}`,
    ...rows.map((r) => (typeof r === "string" ? r : `${r[0].padEnd(width)}  ${r[1]}`)),
  ];
}
