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

/** The query the kit page opens an entry with: its workbench file, or its package alone on its preset. @param {{ name: string, preset?: string }} entry */
export const galleryQuery = ({ name, preset }) =>
  preset ? `?packages=gallery/${name}/&preset=${encodeURIComponent(preset)}` : `?workbench=gallery/${name}/workbench.js`;

/**
 * The gallery's page: the kit page's markup with a picker in its header bar. The choice is the plain `#name` hash, and
 * changing it reloads the page, so each choice starts from nothing.
 * @param {string} indexHtml  kit/page/host/index.html
 * @param {{ name: string, title: string, about: string, group?: string, preset?: string }[]} entries
 */
export function galleryPage(indexHtml, entries) {
  const app = /<div id="app">[\s\S]*?(?=\n<script)/.exec(indexHtml)?.[0];
  if (!app) throw new Error(`kit/page/host/index.html has no <div id="app"> followed by its script`);
  const list = entries.map(({ name, title, about, group, preset }) => ({ name, title, about, group: group ?? "", query: galleryQuery({ name, preset }) }));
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
