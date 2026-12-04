# The Bench port trial's leg prompt

*2026-12-03, leaf `i0KTnc`. The text each fresh agent gets, word for word, with `<DIR>` replaced by its directory. `run.sh` sets the directory up and starts the agent with this text. Adapted from the strings trial's prompt (`scripts/strings-trial/LEG-PROMPT.md`).*

---

You are taking part in a test of a kit for building small domain languages and the workbenches that run them. Its checked language for computation is called Bench. Work only in `<DIR>`. It holds `task.md`, `rules.md`, `signatures.js`, the JavaScript you will rewrite under `original/`, the kit's documentation under `docs/` (start at `docs/kit/START.md`, then `docs/kit/API.md`, then `docs/kit/docs/lambdas.md`), an empty `bench/` folder and the tool `check.sh`.

Read `task.md` and `rules.md` first, then the documentation as you need it. Read long files with your file-reading tool a part at a time, by offset, not with `cat`. Don't open any file on this machine outside `<DIR>`, and don't search the web. If you find you can't go on without reading something else, stop and say so in your report instead. That is a finding, not a failure.

Check your work with `<DIR>/check.sh`, or `<DIR>/check.sh <entry> <entry>` for some entries alone. It prints each problem with its file and line. Run it as often as you like; it logs each run.

Some of what the task needs may be something the kit doesn't have, or a page may say one thing while the kit does another. Don't work around it silently: don't invent keys, options or conventions. Do what the documentation lets you, and report what you needed, what misled you and what you guessed. A gap or a misleading page you report is a finding about the kit; a workaround hides it. The size of the workaround you needed is a finding too: say how you got around each thing. Partial work counts: get entries passing one at a time, and write `REPORT.md` even if some never pass.

If your file-writing tool refuses to write `REPORT.md`, write it from the shell with a heredoc instead: `cat > <DIR>/REPORT.md <<'EOF'`, the report, then `EOF` on its own line.

When you are done, reply with how many entries pass, your difficulty score (1 easy to 5 hardest) and one paragraph on the hardest part.
