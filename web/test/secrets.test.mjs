// web/secrets.js holds a key's value and draws the one dialog that takes it (bench/HOST.md `[host.page-fetch]`).
import { test } from "node:test";
import assert from "node:assert/strict";
import { El, installDocument } from "./fake-dom.mjs";
import { createSecrets } from "../secrets.js";

const KEY = "k3y-V4LUE-0123456789";
const ASK = Object.freeze({ file: "app.bench", origin: "https://a.example", secret: "a_key" });
const settle = () => new Promise((r) => setImmediate(r));
const bytes = (s) => new TextEncoder().encode(s);

function make() {
  const document = installDocument();
  const clock = { t: 1000 };
  const secrets = createSecrets({ document, now: () => clock.t });
  const dialog = () => document.body.find("dialog")[0];
  const field = () => dialog().find("input")[0];
  const button = (label) => dialog().find("button").find((b) => b.textContent === label);
  const fire = (el, kind, e = {}) => {
    const ev = { target: el, preventDefault() { ev.prevented = true; }, ...e };
    for (const f of el.listeners[kind] ?? []) f(ev);
    return ev;
  };
  /** The person waits out the first half second, types `value` and presses the button `label`. */
  const press = (label, value) => {
    clock.t += 600;
    if (value !== undefined) field().value = value;
    button(label).click();
  };
  /** Asks, and says in `got` what came of it. */
  const ask = (to = ASK) => {
    const got = [];
    void secrets.ask(to).then((held) => got.push(held));
    return got;
  };
  return { document, clock, secrets, dialog, field, button, fire, press, ask };
}

/** Everything the page's DOM holds: text, attributes and values. */
const everything = (el) => [el.textContent, JSON.stringify(el.attrs), el.value, ...el.children.map(everything)].join("\n");

const value = (s, to = ASK) => s.secrets.value(to.file, to.origin, to.secret);

test("the dialog names the file, the secret and the origin, says where the key goes, and has one masked field", () => {
  const s = make();
  s.ask();
  const text = s.dialog().textContent;
  for (const want of [ASK.file, ASK.origin, ASK.secret, "alone", "forgotten when this page is closed"]) assert.ok(text.includes(want), `no ${want} in ${text}`);
  assert.equal(s.dialog().find("input").length, 1);
  assert.equal(s.field().type, "password");
  assert.equal(s.field().getAttribute("autocomplete"), "new-password");
  assert.deepEqual(s.dialog().find("button").map((b) => b.textContent), ["Not now", "Use this key"]);
});

test("the dialog takes the focus itself, not its field", () => {
  const s = make();
  const focused = [];
  const was = El.prototype.focus;
  El.prototype.focus = function () { focused.push(this.tag); };
  try {
    s.ask();
  } finally {
    El.prototype.focus = was;
  }
  assert.deepEqual(focused, ["dialog"]);
});

test("a key typed is held under its file, origin and secret alone, and the DOM keeps none of it", async () => {
  const s = make();
  const got = s.ask();
  s.press("Use this key", `  ${KEY}  `);
  await settle();
  assert.deepEqual(got, [true]);
  assert.equal(value(s), KEY);
  for (const other of [{ ...ASK, file: "b.bench" }, { ...ASK, origin: "https://b.example" }, { ...ASK, secret: "b_key" }]) {
    assert.equal(value(s, other), null, JSON.stringify(other));
  }
  assert.equal(s.document.body.find("dialog").length, 0);
  assert.ok(!everything(s.document.body).includes(KEY));
});

test("a key already held is answered with no dialog", async () => {
  const s = make();
  s.ask();
  s.press("Use this key", KEY);
  const again = s.ask();
  await settle();
  assert.deepEqual(again, [true]);
  assert.equal(s.document.body.find("dialog").length, 0);
});

test("neither button, nor Return, takes a press in the first half second", async () => {
  const s = make();
  const got = s.ask();
  s.field().value = KEY;
  s.clock.t += 499;
  s.button("Use this key").click();
  s.button("Not now").click();
  s.fire(s.field(), "keydown", { key: "Enter" });
  await settle();
  assert.deepEqual(got, []);
  s.clock.t += 1;
  s.fire(s.field(), "keydown", { key: "Enter" });
  await settle();
  assert.deepEqual(got, [true]);
});

