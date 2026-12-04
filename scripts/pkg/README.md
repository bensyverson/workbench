# scripts/pkg: package tools

Thin command-line tools over [kit/package](../../kit/package/README.md): one writes a package's hashes, one packs a package into one bundle file, one copies a package from elsewhere and records where it came from, and one reports the notices of a workbench's packages. All ignore dotfiles (any path part starting with `.`, which is never part of a package; `checkPackage` ignores them too). The folder reader and `hashDir` are in `dir.js`, which the trial checker and tests also use.

```sh
node scripts/pkg/hash.js <dir>                 # rewrite <dir>/wb-package.json's "files": every file under <dir> but the manifest, sorted, each with its sha256-<base64>
node scripts/pkg/bundle.js <dir> > tiles.wb.json   # one JSON file: { "format": "wb-bundle", "files": { path: text | { "base64": … } } } (a binary file as base64), manifest included
node scripts/pkg/vendor.js <from> <to> [--source <text>]   # copy a package from elsewhere, appending to its "origin"
node scripts/pkg/vendor.js --mine <dir>        # mark a package as yours: remove the last origin entry
node scripts/pkg/notices.js <workbench file or folder> [--json] > NOTICES.txt
```

A package diagnostic that says to rehash (K001, K004, K005, K006, K017) prints this folder's `hash.js` by its whole path, so the line runs from any folder; where the kit is not on disk (a page), it prints `<kit>/scripts/pkg/hash.js`.

`hash.js` keeps every other manifest field as written, and prints how many files it hashed; run it after any change to a package's files. It replaces the manifest in one step (a linked manifest stays a link), so a run cut short leaves the old one whole. Run it before `bundle.js` so the bundle's manifest is current. A bundle is read in the page by `readBundle` as the same `{ path: text | bytes }` map a set of picked files makes. `dir.js` reads a file as text when it is valid UTF-8, else as bytes (a PNG), and `hash.js` hashes its bytes.

## vendor.js

What `origin` is: [kit/package](../../kit/package/README.md#origin-and-notices). Editing a package needs no tool and records nothing.

- `<from>` is a package folder, or a link to one. The copy is real files: `<from>`'s files unchanged, and the manifest rewritten only when an entry is appended. A link to a single file inside a package is not read (nor by `hash.js`), so such a package is refused as missing that file (K004).
- `<to>` must not exist, or be an empty folder: anything else there (a dotfile counts, as does a link) is refused and nothing is written. It may not be inside `<from>`. Its `..` and trailing `/` are resolved as text first (`link/../x` is `x` beside the link). An empty argument is exit 2. The manifest is written last, so a copy cut short is not a package.
- **A `<from>` whose manifest does not describe its files** (stale hashes among them) is refused, with the diagnostics and their fixes: its author rehashes it, or you get a fresh copy. One this kit cannot load for another reason (K003, another kit version; K007, an import) is copied with a warning.
- `--source <text>` is what the entry records as where the package came from. The default is `<from>`'s folder name, never its path (`a local folder` when that is the home folder, in any case, or when the name is not one line of text), so nothing about this machine travels with a copy unless you write it.
- `--mine <dir>` rewrites `<dir>/wb-package.json` alone (through a link to `<dir>`, the folder it names; a manifest that is itself a link is refused, exit 4), in one step: the new text is written beside it as a dotfile and renamed over it, so its folder must be writable too (exit 5 when it or the manifest is not, and nothing is changed). **Each run removes one more entry.**

## notices.js

Reads the packages a workbench file imports or re-exports from the folders beside it (a folder given is its `workbench.js`; a package's folder is that package alone) and prints the report to stdout; it writes no file. Links to package folders are followed. It runs no package code. A workbench file that does not parse, or a package that is missing or whose manifest does not check, means **no report** (exit 4), not a shorter one. Warnings (a package from elsewhere with no license, a declared license with no text, stale hashes) are part of a report that exits 0.

What `hash.js`, `vendor.js` and `notices.js` print of a package or a workbench file (an origin's source, a file or folder name, a diagnostic, `--json`) has its control characters, line separators and bidi overrides and marks spelled `\uXXXX` (kit/package's `visible`); what is recorded or read back from the JSON is unchanged.

## Exit codes

The house table: 0 done; 1 `vendor.js --mine` on a package with no origin; 2 a bad invocation (`--help` prints the usage and exits 0; so does a bare `vendor.js` or `notices.js`, while a bare `hash.js` or `bundle.js` exits 2); 3 `vendor.js`'s `<to>` is taken; 4 a folder or file is missing or cannot be loaded (`hash.js` leaves a manifest that is not JSON untouched); 5 `vendor.js` or `hash.js` could not write. Checking a package is [scripts/pkg-trial/check.js](../pkg-trial/README.md). Tests: `test/` drives the binaries on temp folders.
