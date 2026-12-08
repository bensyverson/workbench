// Rule 3: resolves a parsed link's names against a scanned workbench (see sources.mjs). `edit`'s find text
// and its result are rule 4's, `set?path` is read by hand.
import { readFileSync, existsSync } from "node:fs";
import { join, normalize, isAbsolute } from "node:path";

/** The panes every workbench has (the draft's `show` row). */
export const KIT_PANES = ["editor", "controls", "timeline", "diagnostics", "ask", "book"];

/** The kinds of Control and the arguments that fit them; a kind not listed accepts any form. */
const CONTROL_FORM = /** @type {Record<string, string>} */ ({ number: "value", choice: "value", text: "value", buttons: "press", triggers: "index" });

/** @typedef {import("./sources.mjs").Workbench} Workbench */
/** @typedef {{ stem: string, headings: string[] }} Page */

/** @param {string} s */
export const slug = (s) => s.toLowerCase().replace(/[^\p{L}\p{N} -]/gu, "").trim().replace(/ /g, "-");

/** A name as the workbench file scopes it: bare, or `<part>.<name>` for a `let` of the entry.
 * @param {string} name @param {Iterable<string>} known @param {Workbench} wb */
function inScope(name, known, wb) {
  const set = new Set(known);
  if (set.has(name)) return true;
  const dot = name.indexOf(".");
  return dot > 0 && wb.lets.has(name.slice(0, dot)) && set.has(name.slice(dot + 1));
}

/** @param {Iterable<string>} xs */
const list = (xs) => {
  const a = [...xs];
  return a.length ? `known: ${a.slice(0, 10).join(", ")}${a.length > 10 ? ", ..." : ""}` : "there are none";
};

/** A file named by a link, as a path inside the workbench or an error.
 * @param {Workbench} wb @param {string} file
 * @returns {{ path: string } | { error: string }} */
export function workbenchFile(wb, file) {
  const n = normalize(file);
  if (isAbsolute(n) || n.startsWith("..")) return { error: `file "${file}" is outside the workbench` };
  if (!wb.files.has(n)) return { error: `no file "${file}" (${list([...wb.files].filter((f) => f.endsWith(".bench")))})` };
  return { path: join(wb.root, n) };
}

/** @param {string} text @param {string} needle */
export const countOf = (text, needle) => (needle === "" ? 0 : text.split(needle).length - 1);

/**
 * @param {import("./links.mjs").ParsedLink} link a link that parsed
 * @param {Workbench} wb
 * @param {Page[]} pages
 * @returns {{ errors: string[], byHand?: boolean }}
 */
export function resolveLink(link, wb, pages) {
  const { verb, args } = link;
  /** @type {string[]} */
  const errors = [];
  switch (verb) {
    case "open": {
      const pub = wb.pubLets.has(args.name);
      const ex = wb.examples.has(args.name);
      if (pub && ex) errors.push(`"${args.name}" is both a Program of the entry and an example`);
      else if (!pub && !ex) errors.push(`no Program or example "${args.name}" (${list([...wb.pubLets, ...wb.examples])})`);
      break;
    }
    case "set": {
      if (args.path !== undefined) return { errors, byHand: true };
      const range = wb.params.get(args.param);
      if (!range) errors.push(`no param "${args.param}" (${list(wb.params.keys())})`);
      else {
        const v = Number(args.value.replace(/_/g, ""));
        if (args.value.trim() === "" || Number.isNaN(v)) errors.push(`value "${args.value}" is not a number`);
        else if (range.lo !== undefined && range.hi !== undefined && (v < range.lo || v > range.hi)) {
          errors.push(`value ${args.value} is outside ${range.lo}...${range.hi}`);
        }
      }
      break;
    }
    case "control": {
      if (!inScope(args.name, wb.controls.keys(), wb)) {
        errors.push(`no control "${args.name}" (${list(wb.controls.keys())})`);
        break;
      }
      const kind = wb.controls.get(args.name.slice(args.name.indexOf(".") + 1)) ?? wb.controls.get(args.name);
      const want = kind ? CONTROL_FORM[kind] : undefined;
      const given = "value" in args ? "value" : "press" in args ? "press" : "index";
      if (want && want !== given) errors.push(`control "${args.name}" is a ${kind}: use ${want === "index" ? "index=&hold=" : `${want}=`}, not ${given}`);
      break;
    }
    case "action":
      if (!inScope(args.name, wb.actions, wb)) errors.push(`no action "${args.name}" (${list(wb.actions)})`);
      break;
    case "show":
      if (!KIT_PANES.includes(args.pane) && !inScope(args.pane, wb.views, wb)) {
        errors.push(`no pane "${args.pane}" (${list([...wb.views, ...KIT_PANES])})`);
      }
      break;
    case "reveal": {
      const f = workbenchFile(wb, args.file);
      if ("error" in f) {
        errors.push(f.error);
        break;
      }
      const text = readFileSync(f.path, "utf8");
      if (args.name !== undefined) {
        const decl = new RegExp(`(?:^|[\\s;{])(?:pub\\s+)?(?:let|fn|ui|language|control|action|type|struct|enum|const|var)\\s+${args.name.replace(/[^\w]/g, "\\$&")}\\b`, "g");
        const n = (text.match(decl) ?? []).length;
        if (n === 0) errors.push(`no declaration "${args.name}" in ${args.file}`);
        else if (n > 1) errors.push(`declaration "${args.name}" occurs ${n} times in ${args.file}`);
      } else {
        const n = countOf(text, args.find);
        if (n === 0) errors.push(`find text not found in ${args.file}`);
        else if (n > 1) errors.push(`find text occurs ${n} times in ${args.file}`);
      }
      break;
    }
    case "book": {
      const page = pages.find((p) => p.stem === args.page);
      if (!page) errors.push(`no page "${args.page}" (${list(pages.map((p) => p.stem))})`);
      else if (args.at !== undefined && !page.headings.includes(args.at)) errors.push(`no heading "${args.at}" in page "${args.page}" (${list(page.headings)})`);
      break;
    }
    case "play": {
      const p = normalize(args.log);
      const full = join(wb.root, p);
      if (!p.startsWith("book/") || !existsSync(full)) errors.push(`no log "${args.log}" (a play link names book/<story>.json)`);
      else {
        try {
          JSON.parse(readFileSync(full, "utf8"));
        } catch {
          errors.push(`log "${args.log}" is not JSON`);
        }
      }
      break;
    }
    case "seek": {
      const t = Number(args.t);
      if (Number.isNaN(t) || t < 0) errors.push(`t=${args.t} is not a time of 0 or more`);
      else if (!wb.hasClock) errors.push("seek in a workbench with no clock (.clock(.none))");
      break;
    }
    case "pause":
    case "resume":
      if (!wb.hasClock) errors.push(`${verb} in a workbench with no clock (.clock(.none))`);
      break;
    case "ask":
      if (args.q.trim() === "") errors.push("ask with no words");
      break;
    default:
      break;
  }
  return { errors };
}