test("Not now, Escape, and a dialog the browser closes all leave no key and no dialog", async () => {
  const leave = {
    button: (s) => s.press("Not now", KEY),
    escape: (s) => s.fire(s.dialog(), "keydown", { key: "Escape" }),
    cancel: (s) => s.fire(s.dialog(), "cancel"),
    close: (s) => s.fire(s.dialog(), "close"),
  };
  for (const [how, f] of Object.entries(leave)) {
    const s = make();
    const got = s.ask();
    s.clock.t += 600;
    f(s);
    await settle();
    assert.deepEqual(got, [false], how);
    assert.equal(value(s), null, how);
    assert.equal(s.document.body.find("dialog").length, 0, how);
  }
});

test("a value that is no key is said to be none, and is not held", async () => {
  const s = make();
  const got = s.ask();
  for (const bad of ["", "short", "has a space inside", "clé-non-ascii-12345", "x".repeat(8193)]) {
    s.press("Use this key", bad);
    await settle();
    assert.deepEqual(got, [], bad);
    assert.equal(value(s), null, bad);
    assert.match(s.dialog().textContent, /8 to 8,192 visible ASCII characters/);
    if (bad) assert.ok(!s.dialog().textContent.includes(bad), "the value is not repeated");
  }
  s.press("Use this key", "x".repeat(8));
  await settle();
  assert.deepEqual(got, [true]);
});

test("one dialog at a time, and one for one key", async () => {
  const s = make();
  const first = s.ask();
  const same = s.ask();
  const other = s.ask({ ...ASK, secret: "b_key" });
  assert.equal(s.document.body.find("dialog").length, 1);
  s.press("Use this key", KEY);
  await settle();
  assert.deepEqual([first, same, other], [[true], [true], []]);
  assert.equal(s.document.body.find("dialog").length, 1);
  assert.ok(s.dialog().textContent.includes("b_key"));
  s.press("Not now");
  await settle();
  assert.deepEqual(other, [false]);
  assert.equal(value(s), KEY);
});

test("a refused key is dropped if it is still the one held, and the next dialog says so", async () => {
  const s = make();
  s.ask();
  s.press("Use this key", KEY);
  s.secrets.refused(ASK.file, ASK.origin, ASK.secret, "an-older-key-000");
  assert.equal(value(s), KEY);
  s.secrets.refused(ASK.file, ASK.origin, ASK.secret, KEY);
  assert.equal(value(s), null);
  s.ask();
  assert.match(s.dialog().textContent, /refused the last one/);
  s.press("Use this key", KEY);
  s.ask({ ...ASK, secret: "b_key" });
  assert.doesNotMatch(s.dialog().textContent, /refused the last one/);
});

test("any held value is found in bytes, and nothing else is", () => {
  const s = make();
  assert.equal(s.secrets.found(bytes(`x ${KEY}`)), false);
  s.ask();
  s.press("Use this key", KEY);
  assert.equal(s.secrets.found(bytes(`{"you sent":"${KEY}"}`)), true);
  assert.equal(s.secrets.found(bytes(KEY.slice(0, -1))), false);
  assert.equal(s.secrets.found(bytes("")), false);
  assert.equal(s.secrets.found(bytes("a late-one-00 here"), "late-one-00"), true);
});

test("forgetting every file drops every key and question", async () => {
  const s = make();
  const other = { ...ASK, file: "b.bench" };
  s.ask();
  s.press("Use this key", KEY);
  s.ask(other);
  s.press("Use this key", KEY);
  const waiting = [s.ask({ ...ASK, secret: "b_key" }), s.ask({ ...other, secret: "b_key" })];
  s.secrets.forgetAll();
  await settle();
  assert.deepEqual([value(s), value(s, other), waiting], [null, null, [[false], [false]]]);
  assert.equal(s.document.body.find("dialog").length, 0);
});

