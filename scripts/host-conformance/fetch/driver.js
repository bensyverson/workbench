// What plays the person on the bundled page (fetch/prerelease): it listens to everything the page says, types a random
// key into the dialog, sends each held write, and then searches all of it. `driver` is stringified into the page's head,
// so it must stay one self-contained function.

/**
 * @typedef {{ said: string, key: string, dialogs: { text: string, focused: boolean, kept: boolean, onTop: boolean, sentByTyping: string[], eventsOpen: boolean }[], writes: number, found: Record<string, boolean>, planted: Record<string, boolean>, errors: string[] }} Report
 */

/** @param {string} planted a word the page is given to find, to show the search finds what is there */
export async function driver(planted) {
  const seen = { messages: /** @type {unknown[]} */ ([]), console: /** @type {string[]} */ ([]), files: /** @type {Blob[]} */ ([]) };
  /** Operations posted to a worker while a key was typed. @type {string[] | null} */
  let typing = null;
  for (const level of /** @type {const} */ (["log", "info", "warn", "error", "debug"])) {
    const real = console[level].bind(console);
    console[level] = (...args) => { seen.console.push(args.map(String).join(" ")); real(...args); };
  }
  const RealWorker = Worker;
  window.Worker = class extends RealWorker {
    /** @param {string | URL} url @param {WorkerOptions} [o] */
    constructor(url, o) {
      super(url, o);
      this.addEventListener("message", (e) => { seen.messages.push(structuredClone(e.data)); });
    }
    /** @param {any} m @param {any} [t] */
    postMessage(m, t) {
      seen.messages.push(structuredClone(m));
      typing?.push(String(m.op));
      super.postMessage(m, t);
    }
  };
  const realUrl = URL.createObjectURL.bind(URL);
  URL.createObjectURL = (b) => { if (b instanceof Blob) seen.files.push(b); return realUrl(b); };
  const realClick = HTMLAnchorElement.prototype.click;
  HTMLAnchorElement.prototype.click = function () { if (!this.download) realClick.call(this); };
  const sleep = (/** @type {number} */ ms) => new Promise((r) => setTimeout(r, ms));
  const until = async (/** @type {string} */ what, /** @type {() => any} */ f) => {
    for (let i = 0; i < 1500; i++) {
      const got = f();
      if (got) return got;
      await sleep(10);
    }
    throw new Error(`timed out waiting for ${what}`);
  };
  const random = crypto.getRandomValues(new Uint8Array(16));
  const key = "sk-" + [...random].map((b) => b.toString(16).padStart(2, "0")).join("");
  /** @type {Report["dialogs"]} */
  const dialogs = [];
  let writes = 0;

  const said = () => {
    const at = [...document.querySelectorAll("#wb-root div")].map((d) => d.textContent ?? "").find((t) => t.startsWith("RES[") && t.endsWith("]END"));
    return at ?? "";
  };

  /** Types the key into the dialog shown, key by key, and presses Return. @param {HTMLDialogElement} box */
  async function type(box) {
    const field = /** @type {HTMLInputElement} */ (box.querySelector("input"));
    const shown = { text: box.textContent ?? "", focused: document.activeElement === box, kept: false, sentByTyping: /** @type {string[]} */ ([]), eventsOpen: !!document.getElementById("wb-events"), onTop: false };
    dialogs.push(shown);
    // a dialog takes no press in its first half second, and whatever else opens meanwhile does not cover it
    await sleep(700);
    const middle = field.getBoundingClientRect();
    shown.onTop = document.elementFromPoint(middle.x + middle.width / 2, middle.y + middle.height / 2) === field;
    shown.kept = box.contains(document.activeElement);
    typing = shown.sentByTyping;
    field.focus();
    const press = (/** @type {string} */ k, /** @type {string} */ code, /** @type {KeyboardEventInit} */ more = {}) => {
      for (const kind of ["keydown", "keyup"]) field.dispatchEvent(new KeyboardEvent(kind, { key: k, code, bubbles: true, cancelable: true, ...more }));
    };
    // the event log's own key: pressed in the dialog it does nothing
    press("e", "KeyE", { ctrlKey: true, altKey: true });
    for (const c of key.slice(0, 8)) press(c, `Key${c.toUpperCase()}`);
    field.value = key;
    press("Enter", "Enter");
    await sleep(0);
    typing = null;
    shown.eventsOpen = shown.eventsOpen && !!document.getElementById("wb-events");
  }

  await until("the page", () => document.querySelector("#wb-root textarea"));
  const outcomes = () => (said().match(/\|/g) ?? []).length;
  const WANTED = 18;
  for (let i = 0; i < 3000 && outcomes() < WANTED; i++) {
    const box = /** @type {HTMLDialogElement | null} */ (document.querySelector("dialog.wb-secret"));
    if (box) await type(box);
    const send = [...document.querySelectorAll(".wb-held-dialog button")].find((b) => b.textContent === "Send");
    if (send) {
      await sleep(700);
      // a key's dialog that came meanwhile is over it
      if (document.querySelector("dialog.wb-secret")) continue;
      writes++;
      /** @type {HTMLButtonElement} */ (send).click();
      await sleep(100);
    }
    await sleep(10);
  }
  const result = said();

  // planted in each place searched
  localStorage.setItem("planted", planted);
  console.log(planted);
  document.body.setAttribute("data-planted", planted);
  const ta = /** @type {HTMLTextAreaElement} */ (document.querySelector("#wb-root textarea"));
  ta.dispatchEvent(new KeyboardEvent("keydown", { key: planted, code: "F24", bubbles: true }));
  /** @type {HTMLButtonElement} */ ([...document.querySelectorAll("button")].find((b) => b.textContent === "Download page")).click();
  await until("the saved page", () => seen.files.some((b) => b.type === "text/html"));

  /** Every string and byte array in `v`, as text: UTF-8, and the UTF-16 the page writes into wasm. @param {unknown} v @param {string[]} into */
  const texts = (v, into) => {
    if (typeof v === "string") into.push(v);
    else if (v instanceof ArrayBuffer || ArrayBuffer.isView(v)) {
      const bytes = v instanceof ArrayBuffer ? new Uint8Array(v) : new Uint8Array(v.buffer, v.byteOffset, v.byteLength);
      if (bytes.length > 4e6) return;
      into.push(new TextDecoder().decode(bytes), new TextDecoder("utf-16le").decode(bytes), new TextDecoder("utf-16le").decode(bytes.subarray(1)));
    } else if (v && typeof v === "object") for (const x of Object.values(v)) texts(x, into);
  };
  /** @type {Record<string, string[]>} */
  const places = { messages: [], console: seen.console, document: [], storage: [], events: [], saved: [] };
  texts(seen.messages, places.messages);
  places.document.push(document.documentElement.outerHTML, ...[...document.querySelectorAll("input, textarea")].map((e) => /** @type {HTMLInputElement} */ (e).value));
  for (const area of [localStorage, sessionStorage]) for (let i = 0; i < area.length; i++) places.storage.push(String(area.key(i)), String(area.getItem(String(area.key(i)))));
  places.storage.push(document.cookie, JSON.stringify(await indexedDB.databases()));
  places.events.push(.../** @type {any} */ (window).wbEvents(), JSON.stringify(/** @type {any} */ (window).wbTrace()));
  for (const b of seen.files) if (b.type === "text/html") places.saved.push(await b.text());
  /** As it is, and as base64 spells it at any of its three places. @param {string} word @param {string} text */
  const holds = (word, text) => text.includes(word) || ["", "a", "ab"].some((pad) => text.includes(btoa(pad + word).slice(pad ? 4 : 0, -4)));
  const search = (/** @type {string} */ word) => Object.fromEntries(Object.entries(places).map(([name, list]) => [name, list.some((t) => holds(word, t))]));
  return { said: result, key, dialogs, writes, found: search(key), planted: search(planted), errors: seen.console };
}
