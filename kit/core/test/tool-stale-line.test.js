// @ts-nocheck: reaches into the examples' loaded records.
// A red probe for a filed review finding: after a text is put in force in place, the load's diagnostics are the
// earlier text's still, lines included, so a tool's reveal marks another line. The workbench is the survey.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createCore } from "../core.js";
import { createSession } from "../../page/host/session.js";
import { headless } from "../../page/host/view-check.js";
import { env, surveyPackages, surveyGlue, SURVEY } from "../../page/host/test/examples-fixture.js";

// remove the skip with the fix
const skip = "red until EgRnL7 is fixed";

test("after an in-place Apply, a diagnostic's line is its line in the text in force", { skip }, async () => {
  const unwired = surveyGlue().replace("    .wire(page.out.drive, scout.in.drive)\n", "");
  const core = createCore({ env, requestFrame: headless().requestFrame, createSession });
  core.add({ packages: surveyPackages(), glue: { path: SURVEY.glue, text: unwired } });
  await core.open();
  const warned = () => core.diagnostics().find((d) => d.code === "S120");
  const lineText = () => core.text.split("\n")[warned().line - 1];
  const was = lineText();
  const run = core.run;
  assert.equal((await core.apply(`// one\n// two\n// three\n${unwired}`)).ok, true);
  assert.equal(core.run, run, "put in force in place");
  assert.equal(lineText(), was);
});
