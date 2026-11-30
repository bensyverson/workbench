// A part named "page" is refused (S102): page.out.<control> is a word of the workbench language, so no part takes the
// name. The built-in page part is still left out of what a host lists.

import { test } from "node:test";
import assert from "node:assert/strict";
import { open } from "../index.js";
import { createSession } from "../../page/host/session.js";
import { ENV } from "../../../scripts/wb/env.js";
import { duo, GLUE } from "../../../scripts/wb/test/fixture.js";

const NAMED = GLUE.replace('keys("seq")', 'keys("page")')
  .replace("\n    .wire(page.out.depth, lead.in.depth)", "")
  .replace(", seq.view.roll", "");

test("a part named page does not build, and says why at its call", async () => {
  const { loaded } = await open(await duo({ glue: NAMED }), ENV);
  assert.equal(loaded.composed, null);
  const said = loaded.diagnostics.find((d) => d.code === "S102");
  assert.match(said?.message ?? "", /'page' is the built-in page's name/);
  assert.equal(typeof said?.line, "number");
});

test("the page host leaves the built-in page part unlisted", async () => {
  const opened = await open(await duo(), ENV);
  const parts = createSession(opened.loaded, { requestFrame: () => {} }).snapshot().parts.map((/** @type {any} */ p) => p.part);
  assert.deepEqual(parts, ["lead", "seq"]);
});
