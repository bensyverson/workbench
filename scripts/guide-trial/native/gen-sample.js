// The sample CSV of the native legs: 3,000 rows, the same bytes every time (a fixed-seed generator).
// Columns: id, name and city (words), qty and price (numbers; some prices empty), note (words, some quoted with a comma).
// Usage: node gen-sample.js [<file>]      Prints to stdout without a file.
import { writeFileSync } from "node:fs";

export const HEADER = ["id", "name", "city", "qty", "price", "note"];
const NAMES = ["Anna", "Bruno", "Chen", "Dalia", "Emil", "Farah", "Goran", "Hana", "Ivo", "Juno", "Kofi", "Lena"];
const CITIES = ["Oslo", "Lima", "Pune", "Kyiv", "Osaka", "Quito", "Accra", "Perth"];
const NOTES = ["", "gift", "red, large", "late", "fragile", "say \"hi\"", "", "bulk"];

/** @returns {string} the whole file */
export function sample(rows = 3000) {
  let s = 12345;
  const next = (/** @type {number} */ n) => {
    s = (Math.imul(s, 1103515245) + 12345) >>> 0;
    return (s >>> 8) % n;
  };
  const cell = (/** @type {string} */ v) => (/[",\n]/.test(v) ? `"${v.replaceAll('"', '""')}"` : v);
  const lines = [HEADER.join(",")];
  for (let i = 1; i <= rows; i++) {
    const price = next(10) === 0 ? "" : (next(20000) / 100).toFixed(2);
    lines.push([i, NAMES[next(NAMES.length)], CITIES[next(CITIES.length)], next(500), price, NOTES[next(NOTES.length)]].map((v) => cell(String(v))).join(","));
  }
  return `${lines.join("\n")}\n`;
}

if (process.argv[1] && import.meta.url === new URL(process.argv[1], "file:").href) {
  const out = process.argv[2];
  if (out) writeFileSync(out, sample());
  else process.stdout.write(sample());
}
