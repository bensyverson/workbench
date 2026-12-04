# kit/zip

A writer of store-only zip archives: `zipStored(entries)` takes `[{ name, bytes }]` and gives the archive's bytes, and `crc32(bytes)` is the checksum it writes. No DOM and no Node, so it runs in the page and in a checker. The page uses it to deliver a file whose type an artifact's `downloads` refuses ([kit/page/host](../page/host/README.md#actions)).

## Invariants

- Entries are stored (method 0), never compressed, in the order given, each local header holding its CRC and sizes (no data descriptor), then the central directory and the end record. No comments, extra fields or directory entries: a folder is the `/` in a name, so one archive holds a folder of files.
- Every name is written as UTF-8 with general purpose bit 11 set.
- Every entry is dated 1980-01-01 00:00, so the same entries make the same bytes.
- It throws on a name that is not a plain relative path (empty, absolute, a trailing `/`, a `.` or `..` step, a backslash, a NUL) or is given twice, and past what a zip without Zip64 counts: 65,534 entries, a name of 65,535 bytes, 4 GB.

It reads no archive. The tests hold it to the system's `unzip` (skipped where `/usr/bin/unzip` is absent) and to a walk of the bytes by the format's offsets with Node's CRC32.
