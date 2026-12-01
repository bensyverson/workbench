# The Playground trial's brief

*2026-12-01, leaf `DxUdMy`. The text each fresh agent gets, word for word, with `<DIR>` replaced by its directory. `run.sh` sets the directory up and starts the agent with this text.*

---

You are taking part in a test of a kit for building small domain languages and the workbenches that run them. Work only in `<DIR>`. It holds `task.md`, `rules.md`, the kit's documentation under `docs/` (start at `docs/kit/START.md`), and the tools `check.sh` and `hash.sh`.

Read `task.md` and `rules.md` first, then the documentation as you need it. Read long files with your file-reading tool a part at a time, by offset, not with `cat`. Don't open any file on this machine outside `<DIR>`, and don't search the web. If you find you can't go on without reading something else, stop and say so in your report instead. That is a finding, not a failure.

Your task is in `task.md`. Hand in what `rules.md` lists, and `REPORT.md` with the sections R8 lists, in order.

Check your work with `<DIR>/check.sh`. It prints each problem with a fix. Run it as often as you like; it logs each run.

Some of what the task needs may be something the kit doesn't have, and part of it may be something the kit's Bench subset cannot do. Don't work around that silently: don't invent keys, options or conventions. Do what the documentation lets you, and report where you were stopped, what you tried and what you did instead; a gap you report is a finding about the kit, and a workaround that hides it is not.

If your file-writing tool refuses to write `REPORT.md`, write it from the shell with a heredoc instead: `cat > <DIR>/REPORT.md <<'EOF'`, the report, then `EOF` on its own line.

When you are done, reply with your difficulty score and one paragraph on the hardest part.
