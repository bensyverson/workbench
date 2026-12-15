# Test fixtures

Workbench files the crate tests read, kept out of `examples/`: the gallery's entries (`examples/gallery/gallery.json`)
replaced the stand-ins that used to live here as `examples/workbench-page/{survey,camera}`.

- `workbench-page/camera` and `workbench-page/survey`: a workbench page file (a `Workbench` composition) with the
  packages beside it. `wb-cli`, `wb-core` and `bench-export` tests include them (`include_str!` or a folder walk).

These are fixtures, not shipped examples: nothing in `web/`, the gallery or `scripts/` serves them, and a change
here is a change to what the tests hold, not to what a person runs. The package manifests' hashes are part of the
fixture: edit a `.bench` text and run `wb package hash <package dir>` (wb-cli's Traps), or the checker warns K006.