test("forgetting a file drops its keys and its questions, and no other's", async () => {
  const s = make();
  const other = { ...ASK, file: "b.bench" };
  s.ask();
  s.press("Use this key", KEY);
  s.ask(other);
  s.press("Use this key", KEY);
  const waiting = s.ask({ ...ASK, secret: "b_key" });
  s.secrets.forget(ASK.file);
  await settle();
  assert.equal(value(s), null);
  assert.equal(value(s, other), KEY);
  assert.deepEqual(waiting, [false]);
  assert.equal(s.document.body.find("dialog").length, 0);
});

const down = (target, code, more = {}) => ({ type: "keydown", target, code, ...more });
const up = (target, code) => ({ type: "keyup", target, code });

test("a key pressed in the dialog is the dialog's, its key-up too, wherever that lands", () => {
  const s = make();
  const page = new El("textarea");
  assert.equal(s.secrets.holds(down(page, "KeyA")), false);
  s.ask();
  assert.equal(s.secrets.holds(down(s.field(), "KeyK")), true);
  assert.equal(s.secrets.holds(up(s.field(), "KeyK")), true);
  // while the dialog is up the page beneath is inert, so a key that lands on the document is its too
  assert.equal(s.secrets.holds(down(s.document.body, "Tab")), true);
  assert.equal(s.secrets.holds(down(s.field(), "Enter")), true);
  s.press("Use this key", KEY);
  assert.equal(s.secrets.holds(down(page, "Enter", { repeat: true })), true, "a Return held down");
  assert.equal(s.secrets.holds(up(page, "Enter")), true);
  // and what is pressed after is the page's again
  assert.equal(s.secrets.holds(down(page, "Enter")), false);
  assert.equal(s.secrets.holds(up(page, "Enter")), false);
});

test("a Return still held once the dialog has gone presses nothing where the focus went back to", () => {
  const s = make();
  const button = new El("button");
  s.ask();
  s.secrets.holds(down(s.field(), "Enter"));
  s.press("Use this key", KEY);
  let prevented = 0;
  const repeat = down(button, "Enter", { repeat: true, preventDefault: () => prevented++ });
  assert.equal(s.secrets.holds(repeat), true);
  assert.equal(prevented, 1, "the browser would click a focused button");
});

test("a key held since before the dialog still lets go", () => {
  const s = make();
  const page = new El("div");
  s.secrets.holds(down(page, "KeyZ"));
  s.ask();
  assert.equal(s.secrets.holds(down(s.dialog(), "KeyZ", { repeat: true })), true);
  assert.equal(s.secrets.holds(up(s.dialog(), "KeyZ")), false);
});

test("a pointer on the dialog is the dialog's, and one on the page is not", () => {
  const s = make();
  const page = new El("div");
  s.ask();
  const button = s.button("Not now");
  assert.equal(s.secrets.holds({ type: "pointerdown", target: button }), true);
  s.press("Not now");
  assert.equal(s.secrets.holds({ type: "pointerdown", target: button }), true, "a button of a dialog that has gone");
  s.clock.t += 500;
  assert.equal(s.secrets.holds({ type: "pointerdown", target: page }), false);
});

test("a dialog something else opened over is put on top again, unanswered, with what was typed", async () => {
  const s = make();
  const got = s.ask();
  s.field().value = "half-typed";
  const box = s.dialog();
  const shown = [];
  box.showModal = () => shown.push("modal");
  const other = new El("dialog");
  s.secrets.raise(other, () => s.document.body.appendChild(other));
  await settle();
  assert.equal(s.document.body.children.at(-1), box);
  assert.deepEqual(shown, ["modal"]);
  assert.equal(box.find("input")[0].value, "half-typed");
  assert.deepEqual(got, []);
});

test("a click just after a dialog has gone is the dialog's: a double click presses nothing beneath", () => {
  const s = make();
  const page = new El("button");
  const click = () => s.secrets.holds({ type: "click", target: page });
  assert.equal(click(), false);
  s.ask();
  assert.equal(click(), true);
  s.press("Not now");
  s.clock.t += 499;
  assert.equal(click(), true);
  s.clock.t += 1;
  assert.equal(click(), false);
});
