// The page's file input and drop (bench/HOST.md [host.file-control], [host.gestures]). A browser opens a picker only
// inside the person's own click, and takes a drop only where a dragover said so, so the elements say what they take in
// attributes the core writes (`data-wb-pick`, `data-wb-accept`, `data-wb-multiple`, `data-wb-drop`) and this reads
// them. What the files are and whether they are taken is the core's to say.
import { VIEW_NODE_BASE } from "./abi.js";

/** @typedef {{ name: string, type: string, bytes: Uint8Array }} GivenFile */

/** What a drag carries when it carries files (a browser fact). */
const FILES = "Files";

/**
 * @param {Document} doc
 * @param {{ idOf: (el: Element) => number | undefined, give: (node: number, control: string, files: GivenFile[]) => void, say: (text: string) => void }} hooks
 *   `idOf` is the core's id of an element, `give` hands the files of one pick or drop to the run worker.
 */
export function createFiles(doc, { idOf, give, say }) {
  /** The input of the picker last opened: a cancelled one is left behind until the next. @type {HTMLInputElement | null} */
  let open = null;

  /**
   * The element at or above `from` that says `attr`, with its core id and the Control it names; null when none does, when
   * its name is empty (a sender inside a picker) or when it is not one of the live views' elements.
   * @param {EventTarget | null} from
   * @param {string} attr
   */
  const named = (from, attr) => {
    const el = /** @type {Element | null} */ (/** @type {any} */ (from)?.closest?.(`[${attr}]`) ?? null);
    if (!el) return null;
    const control = el.getAttribute(attr);
    const node = idOf(el);
    return control && node !== undefined && node >= VIEW_NODE_BASE ? { el, control, node } : null;
  };

  /**
   * Reads the files and gives them together; a file that cannot be read (a folder) is said and nothing is given.
   * @param {number} node
   * @param {string} control
   * @param {Iterable<File>} files
   */
  const read = async (node, control, files) => {
    const list = Array.from(files);
    if (!list.length) return;
    const out = [];
    for (const f of list) {
      try {
        out.push({ name: f.name, type: f.type, bytes: new Uint8Array(await f.arrayBuffer()) });
      } catch {
        say(`${f.name} could not be read.`);
        return;
      }
    }
    give(node, control, out);
  };

  doc.addEventListener("click", (e) => {
    const hit = named(e.target, "data-wb-pick");
    if (!hit) return;
    open?.remove();
    const input = /** @type {HTMLInputElement} */ (doc.createElement("input"));
    input.type = "file";
    input.accept = hit.el.getAttribute("data-wb-accept") ?? "";
    input.multiple = hit.el.hasAttribute("data-wb-multiple");
    input.style.display = "none";
    input.addEventListener("change", () => {
      void read(hit.node, hit.control, input.files ?? []);
      input.remove();
    });
    // Safari opens a picker only for an input in the document
    doc.body.appendChild(input);
    open = input;
    input.click();
  });

  /** @param {DragEvent} e */
  const carriesFiles = (e) => !!e.dataTransfer && Array.from(e.dataTransfer.types).includes(FILES);

  for (const type of /** @type {const} */ (["dragenter", "dragover"])) {
    doc.addEventListener(type, (e) => {
      if (!carriesFiles(e)) return;
      // taken everywhere, so a drop that misses a target cannot replace the page with the file
      e.preventDefault();
      /** @type {DataTransfer} */ (e.dataTransfer).dropEffect = named(e.target, "data-wb-drop") ? "copy" : "none";
    });
  }
  doc.addEventListener("drop", (e) => {
    if (!carriesFiles(e)) return;
    e.preventDefault();
    const hit = named(e.target, "data-wb-drop");
    if (hit) void read(hit.node, hit.control, /** @type {DataTransfer} */ (e.dataTransfer).files);
  });
}
