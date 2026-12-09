// What the page file's documents open as: the object `encodeOpen` writes for the core's `load_texts`, so the editor bar's
// file picker lists the Program, every package file and every page of the book (a document whose role is "book"). Pure: the
// page's boot reads the documents and the text it holds.

/** The path prefixes that say what a plain-text document is (`docsOfPlain`). */
const PACKAGE_PREFIX = "packages/";
const BOOK_PREFIX = "book/";

/**
 * The page file's documents from the plain-text elements of a loader page, in order: `book/<file>` is a book page,
 * `packages/<label>/<path>` a file of that package, any other path a Program. One newline right after the opening tag
 * is not text, so a file may start on its own line.
 * @param {Array<{ path: string, text: string }>} items
 * @returns {Array<{ name: string, text: string, package?: string, role?: string }>}
 */
export function docsOfPlain(items) {
  return items.map(({ path, text: raw }) => {
    const text = raw.startsWith("\n") ? raw.slice(1) : raw;
    if (path.startsWith(PACKAGE_PREFIX)) {
      const rest = path.slice(PACKAGE_PREFIX.length);
      const slash = rest.indexOf("/");
      if (slash > 0) return { name: rest.slice(slash + 1), text, package: rest.slice(0, slash) };
    }
    if (path.startsWith(BOOK_PREFIX)) return { name: path, text, role: "book" };
    return { name: path, text };
  });
}

/**
 * @param {Array<{ name: string, text: string, package?: string, role?: string }>} docs the page file's documents, in order
 * @param {string} docName the Program's name when the page file names no document of no package
 * @param {string} text the text the page holds for the document named `docName`
 * @returns {{ program: { name: string, text: string }, packages: Array<{ label: string, files: Array<{ path: string, bytes: Uint8Array }> }>, book: Array<{ path: string, bytes: Uint8Array }> }}
 */
export function openOfDocs(docs, docName, text) {
  const enc = new TextEncoder();
  const held = docs.map((d) => (d.package || d.role === "book" || d.name !== docName ? d : { ...d, text }));
  const first = held.find((d) => !d.package && d.role !== "book");
  const book = held.filter((d) => d.role === "book").map((d) => ({ path: d.name, bytes: enc.encode(d.text) }));
  /** @type {Array<{ label: string, files: Array<{ path: string, bytes: Uint8Array }> }>} */
  const packages = [];
  for (const d of held) {
    if (!d.package || d.role === "book") continue;
    let p = packages.find((x) => x.label === d.package);
    if (!p) packages.push((p = { label: d.package, files: [] }));
    p.files.push({ path: d.name, bytes: enc.encode(d.text) });
  }
  return { program: first ? { name: first.name, text: first.text } : { name: docName, text }, packages, book };
}
