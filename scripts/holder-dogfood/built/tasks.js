// The built holder dogfood's three tasks, as data: what a leg is given and what its check looks for.

const FILES = ["play1.js", "play2.js", "play3.js"];

const SECTIONS = ["Difficulty", "What the languages send and take", "Deliveries", "Facts about another Program", "Where the pages made me guess", "What I wanted to write and could not", "Who is in control", "Mistakes refused"];

/**
 * `given`: the packages in the leg's folder. `extensible`: those of them the leg may add to. `builds`: whether the
 * leg writes a package of its own.
 * @typedef {{ given: string[], extensible: string[], builds: boolean, files: string[], sections: string[] }} Task
 */

/** @type {Record<"orbits" | "sheet" | "bench", Task>} */
export const TASKS = {
  orbits: { given: ["tone", "drums"], extensible: [], builds: true, files: FILES, sections: SECTIONS },
  sheet: { given: ["face"], extensible: ["face"], builds: true, files: FILES, sections: SECTIONS },
  bench: { given: ["tone", "drums", "loops"], extensible: [], builds: false, files: FILES, sections: SECTIONS },
};
