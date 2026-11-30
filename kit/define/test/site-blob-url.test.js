// A site's `file` is the URL the module was imported from, whole: a host compares it with the URL it made (kit/page's
// write-back, its loader's file names). Browsers write a page-made module's frame as `blob:<origin>/<id>:<line>:<column>`,
// and Node cannot import a blob: URL, so these frames are written here as each engine writes them.
import { test } from "node:test";
import assert from "node:assert/strict";
import { errorSite } from "../site.js";
import { glueSite } from "../../compose/site.js";

const URLS = [
  "blob:http://localhost:8000/1b9d6bcd-bbfd-4b2d-9b5d-ab8dfbbd4bed",
  "blob:https://www.example.test/1b9d6bcd-bbfd-4b2d-9b5d-ab8dfbbd4bed",
  "blob:null/1b9d6bcd-bbfd-4b2d-9b5d-ab8dfbbd4bed",
  "http://localhost:8000/parts.js",
  "file:///a/parts.js",
  "data:text/javascript;base64,AAAA",
];
/** A frame of each engine for a URL. @type {Record<string, (u: string) => string>} */
const FRAMES = { v8: (u) => `Error\n    at lowBell (${u}:4:9)`, anonymous: (u) => `Error\n    at ${u}:4:9`, gecko: (u) => `lowBell@${u}:4:9\n` };

test("errorSite gives a frame's URL whole, blob: kept", () => {
  for (const url of URLS) {
    for (const [engine, frame] of Object.entries(FRAMES)) assert.equal(errorSite({ stack: frame(url) })?.file, url, `${engine} ${url}`);
  }
});

test("glueSite gives a frame's URL whole, blob: kept", () => {
  const before = Error.prepareStackTrace;
  try {
    for (const url of URLS) {
      Error.prepareStackTrace = () => FRAMES.v8(url);
      assert.equal(glueSite().file, url);
    }
  } finally {
    Error.prepareStackTrace = before;
  }
});
