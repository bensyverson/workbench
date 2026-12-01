// kit/page's codes. Retired numbers are never reused: 9 went with declared Controls (2026-11-27: names bind, so no
// Control is ambiguous), and 1, 2, 3 and 10 with the page's canvas (2026-11-29: the page draws nothing, so it has no
// draw-time check, no empty canvas, no image to decode and no canvas to size). H… is a page diagnostic, something the page cannot show as the workbench asks, reported for
// the host to show and never dropped silently. H is reserved for the kit (kit/define's RESERVED_LETTERS).

/** Each code and what it means. */
export const PAGE_CODES = Object.freeze({
  H004: "A frame threw (the run's driver: a step, a wire's conversion); the page stopped its frame loop, and page.start() runs it again",
  H005: "A Program file did not make its Program: a package example run alone as a preset whose default export is not a function ($) => <builder chain>, or calling it threw or returned no Program (examplePreset); or a workbench file that exports no function, throws, or returns something other than a workbench (kit/page/host)",
  H006: "A package test's expectation was not met (runTests): the message names the test, the kind of expectation, the instant, the path or output, and the expected and actual values",
  H007: "A package test's run reported an error diagnostic the test did not expect (N002, N003, N004, a J code), or its replay from its own record diverged (N005)",
  H008: "A package test could not run: its example does not build alone, createRun refused it, an in input was refused when logged (N011, N012), or a state path names a Program field the built Program does not declare",
  H011: "A warning: a Grip, or a Control with to, whose target cannot be written: an address no call reaches, a param the Program lacks, a computed argument (a name, a const, arithmetic, a call, a template), a call made in another file than the text (a function a package module exports), or one call reached several times (a loop, a helper called twice); it is drawn disabled, and the message names the expression",
  H012: "A write-back that cannot apply: the span no longer holds the text the record was built from, or the edited text does not build or cannot be run; nothing is kept and the text is unchanged. The host also says H012, once, when putting the text in force again after a rewind fails to build",
  H013: "An action threw, or gave the wrong shape: a file action { name, type, bytes } with bytes a Uint8Array, an edits action [{ to, value }]",
  H014: "A warning: a device adapter is absent or refused (MIDI, a gamepad), an unlock hook threw, or a record it made was dropped because the page threw on it; the other adapters still play",
  H017: "A warning: a package example run alone whose Program's name no part may have (page, a generated view's name, or not an identifier), so it plays as a part with a safe name; the fix suggests the rename (examplePreset)",
});

/**
 * The view contract's page codes (project/2026-11-29-view-contract-draft.md), in a table of their own: a host that
 * mounts views, a tool's among them, lists them (kit/page/host, kit/core).
 */
export const PAGE_VIEW_CODES = Object.freeze({
  H015: "A view failed (a part's or a tool's): its module did not load or did not define its element, its element threw when it was set a snapshot, its snapshot could not be built, or its stack could not be placed; it is listed once, the part is shown by its text until the next rebuild, and the run goes on",
  H016: "A view's read failed: it did not lower (the message carries its code) or it threw; its value in the snapshot is { error }, listed once",
  H018: "A tool's view asked for an action the host does not do: one there is none of, one the tool's acts does not name, a with that is not the action's shape, or a part's send from a view with no part",
  H019: "A tool asked to reveal what the editor cannot show: a line of another file than the workbench file it holds, or past the end of its text",
});

/** How many page diagnostics the list keeps: past it, the oldest go (a refusal that comes and goes must not grow it without bound). */
export const MAX_PAGE_DIAGNOSTICS = 100;

/**
 * One page diagnostic: its code, the instant (rational text) and, when it is about one, the part.
 * @typedef {{ code: keyof typeof PAGE_CODES, severity: "error" | "warning", message: string, fix?: string, T: string, part?: string }} PageDiagnostic
 */
