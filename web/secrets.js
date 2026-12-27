// The one holder of a key's value in the page, and the one dialog that takes it (bench/HOST.md `[host.page-fetch]`). A
// value is held here under its file, origin and secret's name, until the page closes: in no storage, no wasm memory, no
// message and no trace. The dialog is drawn outside the page's own tree, so no patch of the core's and no event of a
// view's reaches it.
import { KEY_VALUE } from "./abi.js";

/**
 * How long a dialog is shown before it takes a press or an Escape, so that one meant for the page beneath does not
 * answer it; and how long after it has gone a press or a click is still its.
 */
const KEY_GUARD_MS = 500;

/** The dialogs made, open or gone: what lands on one is its own. */
const KEY_DIALOGS = new WeakSet();

/** Whether `node` is in a key's dialog. @param {any} node */
function inSecretDialog(node) {
  for (let at = node; at; at = at.parentElement) if (KEY_DIALOGS.has(at)) return true;
  return false;
}

/** Whether `bytes` hold `value`, as it is. @param {Uint8Array} bytes @param {string} value */
function holdsSecret(bytes, value) {
  const want = new TextEncoder().encode(value);
  if (!want.length) return false;
  for (let at = bytes.indexOf(want[0]); at >= 0; at = bytes.indexOf(want[0], at + 1)) {
    let i = 1;
    while (i < want.length && bytes[at + i] === want[i]) i++;
    if (i === want.length) return true;
  }
  return false;
}

/** @typedef {{ file: string, origin: string, secret: string }} KeyAsk */

/**
 * @param {{ document: Document, now: () => number }} env
 */
