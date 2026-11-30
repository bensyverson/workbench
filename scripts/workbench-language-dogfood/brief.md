# The workbench language dogfood's brief

*2026-11-30, leaf `4Ghw8P`. The text each leg gets, with `<DIR>` replaced by its directory. Adapted from the holder dogfood's briefs; the legs are on paper, so `check.sh` reads files and runs none.*

---

You are taking part in a test of a kit for building small domain languages. Work only in `<DIR>`. It holds `task.md`, `rules.md`, the kit's documentation under `docs/` (start at `docs/kit/START.md`), `draft-api.md`, a draft addition to the kit that is not built yet, the tool `check.sh`, and, when your task gives you finished packages, their references under `refs/`.

Read `task.md` and `rules.md` first, then `docs/kit/START.md`, `docs/kit/API.md` and `draft-api.md`, then the other pages as you need them. Read long files with your file-reading tool a part at a time, by offset, not with `cat`. Don't open any file on this machine outside `<DIR>`, and don't search the web. If you find you can't go on without reading something else, stop and say so in your report instead. That is a finding, not a failure.

Your task is in `task.md`. Hand in what it lists. Check your files with `<DIR>/check.sh`; run it as often as you like.

Don't invent keys, options or conventions. Where something is not settled, decide, and say what you guessed in the report. A gap you report is a finding about the kit; a workaround hides it.

If your file-writing tool refuses to write `REPORT.md`, write it from the shell with a heredoc instead: `cat > <DIR>/REPORT.md <<'EOF'`, the report, then `EOF` on its own line.

When you are done, reply with your difficulty score, what you handed in, and the thing that made you guess most, in one paragraph.
