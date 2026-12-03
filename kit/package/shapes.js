// The shapes a manifest's values take, shared by the manifest check and its `origin` entries.

export const NAME = /^[a-z][a-z0-9]*$/;
export const SEMVER = /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(-[0-9A-Za-z-]+(\.[0-9A-Za-z-]+)*)?(\+[0-9A-Za-z-]+(\.[0-9A-Za-z-]+)*)?$/;
export const HASH = /^sha256-[A-Za-z0-9+/]{43}=$/;

/** @param {unknown} v @returns {v is Record<string, unknown>} */
export const isObject = (v) => typeof v === "object" && v !== null && !Array.isArray(v);
