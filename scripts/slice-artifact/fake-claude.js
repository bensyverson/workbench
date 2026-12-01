// @ts-nocheck: a classic script for a browser, standing in for a platform object TypeScript does not know.
// A stand-in for an artifact's `window.claude`, for a local run of the built page (local-fake.html). Never published.
// It carries only `use`, and its `sample` follows a script chosen by a word in the request:
//   wait     goes on until Stop            break    a text that does not build
//   limit    rate_limited (usage limit)    refuse   some words, then refused
//   offline  some words, then upstream     bug      invalid_request
//   gone     not_granted                   anything else: reads the file and changes examples/survey, twice
// The page's query: `use=null` (no sample), `downloads=null` (no downloads), `tools=no` (limits without tools), `delay=<ms>` between steps.

(function () {
  const query = new URLSearchParams(location.search);
  const delay = query.has("delay") ? Number(query.get("delay")) : 500;

  /** Waits, or rejects `cancelled` when the signal aborts. */
  const pause = (signal, ms, partial) => new Promise((resolve, reject) => {
    const cancelled = () => reject({ code: "cancelled", message: "stopped", ...(partial() ? { text: partial() } : {}) });
    if (signal && signal.aborted) return cancelled();
    const timer = ms === null ? null : setTimeout(resolve, ms);
    if (signal) signal.addEventListener("abort", () => { clearTimeout(timer); cancelled(); });
  });

  const ADD_SAMPLE = `const find = ".sample({ at: [145, 70], worth: 13 })";
if (!wb.source().includes(find)) return "this is not the survey";
return await wb.edit(find, find + "\\n    .sample({ at: [30, 80], worth: 21 })");`;
  const SPEED_UP = `const found = /"speed", \\{ value: (\\d+)/.exec(wb.source());
if (!found) return "no speed param";
return await wb.edit(found[0], found[0].replace(found[1], found[1] === "60" ? "30" : "60"));`;
  const BREAK = `return await wb.apply(wb.source() + "\\nthis does not parse(");`;

  const sample = async function (input, options = {}) {
    const words = input.slice(input.lastIndexOf("## The person's request") + "## The person's request".length).trim().toLowerCase();
    const { signal, onText, tools = [] } = options;
    let said = "";
    const partial = () => said;
    const wait = (ms = delay) => pause(signal, ms, partial);
    const say = async (sentence) => {
      for (const word of sentence.split(" ")) {
        await wait(delay / 10);
        const delta = said ? ` ${word}` : word;
        said += delta;
        if (onText) onText({ text: said, delta });
      }
    };
    const evaluate = async (code) => {
      await wait();
      return tools[0].execute({ code }, { signal: signal });
    };
    const fail = (code, extra = {}) => { throw { code, message: `the fake sample's ${code}`, ...(said ? { text: said } : {}), ...extra }; };

    await wait();
    if (words.includes("gone")) fail("not_granted");
    if (words.includes("bug")) fail("invalid_request");
    if (words.includes("limit")) fail("rate_limited", { reason: "usage_limit" });
    if (words.includes("refuse")) {
      await say("I would rather");
      await wait();
      throw { code: "refused", message: "the fake sample's refused" };
    }
    if (words.includes("offline")) {
      await say("I was going to say");
      fail("upstream_error");
    }
    if (words.includes("wait")) {
      await evaluate("return wb.text(wb.report());");
      await say("Still looking at the workbench");
      await wait(null);
    }
    if (words.includes("break")) {
      await evaluate(BREAK);
      await say("That text did not build, so I changed nothing.");
    } else {
      await evaluate("return wb.source();");
      await evaluate(ADD_SAMPLE);
      await evaluate(SPEED_UP);
      await say("I added a sample worth 21 near the lower left and changed the rover's speed.");
    }
    return { text: said, truncated: false, modelTierApplied: "default" };
  };
  sample.limits = async () => ({ maxPromptBytes: 262144, ...(query.get("tools") === "no" ? {} : { tools: { maxCount: 16 } }) });

  // `downloads`, as the artifact's (downloads.d.ts): refuses a type outside its allowlist, else saves through a Blob link
  const ALLOWED = "gif png jpg jpeg webp mp4 webm mov txt json md docx pptx epub csv ttf html svg pdf xlsx zip fig".split(" ");
  const downloads = {
    save: async ({ filename, data }) => {
      const ext = (/\.([^.]+)$/.exec(filename) || [])[1];
      if (!ALLOWED.includes(ext)) throw { code: "rejected_extension", message: "the extension is outside the allowlist" };
      const url = URL.createObjectURL(new Blob([data]));
      const a = Object.assign(document.createElement("a"), { href: url, download: filename });
      document.body.append(a); a.click(); a.remove();
      setTimeout(() => URL.revokeObjectURL(url), 10000);
      return { status: "saved" };
    },
  };

  window.claude = { use: async (name) => (name === "sample" && query.get("use") !== "null" ? sample : name === "downloads" && query.get("downloads") !== "null" ? downloads : null) };
})();
