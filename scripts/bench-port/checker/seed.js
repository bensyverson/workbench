// The seed an entry's inputs are drawn with: from its name (FNV-1a), so every run and machine makes the same ones.

/** @param {string} s */
export function seed(s) {
  let h = 2166136261;
  for (const c of s) h = Math.imul(h ^ c.charCodeAt(0), 16777619);
  return h >>> 0;
}
