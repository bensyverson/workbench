// Writes the comparison inputs (the same bytes every time): a log of 400 lines, the same 15 times over, a log with a CRLF
// line that has no shape, 300 notes in three languages, a short CRLF notes file and an empty file.
// Usage: node gen-inputs.js <dir>
import { mkdirSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";

const out = resolve(process.argv[2] ?? "");
mkdirSync(out, { recursive: true });

let seed = 7;
/** @template T @param {T[]} list @returns {T} */
function choose(list) {
  seed = (seed * 48271) % 2147483647;
  return /** @type {T} */ (list[seed % list.length]);
}
const two = (/** @type {number} */ n) => String(n).padStart(2, "0");

const levels = ["INFO", "WARN", "ERROR", "DEBUG"];
const messages = [
  "user=12 request timeout after 340ms",
  "user=7 Connection REFUSED by upstream",
  "cache miss for key abc",
  "Timed Out waiting for lock (1200ms)",
  "Straße closed: STRASSE and ẞ variants",
  "ΟΔΟΣ οδός ΣΟΦΙΑ σοφία",
  "İstanbul istanbul ISTANBUL",
  "temperature 300 K (Kelvin sign) and ſ long s",
  "Üben mit Äpfeln",
  "payment accepted for user=99",
  "disk usage 91 percent",
];
const notes = [
  "Buy milk and BREAD",
  "Die Straße ist lang, die STRASSE auch",
  "Grüße aus München; MÜNCHEN ruft",
  "Η οδός ΟΔΟΣ της Σοφίας",
  "Call Σοφία about the σοφια project",
  "Meeting İstanbul istanbul",
  "Kelvin: 300 K and ſimple long s",
  "nothing special here",
  "über ÜBER Über",
];

const log = Array.from({ length: 400 }, (_, i) => {
  const at = `2026-03-${two(1 + Math.floor(i / 200))}T${two(i % 24)}:${two((i * 7) % 60)}:${two((i * 13) % 60)}Z`;
  return `${at} ${choose(levels)} ${choose(messages)}\n`;
}).join("");

writeFileSync(join(out, "log.txt"), log);
writeFileSync(join(out, "log6k.txt"), log.repeat(15));
writeFileSync(join(out, "log-crlf-bad.txt"), "2026-03-01T00:00:00Z INFO fine line\r\nthis line has no shape\r\n2026-03-01T00:00:01Z ERROR user=3 boom\r\n");
writeFileSync(join(out, "notes.txt"), Array.from({ length: 300 }, (_, i) => `${choose(notes)} #${i}\n`).join(""));
writeFileSync(join(out, "crlf.txt"), "Haus am See\r\n\r\nEin HAUS im Wald\r\nΟΔΟΣ και οδός\r\nStraße\r\n");
writeFileSync(join(out, "empty.txt"), "");
