// The gallery's rules and page: the manifest (examples/gallery/gallery.json), the query each composition opens with, and
// the picker page. Text in, text out; build.js does the reading and writing.

/** Words the artifact's address space keeps for itself: a hash may not be one, nor start `comment-`. */
export const RESERVED_NAMES = Object.freeze(["settings", "sidebar", "customize", "upgrade", "downloads"]);

/**
 * The manifest's rules: each entry is `{ name, title, about, path, group?, preset? }`. A name is ASCII letters, digits
 * and hyphens, so it is a plain `#name` and a folder name; it is not reserved and is unique. `path` is the entry's
 * folder in the repository; with `preset` the folder is one package played alone.
 * @param {any[]} entries
 */
export function checkManifest(entries) {
  if (!Array.isArray(entries) || entries.length === 0) throw new Error("the gallery manifest is empty: no composition to show");
  const seen = new Set();
  for (const e of entries) {
    const name = e?.name;
    if (typeof name !== "string" || !/^[A-Za-z0-9-]+$/.test(name)) throw new Error(`gallery name ${JSON.stringify(name)}: only ASCII letters, digits and hyphens`);
    if (RESERVED_NAMES.includes(name.toLowerCase()) || /^comment-/i.test(name)) throw new Error(`gallery name "${name}" is a reserved name of the artifact's address`);
    if (seen.has(name)) throw new Error(`gallery name "${name}" is listed twice`);
    seen.add(name);
    for (const key of ["title", "about", "path"]) if (typeof e[key] !== "string" || !e[key]) throw new Error(`gallery entry "${name}" has no ${key}`);
  }
}

/**
 * Entries that stay in the manifest and the repository but are not built into the artifact, which the platform limits to
 * 511 files a version: the two strings trial legs, and `survey`, which is the survey artifact (scripts/slice-artifact's
 * other build). With the duplicate package copies shared and the refusal modules dropped, the trial legs alone leave 515.
 */
export const LEFT_OUT = Object.freeze(["strings-parser-r2", "strings-layout", "survey"]);

/** The manifest's entries that are built, in the manifest's order. @template {{ name: string }} T @param {T[]} entries */
export const builtEntries = (entries) => entries.filter((e) => !LEFT_OUT.includes(e.name));

/**
 * A package's files without the modules its manifest lists under `refusals` (the kit's own checks run them; the page
 * does not, kit/page/host README) and without their `files` entries, so no file the manifest lists is missing. A package
 * with an `origin` keeps them all: its origin is the record of what arrived, which a package short of files would read
 * as modified from, and the record is not ours to shorten.
 * @template {string | Uint8Array} T @param {Record<string, T>} files  by path, with `wb-package.json`
 * @returns {Record<string, T>}
 */
export function withoutRefusals(files) {
  const raw = files["wb-package.json"];
  const manifest = JSON.parse(typeof raw === "string" ? raw : new TextDecoder().decode(raw));
  /** @type {string[]} */
  const modules = (manifest.refusals ?? []).map((/** @type {{ module: string }} */ r) => r.module);
  if (!modules.length || manifest.origin) return files;
  delete manifest.refusals;
  for (const m of modules) delete manifest.files?.[m];
  const text = `${JSON.stringify(manifest, null, 2)}\n`;
  const out = Object.fromEntries(Object.entries(files).filter(([p]) => !modules.includes(p)));
  out["wb-package.json"] = /** @type {T} */ (typeof raw === "string" ? text : new TextEncoder().encode(text));
  return out;
}

/**
 * The query the kit page opens an entry with: its workbench file, or its package alone on its preset, in `folder` (under
 * gallery/; the entry's name when it has none of its own).
 * @param {{ name: string, preset?: string, folder?: string }} entry
 */
export const galleryQuery = ({ name, preset, folder }) =>
  preset ? `?packages=gallery/${folder ?? name}/&preset=${encodeURIComponent(preset)}` : `?workbench=gallery/${name}/workbench.js`;

/**
 * Where each package is built, once however many entries play it. A workbench entry's copy is its file and the packages
 * it imports; a preset entry whose path is one of those packages shares that package's folder, and preset entries over
 * one other path share the first's.
 * @param {{ name: string, path: string, preset?: string }[]} entries
 * @param {Record<string, string[]>} imports  a workbench entry's imported package names, by entry name
 * @returns {{ folders: Record<string, string>, copies: { from: string, to: string, alone: boolean }[] }}
 *   `folders`: a preset entry's folder under gallery/; `copies`: what to read from the repository and where to put it
 */
export function sharedFolders(entries, imports) {
  /** @type {Map<string, string>} */
  const byPath = new Map();
  /** @type {{ from: string, to: string, alone: boolean }[]} */
  const copies = [];
  for (const e of entries.filter((x) => !x.preset)) {
    copies.push({ from: e.path, to: `gallery/${e.name}`, alone: false });
    for (const pkg of imports[e.name] ?? []) if (!byPath.has(`${e.path}/${pkg}`)) byPath.set(`${e.path}/${pkg}`, `${e.name}/${pkg}`);
  }
  /** @type {Record<string, string>} */
  const folders = {};
  for (const e of entries.filter((x) => x.preset)) {
    if (!byPath.has(e.path)) {
      byPath.set(e.path, e.name);
      copies.push({ from: e.path, to: `gallery/${e.name}`, alone: true });
    }
    folders[e.name] = /** @type {string} */ (byPath.get(e.path));
  }
  return { folders, copies };
}

/**
 * The gallery's page: the kit page's markup with a picker in its header bar. The choice is the plain `#name` hash, and
 * changing it reloads the page, so each choice starts from nothing.
 * @param {string} indexHtml  kit/page/host/index.html
 * @param {{ name: string, title: string, about: string, group?: string, preset?: string, folder?: string }[]} entries
 */
export function galleryPage(indexHtml, entries) {
  const app = /<div id="app">[\s\S]*?(?=\n<script)/.exec(indexHtml)?.[0];
  if (!app) throw new Error(`kit/page/host/index.html has no <div id="app"> followed by its script`);
  const list = entries.map(({ name, title, about, group, preset, folder }) => ({ name, title, about, group: group ?? "", query: galleryQuery({ name, preset, folder }) }));
  return `<title>Workbench Gallery</title>
<link rel="stylesheet" href="kit/page/host/host.css">
${app}
<script type="module">
  import { start } from "./kit/page/host/main.js";
  const entries = ${JSON.stringify(list)};
  const here = () => decodeURIComponent(location.hash.slice(1));
  const current = entries.find((e) => e.name === here()) ?? entries[0];
  const bar = document.querySelector("#app .bar");
  const picker = document.createElement("select");
  picker.setAttribute("aria-label", "composition");
  for (const group of [...new Set(entries.map((e) => e.group))]) {
    const parent = group ? Object.assign(document.createElement("optgroup"), { label: group }) : picker;
    for (const e of entries.filter((x) => x.group === group)) parent.append(new Option(e.title, e.name, false, e === current));
    if (parent !== picker) picker.append(parent);
  }
  const about = Object.assign(document.createElement("span"), { className: "dim", textContent: current.about });
  picker.addEventListener("change", () => { location.hash = picker.value; location.reload(); });
  addEventListener("hashchange", () => location.reload());
  bar.querySelector(".brand").after(picker, about);
  start({ importModule: (url) => import(url), search: current.query, claude: window.claude });
</script>
`;
}