export function createSecrets(env) {
  const { document, now } = env;
  /** By file, origin and secret's name. @type {Map<string, { file: string, value: string }>} */
  const values = new Map();
  /** The keys a server refused, until another is typed. @type {Set<string>} */
  const refusedOnes = new Set();
  /** The questions not answered, the first of them on the dialog. @type {{ id: string, ask: KeyAsk, done: ((held: boolean) => void)[] }[]} */
  const queue = [];
  /** The dialog shown, or null. @type {{ box: any, field: any } | null} */
  let open = null;
  /** When a dialog last went. */
  let closedAt = -Infinity;
  /** What had the focus before the first dialog of those asked in turn. @type {any} */
  let before = null;
  /** The held write's dialog last shown under a key's. @type {any} */
  let beneath = null;
  /** The pointers whose press began while it was a dialog's: their click is its too, however late. @type {Set<number>} */
  const sealedPresses = new Set();
  /** The keys pressed in a dialog, whose key-up is its too, wherever the focus has gone. @type {Set<string>} */
  const swallowed = new Set();

  const idFor = (/** @type {string} */ file, /** @type {string} */ origin, /** @type {string} */ secret) => JSON.stringify([file, origin, secret]);

  /** @param {string} tag @param {string} [words] @param {string} [cls] */
  const make = (tag, words, cls) => {
    const el = document.createElement(tag);
    if (cls) el.setAttribute("class", cls);
    if (words !== undefined) el.textContent = words;
    return el;
  };

  /** Takes the dialog away, its field emptied first. */
  const close = () => {
    if (!open) return;
    const { box, field } = open;
    open = null;
    closedAt = now();
    field.value = "";
    box.remove();
  };

  /** The dialog on the question next asked, or, when none is, the focus back where the person was. */
  const next = () => {
    if (open) return;
    if (queue.length) return show();
    // a held write's dialog is modal: with one open nothing else takes the focus
    const back = [beneath?.open ? beneath : null, before].find((el) => el?.isConnected);
    before = beneath = null;
    back?.focus?.();
  };

  /** Answers the question on the dialog. @param {boolean} held */
  const answer = (held) => {
    const asked = queue.shift();
    close();
    for (const done of asked?.done ?? []) done(held);
    next();
  };

  /** Puts `box` in the browser's top layer. @param {any} box */
  const present = (box) => {
    document.body.appendChild(box);
    if (box.showModal) box.showModal();
    else box.setAttribute("open", "");
  };

  /** Takes the dialog out and puts it back on top, the focus in its field (`typing`) or on itself. @param {boolean} typing */
  const reshow = (typing) => {
    if (!open) return;
    const { box, field } = open;
    // the top layer is in the order things were shown
    box.removeAttribute("open");
    box.remove();
    present(box);
    (typing ? field : box).focus?.();
  };

  /** Draws the dialog for the first question. The names are set as text. */
  const show = () => {
    const { id, ask } = queue[0];
    const box = /** @type {any} */ (make("dialog", undefined, "wb-secret"));
    KEY_DIALOGS.add(box);
    box.setAttribute("tabindex", "-1");
    box.setAttribute("aria-label", "A key is asked for");
    box.appendChild(make("h2", "A key is asked for", "wb-secret-title"));
    for (const [label, name] of [["File: ", ask.file], ["Key: ", ask.secret], ["Sent to: ", ask.origin]]) {
      const line = make("p", label, "wb-secret-line");
      line.appendChild(make("bdi", name));
      box.appendChild(line);
    }
    box.appendChild(make("p", "The key goes to that origin alone, and is forgotten when this page is closed.", "wb-secret-note"));
    if (refusedOnes.has(id)) box.appendChild(make("p", "The server refused the last one.", "wb-secret-wrong"));
    const wrong = make("p", "", "wb-secret-wrong");
    wrong.setAttribute("role", "alert");
    box.appendChild(wrong);
    const field = /** @type {any} */ (make("input", undefined, "wb-secret-field"));
    field.type = "password";
    field.setAttribute("autocomplete", "new-password");
    field.setAttribute("aria-label", "The key");
    field.setAttribute("spellcheck", "false");
    box.appendChild(field);

    const shownAt = now();
    const ready = () => now() - shownAt >= KEY_GUARD_MS;
    const current = () => open?.box === box;
    const notNow = () => { if (current() && ready()) answer(false); };
    const use = () => {
      if (!current() || !ready()) return;
      const value = String(field.value).replace(/^ +| +$/g, "");
      if (value.length < KEY_VALUE.MIN || value.length > KEY_VALUE.MAX || !/^[\x21-\x7e]+$/.test(value)) {
        wrong.textContent = `A key is ${KEY_VALUE.MIN} to ${KEY_VALUE.MAX.toLocaleString("en-US")} visible ASCII characters.`;
        return;
      }
      values.set(id, { file: ask.file, value });
      refusedOnes.delete(id);
      answer(true);
    };

    const buttons = make("div", undefined, "wb-secret-buttons");
    for (const [label, press] of /** @type {[string, () => void][]} */ ([["Not now", notNow], ["Use this key", use]])) {
      const button = /** @type {any} */ (make("button", label));
      button.type = "button";
      button.addEventListener("click", press);
      buttons.appendChild(button);
    }
    box.appendChild(buttons);

    field.addEventListener("keydown", (/** @type {any} */ ev) => {
      if (ev.key !== "Enter" || ev.isComposing) return;
      ev.preventDefault?.();
      if (!ev.repeat) use();
    });
    box.addEventListener("keydown", (/** @type {any} */ ev) => {
      if (ev.key !== "Escape") return;
      ev.preventDefault?.();
      if (!ev.repeat) notNow();
    });
    box.addEventListener("cancel", (/** @type {any} */ ev) => { ev.preventDefault?.(); notNow(); });
    // a browser closes a dialog on a second Escape whatever its `cancel` said
    box.addEventListener("close", () => {
      if (ready()) notNow();
      else if (current()) reshow(!!field.value);
    });

    open = { box, field };
    before ??= document.activeElement;
    present(box);
    // the dialog, not the field: what a person was typing elsewhere must not land in it
    box.focus?.();
  };

  return {
    /**
     * Whether a key is held for `ask`, the person asked where none is. Asking again for a key on the dialog waits with it.
     * @param {KeyAsk} ask
     * @returns {Promise<boolean>}
     */
    ask(ask) {
      const id = idFor(ask.file, ask.origin, ask.secret);
      if (values.has(id)) return Promise.resolve(true);
      return new Promise((done) => {
        const waiting = queue.find((q) => q.id === id);
        if (waiting) waiting.done.push(done);
        else queue.push({ id, ask: { file: ask.file, origin: ask.origin, secret: ask.secret }, done: [done] });
        next();
      });
    },

    /**
     * Shows a held write's dialog (`show` opens `el` modal and focuses it) under the key's, if one is up: the key's goes
     * on top again as it was, and a person typing in its field still is.
     * @param {any} el
     * @param {() => void} show
     */
    raise(el, show) {
      if (!open) return show();
      // asked before `show` takes the focus
      const typing = document.activeElement === open.field;
      beneath = el;
      show();
      reshow(typing);
    },

    /** The value held for a request of `file` to `origin`, for web/fetch.js alone. @param {string} file @param {string} origin @param {string} secret */
    value: (file, origin, secret) => values.get(idFor(file, origin, secret))?.value ?? null,

    /** The server refused `value`: it is dropped if it is still the one held. @param {string} file @param {string} origin @param {string} secret @param {string} value */
    refused(file, origin, secret, value) {
      const id = idFor(file, origin, secret);
      if (values.get(id)?.value !== value) return;
      values.delete(id);
      refusedOnes.add(id);
    },

    /** Whether `bytes` hold the value of any key held, or `also`. @param {Uint8Array} bytes @param {string | null} [also] */
    found: (bytes, also) => (!!also && holdsSecret(bytes, also)) || [...values.values()].some((k) => holdsSecret(bytes, k.value)),

    /** A person opened a file of this name: what was typed for the one before is not its. @param {string} file */
    forget(file) {
      for (const [id, key] of values) if (key.file === file) values.delete(id);
      for (const id of refusedOnes) if (JSON.parse(id)[0] === file) refusedOnes.delete(id);
      const gone = queue.filter((q) => q.ask.file === file);
      if (!gone.length) return;
      if (gone.includes(queue[0])) close();
      for (const q of gone) queue.splice(queue.indexOf(q), 1);
      for (const q of gone) for (const done of q.done) done(false);
      next();
    },

    /** Drops every key and question: the page no longer knows which file a name stands for. */
    forgetAll() {
      for (const file of new Set([...values.values()].map((k) => k.file).concat(queue.map((q) => q.ask.file)))) this.forget(file);
      refusedOnes.clear();
    },

    /**
     * Whether an event is the dialog's, so that nothing beneath may act on it: a key pressed in it (and that key's
     * repeats and key-up, wherever they land), a pointer on it, or a press or a click so soon after it has gone that it
     * is the second of a double click on its button, with the click of such a press. A release or a cancel elsewhere, and
     * a key held since before the dialog, still let go.
     * The page's listeners ask before they act, as theirs run before the dialog's own.
     * @param {any} ev
     */
    holds(ev) {
      if (ev.type === "keyup") return swallowed.has(ev.code);
      const inside = !!open || inSecretDialog(ev.target);
      const soon = now() - closedAt < KEY_GUARD_MS;
      if (ev.type === "pointerdown") {
        if (inside || soon) sealedPresses.add(ev.pointerId);
        else sealedPresses.delete(ev.pointerId);
        return inside || soon;
      }
      if (ev.type === "click") return inside || soon || sealedPresses.has(ev.pointerId);
      if (ev.type !== "keydown") return inside;
      if (ev.repeat) {
        if (inside) return true;
        const its = swallowed.has(ev.code);
        // a repeat would press whatever the focus went back to
        if (its) ev.preventDefault?.();
        return its;
      }
      if (inside) swallowed.add(ev.code);
      else swallowed.delete(ev.code);
      return inside;
    },
  };
}
