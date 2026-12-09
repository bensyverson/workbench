// What the page file's documents open as: the object `encodeOpen` writes for the core's `load_texts`, so the editor bar's
// file picker lists the Program, every package file and every page of the book (a document whose role is "book"). Pure: the
// page's boot reads the documents and the text it holds.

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
