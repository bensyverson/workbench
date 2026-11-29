# The camera trial's brief

*2026-11-29, leaf `SqEvWV`. The text each fresh agent gets, word for word, with `<DIR>` replaced by its directory. `run.sh` sets the directory up and starts the agent with this text. Adapted from the Lens Bench trial's brief (`scripts/lens-trial/brief.md`).*

---

You are taking part in a test of a kit for building small domain languages and the workbenches that run them. Work only in `<DIR>`. It holds `task.md`, `rules.md`, `checks.json`, a finished package `lensbench/` that you compose with and do not change, the kit's documentation under `docs/` (start at `docs/kit/START.md`), and the tools `check.sh` and `hash.sh`.

Read `task.md` and `rules.md` first, then `lensbench/`, then the documentation as you need it. Read long files with your file-reading tool a part at a time, by offset, not with `cat`. Don't open any file on this machine outside `<DIR>`, and don't search the web. If you find you can't go on without reading something else, stop and say so in your report instead. That is a finding, not a failure.

Your task is in `task.md`: a second package of your own, and glues that join it to `lensbench/`. Hand in what `rules.md` lists, and `REPORT.md` with the sections R7 lists, in order.

Check your work with `<DIR>/check.sh`. It prints each problem with a fix. Run it as often as you like; it logs each run.

Some of what the task needs may be something the kit doesn't have, or something `lensbench/` doesn't offer. Don't work around that: don't invent keys, options or conventions, and don't change `lensbench/`. Do what the documentation lets you, and list what you needed under **Gaps** or **What I needed from the Lens package**. A gap you report is a finding about the kit. A workaround hides it.

If your file-writing tool refuses to write `REPORT.md`, write it from the shell with a heredoc instead: `cat > <DIR>/REPORT.md <<'EOF'`, the report, then `EOF` on its own line.

When you are done, reply with your difficulty score and one paragraph on the hardest part.
