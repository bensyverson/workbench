# wb-package: Bench packages as data

The package layer of the Rust core: the manifest and its rules, the files map, content hashes, bundles and a store-only zip writer. It replaces the data half of `the retired JS package module` and all of `the retired JS zip module` ([the migration plan](../../project/2026-12-04-rust-core-migration-plan.md)). A package is a module's files together ([`[pkg.package]`](../../bench/MODULES.md)): the `.bench` files its manifest lists, found by `use <package>` through the manifest's `name` (`[decide.package-exports]`); which of their declarations leave the package is `[pkg.export]`, and the module checker's job, not this crate's. Bytes and text in, bytes and text out: no I/O, no JavaScript module loading, no imports. Depends on `wb-base` only (JSON, sha256, base64, the ordered map); builds for `wasm32-unknown-unknown`.

```rust,ignore
use wb_package::{check_package, read_bundle, write_bundle, zip_stored, ZipEntry};

let files = read_bundle(&text)?;                 // or fill a Files map from a folder or an upload
let checked = check_package(&files);             // manifest, file set, hashes, modules are text
if checked.diagnostics.is_empty() { /* hand checked.manifest.unwrap().modules to the checker */ }
let entries: Vec<ZipEntry> = files.iter().map(|(n, b)| ZipEntry { name: n, bytes: b }).collect();
let zip = zip_stored(&entries)?;                 // the same bytes the retired JS zip module writes
```

## The package

**Provisional schema.** Only `name` and `modules` come from the spec ([`[decide.package-exports]`](../../bench/MODULES.md)). Every other key (`version`, `description`, `license`, `examples`, `refusals`, `targets`, `files`, `origin`) is this crate's own design, ported from the retired JS package module for what carries over. The schema is pending the stage 2 dogfood (leaf UMKJAZ) and Ben's review, and may change. Whether the manifest carries a language-version field (`kit` in the retired JS package module) is undecided.

```
tiles/
  wb-package.json   the manifest: data, read before anything else
  LICENSE           the text of the license the manifest declares (with "license": this or another license text at the root, or LICENSES/<id>.txt)
  tiles.bench       a module
  lib/noise.bench   another, named by its exact path
  data/levels.json  any other file is data: hashed, never read as a module
```

