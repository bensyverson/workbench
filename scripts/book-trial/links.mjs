// Reads a book page's links and fences, and parses a `wb:` link against the draft's verb table (rule 2).
// Plain ES module with no Node built-ins: a leg runs it with no repo.

/**
 * @typedef {{ req?: string[], opt?: string[], exactlyOne?: string[], control?: boolean }} VerbSpec
 * @typedef {{ text: string, target: string, line: number, spaces: boolean, unclosed: boolean }} Link
 * @typedef {{ lang: string, file?: string, body: string, line: number }} Fence
 * @typedef {{ verb: string, args: Record<string, string>, errors: string[] }} ParsedLink
 */

/** The draft's table (BOOK-DRAFT.md, "Live links"): the verbs and each one's argument names. */
export const VERBS = /** @type {Record<string, VerbSpec>} */ ({
  open: { req: ["name"] },
  set: { req: ["value"], exactlyOne: ["param", "path"] },
  control: { req: ["name"], control: true },
  show: { req: ["pane"] },
  reveal: { req: ["file"], exactlyOne: ["name", "find"] },
  book: { req: ["page"], opt: ["at"] },
  edit: { req: ["file", "find", "with"] },
  action: { req: ["name"] },
  seek: { req: ["t"] },
  pause: {},
  resume: {},
  play: { req: ["log"] },
  ask: { req: ["q"] },
});

const CONTROL_ARGS = ["value", "press", "index", "hold"];

/** @param {string} v */
const decode = (v) => {
  try {
    return decodeURIComponent(v);
  } catch {
    return v;
  }
};

/**
 * Parses `wb:<verb>?<k>=<v>&...`. Never throws: problems are in `errors`.
 * @param {string} target
 * @returns {ParsedLink}
 */
export function parseLink(target) {
  /** @type {string[]} */
  const errors = [];
  /** @type {Record<string, string>} */
  const args = {};
  const rest = target.replace(/^wb:/, "");
  const q = rest.indexOf("?");
  const verb = q < 0 ? rest : rest.slice(0, q);
  const spec = VERBS[verb];
  if (!spec) return { verb, args, errors: [`unknown verb "${verb}" (verbs: ${Object.keys(VERBS).join(", ")})`] };
  const allowed = new Set([...(spec.req ?? []), ...(spec.opt ?? []), ...(spec.exactlyOne ?? []), ...(spec.control ? CONTROL_ARGS.concat("name") : [])]);
  for (const pair of q < 0 || q === rest.length - 1 ? [] : rest.slice(q + 1).split("&")) {
    const eq = pair.indexOf("=");
    if (eq < 1) {
      errors.push(`argument "${pair}" is not name=value`);
      continue;
    }
    const k = pair.slice(0, eq);
    if (k in args) errors.push(`argument "${k}" twice`);
    else if (!allowed.has(k)) errors.push(`unknown argument "${k}" for ${verb} (arguments: ${[...allowed].join(", ") || "none"})`);
    args[k] = decode(pair.slice(eq + 1));
  }
  if (errors.length) return { verb, args, errors };
  for (const k of spec.req ?? []) if (!(k in args)) errors.push(`${verb} needs ${k}=`);
  if (spec.exactlyOne) {
    const given = spec.exactlyOne.filter((k) => k in args);
    if (given.length > 1) errors.push(`${verb} takes ${spec.exactlyOne.join("= or ")}=, not both`);
    if (given.length === 0) errors.push(`${verb} needs ${spec.exactlyOne.join(" or ")}`);
  }
  if (spec.control) {
    const forms = ["value" in args, "press" in args, "index" in args || "hold" in args].filter(Boolean).length;
    if (forms !== 1) errors.push("control takes one of value=, press= or index=&hold=");
    else if (("index" in args) !== ("hold" in args)) errors.push("control index= and hold= go together");
  }
  return { verb, args, errors };
}

/** Blanks fenced code and inline code with spaces, keeping line numbers.
 * @param {string} md */
function maskCode(md) {
  let fenced = false;
  return md
    .split("\n")
    .map((l) => {
      if (/^\s*(```|~~~)/.test(l)) {
        fenced = !fenced;
        return " ".repeat(l.length);
      }
      return fenced ? " ".repeat(l.length) : l.replace(/`[^`\n]*`/g, (m) => " ".repeat(m.length));
    })
    .join("\n");
}

/**
 * Inline links `[text](target)` outside code, in order. A target runs to its balanced `)`, so `f(1)` survives.
 * @param {string} md
 * @returns {Link[]}
 */
export function extractLinks(md) {
  const text = maskCode(md);
  /** @type {Link[]} */
  const links = [];
  const open = /\[([^\]\n]*)\]\(/g;
  for (let m = open.exec(text); m; m = open.exec(text)) {
    let i = m.index + m[0].length;
    const start = i;
    let depth = 1;
    while (i < text.length && text[i] !== "\n" && depth > 0) {
      if (text[i] === "(") depth++;
      else if (text[i] === ")") depth--;
      i++;
    }
    const line = text.slice(0, m.index).split("\n").length;
    if (depth !== 0) {
      // Markdown does not make a link of this; a wb: one is kept so the check can say why it is dead.
      if (md.startsWith("wb:", start)) links.push({ text: m[1], target: md.slice(start, i), line, spaces: false, unclosed: true });
      continue;
    }
    const target = md.slice(start, i - 1);
    links.push({ text: m[1], target, line, spaces: /\s/.test(target) && !target.startsWith("<"), unclosed: false });
    open.lastIndex = i;
  }
  return links;
}

/**
 * Fenced code blocks, with the info string's language and `file=` attribute.
 * @param {string} md
 * @returns {Fence[]}
 */
export function extractFences(md) {
  /** @type {Fence[]} */
  const fences = [];
  const lines = md.split("\n");
  for (let i = 0; i < lines.length; i++) {
    const m = /^\s*(```|~~~)\s*(.*)$/.exec(lines[i]);
    if (!m) continue;
    const info = m[2].trim().split(/\s+/);
    const body = [];
    let j = i + 1;
    while (j < lines.length && !/^\s*(```|~~~)\s*$/.test(lines[j])) body.push(lines[j++]);
    const file = info.find((w) => w.startsWith("file="))?.slice(5);
    fences.push({ lang: info[0] ?? "", file, body: body.length ? body.join("\n") + "\n" : "", line: i + 1 });
    i = j;
  }
  return fences;
}
