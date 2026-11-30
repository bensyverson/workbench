// A part a person named "page" is theirs: only the built-in page part (named so and of the page's Dialect) is left out.

import { test } from "node:test";
import assert from "node:assert/strict";
import { open, play } from "../index.js";
import { createSession } from "../../page/host/session.js";
import { ENV } from "../../../scripts/wb/env.js";
import { duo, GLUE, SECOND_PUSH } from "../../../scripts/wb/test/fixture.js";

const NAMED = GLUE.replace('keys("seq")', 'keys("page")')
  .replace("\n    .wire(page.out.depth, lead.in.depth)", "")
  .replace(", seq.view.roll", "");

test("a part named page is played and reported like any other", async () => {
  const r = await play(await open(await duo({ glue: NAMED, keys: [SECOND_PUSH] }), ENV), {}, ENV);
  assert.deepEqual(r.parts.map((p) => [p.name, p.state]), [["lead", "running"], ["page", "stopped"]]);
});

test("the page host lists a part named page, and the built-in page part stays unlisted", async () => {
  const named = await open(await duo({ glue: NAMED }), ENV);
  const parts = (/** @type {any} */ opened) => createSession(opened.loaded, { requestFrame: () => {} }).snapshot().parts.map((/** @type {any} */ p) => p.part);
  assert.deepEqual(parts(named), ["lead", "page"]);
  assert.deepEqual(parts(await open(await duo(), ENV)), ["lead", "seq"]);
});
