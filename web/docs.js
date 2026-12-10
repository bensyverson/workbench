// What the page file's documents open as: the object `encodeOpen` writes for the core's `load_texts`, so the editor bar's
// file picker lists the Program, every package file and every page of the book (a document whose role is "book"). Pure: the
// page's boot reads the documents and the text it holds.

/**
 * A document of the page file: a file of text (`text`), or one that is not (`bytes`: a picture, a ROM), of a package or
 * a book page or neither (the Program).
 * @typedef {{ name: string, text?: string, bytes?: Uint8Array, package?: string, role?: string }} PageDoc
 */

/** The path prefixes that say what a plain-text document is (`docsOfPlain`). */
const PACKAGE_PREFIX = "packages/";
const BOOK_PREFIX = "book/";

/** The one encoding a document may name besides plain text (`data-wb-encoding`, `"encoding"` in `#wb-docs`). */
const BASE64 = "base64";

/**
 * Base64 as bytes. A page file is persisted, so what is not base64 is refused, not read as far as it goes.
 * @param {string} data
 * @param {string} path the document, named in the refusal
 * @returns {Uint8Array}
 */
function bytesOfBase64(data, path) {
  let binary;
  try {
    binary = atob(data);
  } catch {
    throw new Error(`${path}: the document says it is base64 and is not`);
  }
  return Uint8Array.from(binary, (c) => c.charCodeAt(0));
}

/**
 * The document for a name, its content and the encoding its element or entry names (`undefined`: plain text).
 * @param {string} path the document's path in the page file
 * @param {string} name
 * @param {string | undefined} encoding
 * @param {string} content
 * @param {{ package?: string, role?: string }} where
 * @returns {PageDoc}
 */
function docOf(path, name, encoding, content, where) {
  if (encoding === undefined) return { name, text: content, ...where };
  if (encoding !== BASE64) throw new Error(`${path}: the encoding "${encoding}" is not one a page file holds (only ${BASE64})`);
  return { name, bytes: bytesOfBase64(content, path), ...where };
}

/**
 * The page file's documents from the elements of a loader page, in order: `book/<file>` is a book page,
 * `packages/<label>/<path>` a file of that package, any other path a Program. One newline right after the opening tag
 * is not text, so a file may start on its own line. An element with an `encoding` holds that file as base64 (the
 * `data-wb-encoding` attribute) — the writer uses it for a file that is not UTF-8 and for one holding a CR or a NUL,
 * the HTML parser's rewrites of a script's text, a Program included; an encoding the page does not know, or data that
 * is not base64, throws.
 * @param {Array<{ path: string, text: string, encoding?: string | null }>} items
 * @returns {PageDoc[]}
 */
export function docsOfPlain(items) {
  return items.map(({ path, text: raw, encoding }) => {
    const enc = encoding ?? undefined;
    const text = enc === undefined && raw.startsWith("\n") ? raw.slice(1) : raw;
    if (path.startsWith(PACKAGE_PREFIX)) {
      const rest = path.slice(PACKAGE_PREFIX.length);
      const slash = rest.indexOf("/");
      if (slash > 0) return docOf(path, rest.slice(slash + 1), enc, text, { package: rest.slice(0, slash) });
    }
    if (path.startsWith(BOOK_PREFIX)) return docOf(path, path, enc, text, { role: "book" });
    return docOf(path, path, enc, text, {});
  });
}

/**
 * The page file's documents from the `#wb-docs` list of a single-file page: the same documents `docsOfPlain` reads.
 * @param {Array<{ name: string, text?: string, encoding?: string, data?: string, package?: string, role?: string }>} list
 * @returns {PageDoc[]}
 */
export function docsOfJson(list) {
  return list.map((d) => {
    const where = { ...(d.package !== undefined ? { package: d.package } : {}), ...(d.role !== undefined ? { role: d.role } : {}) };
    const content = d.encoding === undefined ? d.text : d.data;
    if (typeof content !== "string") throw new Error(`${d.name}: the entry holds no ${d.encoding === undefined ? "text" : "data"}`);
    return docOf(d.name, d.name, d.encoding, content, where);
  });
}

/**
 * The text of a document: plain text as it is, or the bytes of one the page holds as base64 because the HTML parser
 * would rewrite them in plain text (a CR or a NUL) decoded, which is the file's own text back. A document with neither
 * has no text: "". Only a Program's text is asked for; a picture's or a ROM's bytes are never run through it.
 * @param {PageDoc} d
 * @returns {string}
 */
export function textOf(d) {
  // a byte-order mark is part of the file's text, as in a plain-text element
  return d.text ?? (d.bytes ? new TextDecoder("utf-8", { ignoreBOM: true }).decode(d.bytes) : "");
}

/**
 * @param {PageDoc[]} docs the page file's documents, in order
 * @param {string} docName the Program's name when the page file names no document of no package
 * @param {string} text the text the page holds for the document named `docName`
 * @returns {{ program: { name: string, text: string }, packages: Array<{ label: string, files: Array<{ path: string, bytes: Uint8Array }> }>, book: Array<{ path: string, bytes: Uint8Array }> }}
 */
export function openOfDocs(docs, docName, text) {
  const enc = new TextEncoder();
  /** @param {PageDoc} d */
  const bytesOf = (d) => d.bytes ?? enc.encode(d.text ?? "");
  const held = docs.map((d) => (d.package || d.role === "book" || d.name !== docName ? d : { ...d, text }));
  const first = held.find((d) => !d.package && d.role !== "book");
  const book = held.filter((d) => d.role === "book").map((d) => ({ path: d.name, bytes: bytesOf(d) }));
  /** @type {Array<{ label: string, files: Array<{ path: string, bytes: Uint8Array }> }>} */
  const packages = [];
  for (const d of held) {
    if (!d.package || d.role === "book") continue;
    let p = packages.find((x) => x.label === d.package);
    if (!p) packages.push((p = { label: d.package, files: [] }));
    p.files.push({ path: d.name, bytes: bytesOf(d) });
  }
  return { program: first ? { name: first.name, text: textOf(first) } : { name: docName, text }, packages, book };
}
