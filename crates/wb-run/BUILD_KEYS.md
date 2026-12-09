# wb-run build keys: content keys, revisions, build events and the why text

The Rust port of the retired JS build module for one Bench Program (leaf `9vjOPg`). Files: `src/build_key.rs`, `src/build_event.rs`, `src/build_why.rs`; tests `tests/it/build_keys.rs` (30). No I/O; builds for wasm32; the key is plain text (`sha256-<base64>`, and the same digest as 64 hex digits for a file or a compiled-module cache name).

```rust,ignore
let m = MemorySources::new().with_file("util.bench", "...");
let rec = RecordingSources::new(&m);                       // records every answer, a miss included
let ck = check("main.bench", &text, &rec);                 // check through it
let mut spec = BuildSpec::new("walker", "main.bench", &text);
spec.packages.insert("geo".into(), wb_package_content_key); // wb-package's content_key, per package
let build = Build::new(&spec, &rec.reads());               // build.key, build.inputs, build.decls
let rev = next_revision(prev.as_ref(), &build.key);        // 1; same when the key is unchanged; next when it changed
let ev = BuildEvent::new("walker", Boundary { after, before }, (&rev0, &build0), &build, ok, EventNote::default());
println!("{}", why(&[ev], Some("walker"), None));
```

The key is computed after `check` and before `Program::build`, so a cache keyed by it (the wasm module cache, the rebuilds leaf) skips the build.

## What the key hashes

`sha256` over the canonical JSON (wb-base's) of: the kit version (`KEY_FORMAT` + the crate version), the Program name, the budget (as text, so a `u64` past 2^53 keeps its digits), each package's content key (wb-package's `content_key`, reused, not rebuilt), and `inputs`: a map from a label to the hash of what the build read. Labels: `entry <path>`, `file <path>`, `package <name>`, `package-file <name> :: <path>`, `package-paths <name>`, `package-notes <name>`, `data <package> :: <path>`, `glob <package> :: <pattern>`. A read that found nothing is `absent`. Hashes are wb-base's `sha256_sri`, the function wb-package's `hash_bytes` wraps.

## Decisions (each with the option passed over)

- **The dependency list is what the checker read, recorded at the `SourceProvider` seam.** The retired JS build module keys on a built record whose `reads` lists build-time reads. In Bench the checker asks a provider for every file, package, data file and glob, so `RecordingSources` records those answers and the key cannot miss an input the host forgot to list. Passed over: the host lists the files (a forgotten one is a stale cache); hashing `Checked` (it keeps no source text, and a data file's decoded value is not its bytes).
- **A miss is an input.** A file that was absent and appears changes the key (`absent` is the fingerprint).
- **A glob's listing is hashed sorted; a manifest package's file list is hashed in order.** The checker sorts a glob's matches, so the provider's order is no input; a manifest's order is the package's.
- **A composed part keys on the part of the entry its chain reaches** *(leaf `joJ8zm`, Ben's ruling 2026-12-09)*: the entry text less the declarations neither the part's `let` nor a param reaches by name (`entry_of`; the rule is in the README's composed-run section). The rest of this file's rules hold for that text. A `let` no part's chain reaches stays in every key, since every build evaluates it; blank lines between declarations are no part of a key. A kept part's Program is of the older text, so a position its check gives is that text's; a trap names its kind and function, and the page reads no position off a part. Records written before joJ8zm whose in-place edits touch one part replay with N005 (the kept part no longer steps at the edit); v1 has not shipped, so there is no compatibility marker. Passed over: the whole entry in every part's key (an edit of one part restarted all).
- **The key is of the text, comments and whitespace included.** Passed over: a token-normalized key, which would keep the key through a comment edit. A trap or diagnostic names a line, so a cached Program from other text would report the wrong one. Un-park it if a measured rebuild cost says so, with spans moved onto the new text.
- **A param's live value is no input; a param's source default is.** The retired JS build module hashes a param's declaration but not its value and keeps the revision when a param change builds the same record. In Bench an input's `set_param` changes the live value only (constants computed at build keep theirs), so there is nothing to rebuild; an edit of `param(10, ...)` is an edit of the file, so the entry's text hash moves. There is no `param` trigger and no `valueType`. Passed over: a `param` cause and a key without defaults; it would need the build to take param values, which `Program::build` does not.
- **No `glue` trigger.** A workbench file edit is a file read; its change shows as a `Read` cause. The workbench leaf may add one if the call that made the edit is worth saying.
- **A package's content key is a host input, not a dependency on wb-package.** The crate takes the string; it covers what the checker does not read (the manifest, licenses). wb-run does not depend on wb-package, so no Cargo change.
- **Causes are found, not given.** The retired JS build module's host passes a trigger; here `causes(before, after)` compares the two builds (`Kit`, `Program`, `Budget`, `Package`, `Read`), so a cause cannot be forgotten or disagree with the key. A failed rebuild still says what the attempt changed.
- **`record` becomes `reads` (by label) and `kernels` becomes `decls`.** The retired JS build module compares the record's top-level keys and each lambda's emitted source. Bench has no emitted kernels until bench-ir lowers; a declaration compared by the hash of its text (from its head to the next declaration's, less the comment lines before that head) is the unit that exists. The leaf that lowers can add emitted sources beside it.
- **Seed and params are run inputs, not build inputs.** A Program's build does not read the seed; the run does.
- **The why text is a new format, not the retired JS build module's version 2.** It keeps the retired JS build module's shape (head count, a block per build, `because:`, `key:`, the compared names, `consumers:`) but not its `inputs:` and `edges:` lines or its superseded-build wording: those need the run log and the re-plan, which are the rebuilds and seams leaves'. `consumers:` is the host's list.

## For the rebuilds leaf (`CDuNRA`)

> Built (README.md, "Rebuilds"): the notes below were its brief. A param input that changes a build-time constant rebuilds the Program from the same `Checked` with a `Cause::Param` event and no key change, which this file's "A param's live value is no input" decision did not foresee.

- Check through a `RecordingSources` every time, build a `Build` from `rec.reads()`, and compare `build.key` with the running revision's before `Program::build`: an equal key is a no-op rebuild (keep the Program, keep the revision; the event says so).
- `Revision` is per Program name in one run: keep the running `(Revision, Build)` pair; a failed rebuild passes `ok = false` and keeps both.
- The `Boundary` and `input` (a position in the run log) are the host's; the event only carries them.
- A param input needs no rebuild. If the leaf decides a param edit made through the page should rebuild (text edit of the default), it arrives as an entry-text change.
- The key says nothing about the seed or the log: a replay compares state hashes, not keys.

## Traps

- **A pinned key test fails after a change to the checker's reads or to the key's text** → that is the point: update `PINNED` in `tests/it/build_keys.rs` and bump `KEY_FORMAT`. (confirmed 2026-12-05)
- **Two keys differ for one world** → check the provider answers deterministically (a provider that lists a glob in random order is sorted here; one whose `file` answers differ between calls is not). (confirmed 2026-12-05)
