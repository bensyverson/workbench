# The built workbench language dogfood's brief

*2026-11-30, leaf `E58Kx2`. The text each leg gets, with `<DIR>` replaced by its directory. Adapted from the paper dogfood's brief: the kit is built, so the leg's files are run.*

---

You are taking part in a test of a kit for building small domain languages. Work only in `<DIR>`. It holds `task.md`, `rules.md`, the kit's documentation under `docs/` (start at `docs/kit/START.md`), the tool `check.sh`, and, when your task gives you finished packages, their folders, each with a `README.md`. When your task has you write a package, it also holds the tool `hash.sh`. Where the pages write `<kit>`, it is `<DIR>.kit`; run its tools, and don't open its files.

Read `task.md` and `rules.md` first, then `docs/kit/START.md` and `docs/kit/API.md`, then the other pages as you need them. Read long files with your file-reading tool a part at a time, by offset, not with `cat`. Don't open any file on this machine outside `<DIR>`, and don't search the web. If you find you can't go on without reading something else, stop and say so in your report instead. That is a finding, not a failure.

Your task is in `task.md`. Hand in what it lists. Check your work with `<DIR>/check.sh`; run it as often as you like, from any folder.

Don't invent keys, options or conventions. Where something is not settled, decide, and say what you guessed in the report. A gap you report is a finding about the kit; a workaround hides it.

If your file-writing tool refuses to write `REPORT.md`, write it from the shell with a heredoc instead: `cat > <DIR>/REPORT.md <<'EOF'`, the report, then `EOF` on its own line.

When you are done, reply with your difficulty score, what you handed in, and the thing that made you guess most, in one paragraph.