| Manifest field | |
|---|---|
| `name` | required; `^[a-z][a-z0-9]*$`; what `use <name>` finds. Not `page`, the built-in page's name, nor a reserved word (`bench_syntax::lexer::is_reserved`: `use record` could not be written) |
| `version` | required; semver 2.0.0 |
| `description` | optional string |
| `license` | optional SPDX license expression (syntax only; there is no SPDX list). Declaring it requires a license text in `files` (K004): at the root, `LICENSE`, `LICENSE-MIT`, `COPYING`, `MIT.txt`; or a text directly in the root's `LICENSES/` folder (`LICENSES/<id>.txt`, the REUSE layout) (`license::is_license_text`; a `NOTICE`, `REUSE.toml` or `LICENSES/README.md` is not one, nor is a picture or PDF, nor anything in another subfolder) |
| `modules` | required, non-empty: exact paths of the package's `.bench` files. No globs |
| `examples` | optional exact `.bench` paths: Programs that must check clean (the package's regression suite; the checker runs them, this crate only names them) |
| `refusals` | optional `[{ module, code }]`: a `.bench` file that must be refused, with the code: a registry code (capital letters, three or more digits) or a language's own problem code, the name of its `check` case (MODULES.md `[check.code]`: an identifier starting lowercase, leaf `dzJcwU`). A module is not both an example and a refusal |
| `targets` | optional `[<profile>, …]`: the kit's target profiles the package promises to run on (`"targets": ["full"]`; MODULES.md `[pkg.targets]`). This crate checks the spelling (lowercase letters, digits and hyphens, once each; K002); `wb check` finds the profile (K026 for a name the kit has none of) and holds the package's Programs to it. A package never defines a profile or writes a need |
| `files` | required: `{ path: "sha256-<base64>" }` for every file but the manifest |
| `origin` | optional, written by the kit's tools: `[{ source, name, version, license, files }]`, what the package was each time it arrived from elsewhere |

Unknown keys are K002, so a `dependencies` key is caught, not ignored: a package depends on nothing but the language and its own files. Every path is normalized and relative (`is_package_path`) and holds no format control (`paths::FORMAT_CONTROLS`: Unicode category Cf, spelled as ranges: U+00AD, U+0600..0605, U+061C, U+06DD, U+070F, U+0890..0891, U+08E2, U+180E, U+200B..200F, U+202A..202E, U+2060..2064, U+2066..206F, U+FEFF, U+FFF9..FFFB, U+110BD, U+110CD, U+13430..1343F, U+1BCA0..1BCA3, U+1D173..1D17A, U+E0001, U+E0020..E007F; Unicode 16, there is no table in `std`). No path is a file and the folder of another (`a` and `a/b`). A package's modules are the files `modules` lists; a file ending in `.bench` that no list (`modules`, `examples` or `refusals`) names is held but not offered, a K023 warning. Other files are data.

## API

| Item | Does |
|---|---|
| `unknown_target(package, name, known)` | the K026 finding for a `targets` name the kit has no profile of, naming the known ones (`wb-commands` raises it: this crate has no profiles) |
| `check_manifest(text)` | `Result<Manifest, Vec<PackageDiagnostic>>`: every rule above; a leading byte order mark is ignored; all the shape problems come back together |
| `manifest_from(text, PackageSource)` | `check_manifest` for a stated source; `Authored` gives the manifest with its warnings (a K004), as `use` loads it |
| `check_package(&Files)` | `Checked { manifest, diagnostics }`: the manifest, every listed file held (K004), every held file listed (K005), each hash (K006), each `.bench` file UTF-8 (K007), a held `.bench` file no list names (K023, a warning). Dotfiles are dropped first. It checks a `PackageSource::Delivered` package. A `Files` map cannot hold a path twice, so a duplicated path is the caller's to find: `duplicate_paths` does it for a list of paths |
| `check_package_from(&Files, PackageSource)` | the same for a stated source. `Delivered` (pasted, dropped, uploaded, bundled, fetched): the hashes are the content key and the integrity check, so K004 (a listed file not held), K005 and K006 are errors. `Authored` (found on disk by `use <name>`'s search, which walks the entry file's folder and every folder above it for `packages/<name>/`, a symlinked folder too): the same three are warnings whose fix is `wb package hash` (several stale hashes are one K006 naming them all), and so is the manifest's own K004 (a module, example or refusal `files` does not list, or a declared license with no text listed: `check_package_from` reads the manifest anyway and the file checks still run). A file that is not UTF-8 text (a license file aside) is a K024 warning for `Authored` only: a package holds text files only, and `wb package hash` and `wb bundle` skip and say so. `check_manifest` itself is the `Delivered` reading. Where the check runs is the caller's. The page (`wb-core`'s `Texts`, on every open of a workbench, a pasted or bundled page included) runs it on each package and refuses the package on K005 and K006 (not K004: a listed file not given shows as a missing file, and the K004 finding is listed in the page's Diagnostics while the package still loads) and on any finding of a manifest that is present and unreadable (K001, K002: the package's files are not trusted; a package with no manifest at all stays loadable as loose files), listing the finding in its Diagnostics and not loading the package; a package edited in the page is checked only when opened, and the page rewrites its manifest's hashes where it hands the package on (Download, a Preset, the agent's run). `wb package hash` self-checks with it and `use <name>` runs it as `Authored` (`wb-commands`'s `packages.rs`). The page's package-test path reads only `check_manifest`. `wb bundle` hashes the folder into the bundle, so a bundle is `Delivered`-clean but for K004 on a license file the folder lost, which stays listed for the notices |
| `Files` | `OrderedMap<String, Vec<u8>>`: path to bytes (text as its UTF-8 bytes) |
| `file_hashes(&Files)` | the `files` a manifest should hold: every file but the manifest and dotfiles |
| `duplicate_paths(paths)` | the K025 findings for a list of package paths holding some twice: one per duplicated path, in first-seen order. A package that holds any path twice is refused; no copy is picked. Only a caller keeping a list (the page's documents, `wb-core`'s `PackageDoc` files) can meet it; the CLI reads folders into a `Files` map, where a path cannot repeat |
| `hash_bytes(bytes)` | `sha256-<base64>` (wb-base's `sha256_sri`) |
| `content_key(&FileHashes, manifest_text)` | the hash of the sorted `path\0hash\n` lines plus the manifest's own line, the retired JS package module's `contentKey` |
| `read_bundle(text)` / `write_bundle(&Files)` | the one-file form `{ "format": "wb-bundle", "files": { path: text \| { "base64" } } }`; K010 on a bad one; the written text is `JSON.stringify(_, null, 2)` plus a newline, paths sorted |
| `zip_stored(&[ZipEntry])`, `crc32` | a store-only zip, the retired JS zip module's bytes; `ZipError` says what it refused |
| `paths::{is_package_path, is_dot_path, is_module_path, is_format_control, file_and_folder, resolve_relative}` | the path rules, for the checker's `use` resolution too |
| `license::is_license_expression` | the SPDX syntax check |
| `CODES` | the registry slice for `wb_base::Registry` |

**As a source for the checker:** `Files` is `OrderedMap<String, Vec<u8>>`, and `bench-check` implements its `SourceProvider` for that type (this crate stays free of it): `.bench` paths as files, any path as a data file, a glob listed from the map. It names no package; resolving `use <name>` through a manifest's `modules` is a wrapper the package-checking host will write.

## Origin and notices

The rules of [package edits, origin and reload](../../project/2026-12-03-package-edits-origin-reload-draft.md), pure functions over `Files` (`src/origin.rs`, `src/notices.rs`). Editing is not forking: `origin` is written only when a package arrives from elsewhere, and "modified" is derived by comparing the files' hashes, name, version and license with the last entry, so reverting clears it. The kit warns and never refuses because of a license.

| Item | Does |
|---|---|
| `record_arrival(&Files, source)` | the files unchanged (dotfiles left behind) plus an `origin` entry, unless the package already matches its last one. A package whose manifest does not describe its files is refused (K007 alone arrives with a warning) |
| `remove_last_origin(text)` | a person marks the package as theirs: the last entry only |
| `origin_changes(&Manifest, &FileHashes)`, `entry_changes(before, entry)` | how the package differs from what last arrived (`None` with no origin), and how one entry differs from the one before it |
| `folder_source`, `is_local_path`, `is_source` | what a `source` may be: never a path of this machine or a user's name by default |
| `notices_of(&[(label, Files)])` | per package: license, origin, changes, terms, license files' texts and warnings (all rights reserved, no text or only empty ones, not UTF-8, license changed). Under each origin entry after the first it names what differed from the one before (`differed` in the JSON), since "modified" speaks only of the last arrival. A text prints without its byte order mark. A package whose manifest cannot be read is listed under `unread`, never left out |
| `format_notices`, `notices_json` | the report. Every control, bidi and other format character is spelled `\uXXXX`, license texts are indented, odd file names are quoted |
| `license_terms` | the identifiers with share-alike, noncommercial or no-derivatives terms (by identifier; there is no SPDX list) |
| `license::license_name(path)` | what a name says, in any letter case. `Text`, printed: a word `license`, `licence`, `copying`, `notice`, `unlicense`, `copyright` or `eula` (or a plural) in the name (`LICENSE.html`, `COPYING.LESSER`, `MIT-LICENSE`), `notice`, `copying` or `copyright` as a capitalized part (`ThirdPartyNotices.txt`), a stem that is a common SPDX id (`MIT.txt`, `OFL.txt`), any file under `LICENSES/`, or `REUSE.toml`. `Unprinted`, named in a warning: a text holding a NUL, "license" inside a longer word (`LicenseAgreement.txt`), or a picture, PDF or office file whose whole name says license (`LICENSE.pdf`, not `license-plate.png` or `copyright.png`), or names a license agreement (`LicenseAgreement.pdf`). Source and data files (`license.bench`, `.js`, `.json`, `.csv`, other `.toml`) are neither. Either kind is part of the package even when it is not UTF-8 (`is_license_file`) |
| `Notices::skipped_link(label, path)` | a warning that a link was not read; the verbs call it for every link in a package |

## Invariants

- **The hash and the content key are the retired JS package module's, byte for byte**, and the zip is the retired JS zip module's, entry for entry: goldens written by the retired JS parity job (`tests/golden/{hash,zip,bundle}.json`; hash and key cases, 7 zips and 11 refusals, 5 bundle texts) are read by `tests/it/golden.rs` ([scripts/parity](../../scripts/parity/README.md)). The key sorts paths by UTF-16 code unit, as JavaScript does.
- **Hashes are over bytes.** A file hashes the same however a host held it, a byte order mark included. A file that is not UTF-8 is data (or K007 if it is a `.bench` file).
- **The zip is reproducible:** one fixed timestamp (1980-01-01), no extra fields, no Zip64. It refuses a name that is not a plain relative path or has a format control (`BadName`), a name twice, a file and a folder of one name (`FileAndFolder`), more than 65,534 entries, a name over 65,535 bytes and an archive (local part, directory and end record together) over 4 GB less 2 bytes (`TooLarge`, checked before the buffer is sized, so a 32-bit `usize` cannot overflow). A `Files` map is not zipped in a fixed order by this crate: the caller's order is the archive's.
- **The manifest is read by wb-base's JSON reader**, which refuses a repeated key (K001). A diagnostic names its `file` when the problem is in one file of the package.
- **A shape error hides the missing-file check:** K004 for a name not in `files` is reported only when the manifest is otherwise clean, so one typo is one message.
- **Zero crates beyond wb-base, dev-dependencies included.**

## Left out of the retired JS package module, and why

| the retired JS package module had | Here | Why |
|---|---|---|
| `entry` (dialect, grammar, ui, runtime, tool), `lib`, `foreign`, `modules` as trusted UI modules, `tests`, `kit` (Definition API version) | not carried | JS-DSL concepts: the retired JS define module's builders, a UI's elements, a runtime, JS escape hatches. A Bench package is the `.bench` files `modules` lists. A language version field is not in MODULES.md; add one when the language has a version to check |
| K003, K008 to K009, K011 to K022 | not carried, numbers not reused | each judged what a loaded JS module exports, a UI's modules, an example's run or a Dialect's data files |
| K007 as an import scan (`scanImports`, `rewriteSpecifiers`, cycle check) | K007 now means "a `.bench` module that is not UTF-8" | imports are Bench `use`s, resolved and checked by bench-check (`resolve_relative` is here for it) |
| `loadPackage`, `checkExamples`, `checkTests`, `packageReference` | not carried | they import and run JS; running a Bench package's examples is the checker's and `wb-run`'s |
| Dialect `files` (data files named in `defineDialect`, K017 and K018) | not carried | a Bench `file` constant (`[file.text]`, `[file.json]`) is checked where it is declared; this crate holds and hashes the files |
| bundle text-or-bytes distinction | one `Vec<u8>` | Rust has no string/bytes split: a file is written as text if it is UTF-8, else base64, so a UTF-8 file given to the JS writer as bytes would be text here |

## Codes

| Code | Meaning |
|---|---|
| K001 | No `wb-package.json`, or one that is not UTF-8 text, JSON with no repeated key, or a JSON object |
| K002 | A manifest field that is missing, unknown or the wrong shape: a glob, a path that is not a normalized relative path, holds a format control, names a dotfile or is a file and a folder of another,  a module that does not end in `.bench`, a bad name (`page` and the reserved words among them), version, license expression, hash, refusal code or origin entry, a module that is both an example and a refusal |
| K004 | A file the manifest names (in `files`, `modules`, `examples` or `refusals`) that `files` does not list, a declared license with no license text at the root or in `LICENSES/` in `files`, or a file in `files` that the package does not hold (all warnings for an `Authored` package) |
| K005 | A file in the package that the manifest's `files` does not list (a warning for an `Authored` package) |
| K006 | A file whose hash is not the one the manifest lists: it changed after the package was hashed (a warning for an `Authored` package) |
| K007 | A `.bench` module that is not UTF-8 text |
| K010 | A bundle that is not `{ "format": "wb-bundle", "files": { path: text \| { "base64": bytes } } }` |
| K023 | Warning: a `.bench` file the package holds that no list (`modules`, `examples`, `refusals`) names |
| K024 | Warning: a file in an `Authored` package that is not UTF-8 text and that the manifest does not list: it is no part of the package. It stands in for the K005 warning of the same file (`wb package hash` skips the file, so "list it with its hash" would name no fix); `wb package hash` and `wb bundle` skip it and say so. A non-text file the manifest lists (a picture or a ROM the package ships) is the package's own: hashed, checked (K006) and carried as bytes, and draws no K024. A `Delivered` package has no K024, since a bundle may carry bytes as base64 |
| K026 | A manifest's `targets` names a profile the kit has none of (raised by `wb check`, which knows the profiles; `unknown_target`). The fix lists the known profiles |
| K025 | A package holds one path twice: its file list names the same path more than once. The package is refused, one finding per path, no copy picked (`duplicate_paths`; a `Files` map cannot hold a path twice, so only a list-keeping caller, the page's documents, can meet it) |
| K027 | Warning: the page `wb bundle` writes is over `wb_bundle::ARTIFACT_CAP`, the 16 MiB a published artifact holds. The page is written; the publish would refuse it (`wb-commands` raises it: `size_warning`) |

The letters and numbers are the retired JS package module's, so a message stays familiar; the Rust list is `codes::CODES` and a test holds the two together. Every diagnostic carries a message and a fix.

## Tests

Integration tests are one binary, `tests/it/main.rs` (`cargo test -p wb-package --test it [<file name>]`; the file name filters by module). **To add a test file:** put it in `tests/it/`, add `mod <name>;` to `tests/it/main.rs`, and reach a helper folder (`tests/common/`, declared there with `#[path = "../common/mod.rs"]`) as `use crate::common;`, never `mod common;`. A file left loose in `tests/` still builds, as its own binary, but costs a link and runs serially: keep one there only if it needs its own process (a `#[global_allocator]` or process-wide state) and say why in its header. A test over about 2 s goes behind `#[ignore = "prerelease"]`.

## Traps

- **A refusal's `code` of `L04` or `l004` is K002** → codes are capital letters then three or more digits (wb-base's registry rule); the retired JS package module took exactly one letter and three digits. (confirmed 2026-12-04)
- **`resolve_relative("a/b.bench", ".")` is `a`, not nothing** → ported as the retired JS package module has it: only a result with no part at all is `None`; the caller checks the result is a module. (confirmed 2026-12-04)
- **A bundle written here differs from the JS one for a file the JS side held as bytes that are UTF-8** → expected: Rust writes UTF-8 as text; both read back to the same bytes. The same goes for integer-like names (`2`, `10`): JS lists them first, in numeric order, Rust sorts every path by UTF-16 unit. (confirmed 2026-12-04)
- **A path with U+202E, U+200B or another format control, or `a` beside `a/b`, is refused (K002, K010, `ZipError`)** → rename it; the set is `paths::FORMAT_CONTROLS`, so a newer Unicode's Cf character is not caught until it is added. (confirmed 2026-12-04)
