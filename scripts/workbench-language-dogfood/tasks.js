// The workbench language dogfood's three tasks, as data: what a leg is given and what its check looks for.

const COMPOSING_SECTIONS = ["Difficulty", "What I wrote and why", "Where the pages made me guess", "What I wrote as text", "What I wanted to write and could not", "Who is in control"];

/**
 * `kind`: whether the leg writes a workbench file or a package. `packages`: those whose references the leg is given.
 * @typedef {{ kind: "composing" | "authoring", files: string[], packages: string[], sections: string[] }} Task
 */

/** @type {Record<"studio" | "press" | "gauge", Task>} */
export const TASKS = {
  studio: { kind: "composing", files: ["workbench.js"], packages: ["loops", "tone", "drums", "transport"], sections: COMPOSING_SECTIONS },
  press: { kind: "composing", files: ["workbench.js"], packages: ["layout", "face", "chart", "label"], sections: COMPOSING_SECTIONS },
  gauge: {
    kind: "authoring",
    files: ["gauge.dialect.js", "gauge.grammar.js", "gauge.ui.js", "gauge.runtime.js", "example.js"],
    packages: [],
    sections: ["Difficulty", "What I declared", "What I could not find out how to declare", "Where the pages made me guess", "What I wanted to write and could not"],
  },
};
