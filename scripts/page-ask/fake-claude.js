// @ts-nocheck: a classic script for a browser, standing in for a platform object TypeScript does not know.
// A stand-in for an artifact's `window.claude`, for a local run of the bundled page. Never published.
// It carries only `use`; its `sample` follows a script chosen by a word in the person's request (the tail of the prompt):
//   wait    goes on until Stop            break   a snippet that applies a text that does not build
//   limit   rate_limited (usage limit)    gone    not_granted
//   anything else: reads the file, changes one value with one `edit` (a lens's f-number, or `gain`), checks, and answers
// The page's query: `use=null` (no sample), `tools=no` (limits without tools), `delay=<ms>` between steps.

(function () {
  const query = new URLSearchParams(location.search);
  const delay = query.has("delay") ? Number(query.get("delay")) : 400;

  const pause = (signal, ms, partial) => new Promise((resolve, reject) => {
    const cancelled = () => reject({ code: "cancelled", message: "stopped", ...(partial() ? { text: partial() } : {}) });
    if (signal && signal.aborted) return cancelled();
    const timer = ms === null ? null : setTimeout(resolve, ms);
    if (signal) signal.addEventListener("abort", () => { clearTimeout(timer); cancelled(); });
  });

  const sample = async function (prompt, options = {}) {
    const marker = "## The person's request";
    const words = prompt.slice(prompt.lastIndexOf(marker) + marker.length).trim().toLowerCase();
    const { signal, onText, tools = [] } = options;
    let said = "";
    const wait = (ms = delay) => pause(signal, ms, () => said);
    const say = async (sentence) => {
      for (const word of sentence.split(" ")) {
        await wait(delay / 10);
        said += said ? ` ${word}` : word;
        if (onText) onText({ text: said });
      }
    };
    const call = async (code) => { await wait(); return tools[0].execute({ code }, { signal }); };
    const fail = (code, extra = {}) => { throw { code, message: `the stand-in's ${code}`, ...(said ? { text: said } : {}), ...extra }; };

    await wait();
    if (words.includes("gone")) fail("not_granted");
    if (words.includes("limit")) fail("rate_limited", { reason: "usage_limit" });
    if (words.includes("wait")) {
      await call("source");
      await say("Still looking at the workbench");
      await wait(null);
    }
    if (words.includes("break")) {
      await call("return apply(source() + \"\\nthis does not parse(\")");
      await say("That text did not build, so I changed nothing.");
    } else if (prompt.includes("single-Program file")) {
      // a file that is one Program: the verbs and a direct call of the file's own functions, then a reply in markdown
      await call("return check()");
      await call("return play(\"1\")");
      await call("let fo = firstOrder(buildSystem(lens))\nreturn \"efl {fo.efl:.1} mm\"");
      await say("Checked it and played it. What I found:\n\n| Quantity | Value |\n|---|---:|\n| Focal length | `92.8 mm` |\n| Back focus | `88.9 mm` |\n\n- the file builds\n- **nothing changed** yet\n\n```\nfocal 92.8 mm\n```");
    } else {
      await call("return source()");
      // the one change this script knows how to make, by what the prompt holds
      const lens = prompt.slice(prompt.lastIndexOf("## The file in force")).includes("param(2.0, in: 0.7...22.0)");
      await call(lens ? "return edit(\"param(2.0, in: 0.7...22.0)\", \"param(1.4, in: 0.7...22.0)\")" : "return edit(\"gain: int = 1\", \"gain: int = 2\")");
      await call(lens ? "check" : "return \"{one()}\"");
      await say(lens ? "I opened the lens to f/1.4 and checked that the workbench still composes." : "I made the gain 2 and ran `one`, which now gives 2.");
    }
    return { text: said, truncated: false };
  };
  sample.limits = async () => ({ maxPromptBytes: 262144, ...(query.get("tools") === "no" ? {} : { tools: { maxCount: 16 } }) });

  window.claude = {
    use(name) {
      if (name === "sample" && query.get("use") !== "null") return Promise.resolve(sample);
      return Promise.reject({ code: "not_declared", message: `no ${name}` });
    },
  };
})();
