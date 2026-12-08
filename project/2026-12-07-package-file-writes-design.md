# A gesture writes a literal in a package file (leaf vv4Gs1)

Session 67. A part's Control with `to:` (and a Grip) wrote only the workbench file: a target whose literal lives in a package module (a part the package holds, `export let lens = LensBench().surface(radius: 60, …)`) was refused `H012`. This note fixes the shape of a commit that names its file, before it is built. Serves Lens Bench and the PEG playground, whose designs and grammars live in package modules.

## What already holds

- **The editor core holds every file.** `Texts` keeps the Program and each package's files; `Texts::edit_alone(i, …)` records an edit of any text `i` as a step of its own, and `History::record_step` records a step over several files (`apply_drafts`). An undo of a step that changed a file not shown moves the shown file to it (`Moved::step` is `None`).
- **The run worker takes package files by version.** A settled edit brings the files (`Texts::run_files`, each `<package label>/<path>`); `LiveBench::retext_files` holds them as a version named by a hash of their text (`version_label`) and rebuilds in place against it (`rebuild_now_in`).
- **The write already knows its file.** `Cache::write_at` returns `bench_eval::Written { file, edit }`; the refusal was only the caller's (`control_to.rs`'s `put`, `live_host.rs`'s `write_literal`).

## The commit's shape

1. **A commit is a list of file edits, one undo step.** `wb_abi::Commit { file: Option<String>, start, del, text, base_hash }` is one file's edit (UTF-16, as the editor counts; `base_hash` is `text_hash` of that file's text). `file` is `None` for the Program and otherwise the run file's path, `<package label>/<path in the package>`, the name the run worker already knows the file by (`RunFile::path`). The struct lives in wb-abi and wb-core re-exports it as `live::Commit`, so the run worker and the editor core share one type across the wire (the hand-written twin in `live.rs` is retired).
2. **The page carries the list as bytes.** A live frame's commits are encoded by wb-abi into the frame's blob (`COMMITS_OFF`, `COMMITS_LEN`; the move count stays in the header as `COMMIT_MOVES`, formerly `EDIT_MOVES`). `web/abi.js`'s `readFrame` hands the bytes over as `commits`, and `boot.js` passes them to the editor core's `commit` untouched: the page never reads a commit, so the format is wb-abi's alone. A live frame no longer borrows `edit` and `text_hash` for a commit; `edit` is again only the editor box's step. ABI `VERSION` 16 → 17.
3. **The editor core applies the list as one step, all or none.** `Session::commit(&[Commit], moves, now)` finds each file (`None`: text 0, which must be the Program; else the package text whose label and path match and which `run_files` would send), checks each `base_hash` against that text, and records the edits with `History::record_step` (`Texts::commit_edits`). One stale hash, an unknown file or a read-only one drops the whole commit, listed as `H012` as today. The frame's `edit` is the shown file's part of the step, if the step touched the shown file: the box follows the file it shows, whichever it is.
4. **The run worker composes per file.** `PendingCommit` (a23ba0d6) keeps one entry per file, each composed from the first base it saw, so one event that ends two gestures in one file is one edit of it; two files are two edits of the same commit. The session's one slot becomes the list it hands over (`take_action_commits`): a slider's release in the workbench file and a Control's release in a package module in one event are one undo step.

## The run worker's files in force

- `Owned` keeps each version's `RunFile`s beside its sources (`Version { label, files, provider }`), the opened one included (`LiveBench::open` takes the job's `&[RunFile]`, not a `MemorySources`). A package write needs them: the new file set is the base's with one file's text replaced, and its label is `version_label` of that set, the same name the editor's job will bring, so `retext_files` finds it in force and takes the text as a plain `retext`.
- A gesture's base is the text **and the version** it began on (`Drag::base_version`). Each move writes against the base's checked text (as a workbench-file write does), so a package write is applied to the base version's file text, held as a version (`Owned::hold`, which reuses a version of the same label), given to the run (`add_version`) and previewed by `rebuild_now_in` on the entry text in force. A release records, per file that differs between the base version and the one in force, that file's edit.
- `Cache`'s slots are keyed by the files' sources as well as the text: the same entry text over two versions is two Programs (a package preview changes no workbench text).

## The manifest's hashes and version

The run worker never reads `wb-package.json` hashes: a version is named by the hash of the files' text, so it is current after every write by construction. The manifest's `files` hashes are checked only where a package is loaded from disk or a bundle (`wb_package::check_package`, `K006`, in wb-commands). In the page the manifest is read only and opened as given; typing in a package file already leaves its hash stale, and a gesture's write is the same kind of edit. So the commit does **not** rewrite the manifest: doing so would make every keystroke and every write a two-file step against a file the person cannot edit, and the semantic `version` is the author's statement, which the page does not invent. The hashes are brought current where the package leaves the page: the Download of a package (`Session::download_package`) should write fresh `files` hashes (`wb package hash`'s rule). That is filed as its own leaf, since it serves typing as much as gestures.

## Not in this leaf

- **A Grip on a package literal.** wb-ui's `GripDesk` and `GripHost` model the text as the entry string (`write(base, …) -> Edit`, `Released::Committed { text }`). Writing a package file through them means a host whose state is a text and a version; filed as its own leaf. The handle stays drawn disabled (`H012`), as does a `bind` input's write.

  > **Built (leaf N1gler, 2026-12-07):** the host's state is `wb_ui::grips::Basis { text, version }`, a write is a `FileEdit { file, edit, replaced }`, and `GripHost::apply` makes the basis a drag's edits leave (the workbench host holds a package file's edit as a new version through `HostRun::with_files`, the same `Owned::hold` a Control's write takes). The release is `Released::Committed { to: Basis, … }`, and the workbench page records one edit per file that changed from the drag's basis (`Inner::record_since`, which `finish_drag` shares), so a Grip's commit is one undo step like a Control's. A `bind` input writes the same way. A single Program's `Live` keeps no versions: its package literals stay `H012`.
- A file the entry imports by path (not a package's) is not open in the editor: still refused `H012`.

## Options passed over

- **One file per commit, a second file's release a second commit.** Simpler on the wire, but a slider drag ended by a click on a package Control would hand two commits, and the editor would take them in two calls: two undo steps, and if the second waited for the next event the editor's job in between would take back its preview.
- **The page reads the commit.** The JS would only pass it on; giving it a decoder would make a second definition of the format.
- **Rehashing the manifest in the commit.** See above.
