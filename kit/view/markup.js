// A render view's markup, read by the kit: XML-style well-formed text into a small tree, or the one problem that
// stops it. Well formed means every tag is closed (`<input …/>`), every attribute has a quoted value, and `<` and `&`
// in text are written `&lt;` and `&amp;`. That is narrower than what a browser's HTML parser forgives, on purpose: a
// small parser of our own can then check a view in Node, and the shell builds the page from the same tree, so the
// check and the page never read one markup two ways. No DOM, no dependency.

/** @typedef {{ tag: string, attrs: Record<string, string>, children: Array<MarkupNode | string> }} MarkupNode */
/** @typedef {{ ok: true, nodes: Array<MarkupNode | string> } | { ok: false, message: string, line: number, column: number }} MarkupResult */

const ENTITIES = /** @type {Record<string, string>} */ ({ amp: "&", lt: "<", gt: ">", quot: '"', apos: "'" });
const NAME = /[A-Za-z_][\w:.-]*/y;

/** Thrown inside the parser, caught at its edge. */
class MarkupProblem extends Error {
  /** @param {string} message @param {number} at */
  constructor(message, at) { super(message); this.at = at; }
}

/**
 * Parses markup. White space between roots is dropped; other text outside an element is a problem.
 * @param {string} text @returns {MarkupResult}
 */
export function parseMarkup(text) {
  let i = 0;
  /** @param {string} message @param {number} [at] @returns {never} */
  const fail = (message, at = i) => { throw new MarkupProblem(message, at); };

  /** Decodes the references in a run of text or an attribute's value. @param {string} raw @param {number} start */
  const decode = (raw, start) => raw.replace(/&([^;&<\s]*);?/g, (all, name, /** @type {number} */ off) => {
    const at = start + off;
    if (!all.endsWith(";") || name === "") fail("a bare & in text: write &amp;", at);
    if (name[0] === "#") {
      const code = /^#x[0-9a-fA-F]+$/.test(name) ? parseInt(name.slice(2), 16) : /^#[0-9]+$/.test(name) ? Number(name.slice(1)) : NaN;
      if (!(code > 0 && code <= 0x10ffff)) fail(`&${name}; is not a character reference`, at);
      return String.fromCodePoint(code);
    }
    if (!Object.hasOwn(ENTITIES, name)) fail(`&${name}; is not one of &amp; &lt; &gt; &quot; &apos;: write the character itself, or its number (a no-break space is &#160;)`, at);
    return ENTITIES[name];
  });
  /** @returns {string} */
  const name = () => { NAME.lastIndex = i; const m = NAME.exec(text); if (!m) return ""; i += m[0].length; return m[0]; };
  const space = () => { while (i < text.length && /\s/.test(text[i])) i++; };

  /** The children up to the close of `open` (null: the roots). @param {{ tag: string, at: number } | null} open @returns {Array<MarkupNode | string>} */
  function children(open) {
    /** @type {Array<MarkupNode | string>} */
    const out = [];
    for (;;) {
      const lt = text.indexOf("<", i);
      const run = text.slice(i, lt < 0 ? text.length : lt);
      if (run !== "") {
        if (open) out.push(decode(run, i));
        else if (run.trim() !== "") fail("text outside any element: wrap it in one", i + run.search(/\S/));
      }
      if (lt < 0) {
        i = text.length;
        if (open) fail(`<${open.tag}> is never closed: add </${open.tag}>, or write it <${open.tag} …/>`, open.at);
        return out;
      }
      i = lt;
      if (text.startsWith("<!--", i)) {
        const end = text.indexOf("-->", i + 4);
        if (end < 0) fail("a comment is never closed: add -->");
        i = end + 3;
        continue;
      }
      if (text.startsWith("<![CDATA[", i)) fail("a CDATA section is not markup a view may give: write the text, with &lt; and &amp;");
      if (text.startsWith("<!", i) || text.startsWith("<?", i)) fail(`${/^<!doctype/i.test(text.slice(i, i + 9)) ? "a DOCTYPE" : "a declaration"} is not markup a view may give: start with the root element`);
      if (text[i + 1] === "/") {
        const at = i;
        i += 2;
        const tag = name();
        space();
        if (text[i] !== ">") fail(`a closing tag is </${tag || "<tag>"}>`, at);
        i++;
        if (!open) fail(`</${tag}> closes nothing: remove it`, at);
        if (tag !== open.tag) fail(`</${tag}> closes <${open.tag}>: close <${open.tag}> first (</${open.tag}>), or write it <${open.tag} …/> if it holds nothing`, at);
        return out;
      }
      out.push(element());
    }
  }

  /** @returns {MarkupNode} */
  function element() {
    const at = i;
    i++;
    const tag = name();
    if (!tag) fail("a < in text: write &lt;", at);
    /** @type {Record<string, string>} */
    const attrs = {};
    for (;;) {
      space();
      if (i >= text.length) fail(`the markup ends inside <${tag}: close the tag with > or />`, at);
      if (text[i] === ">") { i++; return { tag, attrs, children: children({ tag, at }) }; }
      if (text.startsWith("/>", i)) { i += 2; return { tag, attrs, children: [] }; }
      const k = name();
      if (!k) fail(`<${tag} has ${JSON.stringify(text[i])} where an attribute or > belongs`);
      if (Object.hasOwn(attrs, k)) fail(`<${tag}> has the attribute ${k} twice: keep one`, i - k.length);
      space();
      if (text[i] !== "=") fail(`the attribute ${k} of <${tag}> has no value: write ${k}="${k}"`, i - 1);
      i++;
      space();
      const q = text[i];
      if (q !== '"' && q !== "'") fail(`the value of ${k} in <${tag}> is not in quotes: quote it, ${k}="…"`);
      const end = text.indexOf(q, i + 1);
      if (end < 0) fail(`the markup ends inside the value of ${k} in <${tag}: close the quote`, i);
      const raw = text.slice(i + 1, end);
      if (raw.includes("<")) fail(`a < in the value of ${k}: write &lt;`, i + 1 + raw.indexOf("<"));
      attrs[k] = decode(raw, i + 1);
      i = end + 1;
    }
  }

  try { return { ok: true, nodes: children(null) }; } catch (e) {
    if (!(e instanceof MarkupProblem)) throw e;
    const before = text.slice(0, e.at);
    const line = before.split("\n").length;
    return { ok: false, message: e.message, line, column: e.at - before.lastIndexOf("\n") };
  }
}

/** @param {string} s */
const escText = (s) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;");
/** @param {string} s */
const escAttr = (s) => escText(s).replace(/"/g, "&quot;");

/**
 * A tree as markup text, which `parseMarkup` reads back to the same tree.
 * @param {Array<MarkupNode | string>} nodes @returns {string}
 */
export function printMarkup(nodes) {
  return nodes.map((n) => {
    if (typeof n === "string") return escText(n);
    const open = `<${n.tag}${Object.entries(n.attrs).map(([k, v]) => ` ${k}="${escAttr(v)}"`).join("")}`;
    return n.children.length ? `${open}>${printMarkup(n.children)}</${n.tag}>` : `${open}/>`;
  }).join("");
}

/**
 * Every element of a tree, in document order, with its ancestors' tags.
 * @param {Array<MarkupNode | string>} nodes @param {(node: MarkupNode, ancestors: MarkupNode[]) => void} visit @param {MarkupNode[]} [ancestors]
 */
export function walkMarkup(nodes, visit, ancestors = []) {
  for (const n of nodes) {
    if (typeof n === "string") continue;
    visit(n, ancestors);
    walkMarkup(n.children, visit, [...ancestors, n]);
  }
}
