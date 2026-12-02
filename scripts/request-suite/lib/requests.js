// Reads requests.json and finds each request's workbench file. A library: it prints and exits nothing.

import { readFile } from "node:fs/promises";
import { checks } from "../checks.js";

/** @import { Request, RequestSpec } from "./types.d.ts" */

export const REPO = new URL("../../../", import.meta.url);
const GALLERY = "examples/gallery/gallery.json";

/** @param {string} why @returns {Error} one the CLI reports as a target that could not be loaded */
const unloadable = (why) => Object.assign(new Error(why), { code: "UNLOADABLE" });

/** @param {string} path relative to the repo root */
const readJson = async (path) => JSON.parse(await readFile(new URL(path, REPO), "utf8"));

/**
 * Every request with its workbench file, from the repo-relative path a gallery.json entry or a `path` names.
 * Throws when a request has no predicate, a gallery name is not listed or a workbench file is missing.
 * @param {RequestSpec[]} [specs]  the list, in place of requests.json's
 * @returns {Promise<Request[]>}
 */
export async function loadRequests(specs) {
  const list = specs ?? await readJson("scripts/request-suite/requests.json");
  /** @type {Array<{ name: string, path: string }>} */
  const gallery = await readJson(GALLERY);
  const seen = new Set();
  return Promise.all(list.map(async (/** @type {RequestSpec} */ spec) => {
    if (seen.has(spec.id)) throw unloadable(`request id ${spec.id} is used twice in requests.json: give each its own`);
    seen.add(spec.id);
    const check = spec.check ?? spec.id;
    if (!Object.hasOwn(checks, check)) throw unloadable(`request ${spec.id} names the predicate ${check}, and checks.js has none: add it there`);
    let folder;
    const where = spec.workbench;
    if ("gallery" in where) {
      const entry = gallery.find((g) => g.name === where.gallery);
      if (!entry) throw unloadable(`request ${spec.id}: ${GALLERY} lists no workbench named ${where.gallery}; its names are ${gallery.map((g) => g.name).join(", ")}`);
      folder = entry.path;
    } else {
      folder = where.path;
    }
    const file = `${folder.replace(/\/$/, "")}/workbench.js`;
    await readFile(new URL(file, REPO)).catch(() => { throw unloadable(`request ${spec.id}: ${file} cannot be read: edit its workbench in requests.json`); });
    return { ...spec, check, file };
  }));
}

/**
 * @param {Request[]} all @param {string | undefined} id  an id, or undefined for all
 * @returns {Request[]} throws a plain Error listing the ids when `id` matches none
 */
export function select(all, id) {
  if (id === undefined) return all;
  const found = all.filter((r) => r.id === id);
  if (!found.length) throw new Error(`no request has the id ${id}; the ids are ${all.map((r) => r.id).join(", ")}`);
  return found;
}
