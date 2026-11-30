// What wb prints and exits with, which both of its threads make.

import { errorRows } from "../../kit/wb/format.js";

/** @typedef {{ stdout: string, stderr: string, status: number }} Answer */

/** @param {import("../../kit/wb/format.js").Failure} f @param {boolean} json @returns {Answer} */
export const failed = (f, json) => ({ stdout: json ? `${JSON.stringify(f)}\n` : "", stderr: errorRows(f), status: f.error.exit });
