//! The kit's own packages, built in (WORKBENCH.md `[wb.kit-package]`): `use workbench`,
//! `use view`, `use units`, `use shade`, `use roots`, `use host`, and the standard library's `png`, `csv`, `date`, `json`, `regex`, `text` and `wav` resolve to these before any package a host holds, so a
//! program needs no folder for them. The text is the kit's, `bench/packages/<package>/`: `<package>.bench` for a package
//! of one file, and for one of several (`png`, `json`, `text`) the files its manifest's `modules` list, in that order.

/// A file of a built-in package: its path in the package and its text.
pub(crate) type File = (&'static str, &'static str);

/// Whether `use <name>` is one of the kit's own packages, which need no folder.
pub fn is_builtin(name: &str) -> bool {
    files(name).is_some()
}

/// The files of a built-in package, by the name `use` writes. A package of one file names it by the package's own name.
pub(crate) fn files(name: &str) -> Option<&'static [File]> {
    match name {
        "workbench" => Some(&[(
            "workbench",
            include_str!("../../../bench/packages/workbench/workbench.bench"),
        )]),
        "view" => Some(&[("view", include_str!("../../../bench/packages/view/view.bench"))]),
        "units" => Some(&[("units", include_str!("../../../bench/packages/units/units.bench"))]),
        "host" => Some(&[("host", include_str!("../../../bench/packages/host/host.bench"))]),
        "shade" => Some(&[("shade", include_str!("../../../bench/packages/shade/shade.bench"))]),
        "roots" => Some(&[("roots", include_str!("../../../bench/packages/roots/roots.bench"))]),
        "png" => Some(&[
            (
                "checksum.bench",
                include_str!("../../../bench/packages/png/checksum.bench"),
            ),
            (
                "inflate.bench",
                include_str!("../../../bench/packages/png/inflate.bench"),
            ),
            ("decode.bench", include_str!("../../../bench/packages/png/decode.bench")),
            (
                "deflate.bench",
                include_str!("../../../bench/packages/png/deflate.bench"),
            ),
            ("encode.bench", include_str!("../../../bench/packages/png/encode.bench")),
        ]),
        "csv" => Some(&[("csv", include_str!("../../../bench/packages/csv/csv.bench"))]),
        "text" => Some(&[
            (
                "lower-table.bench",
                include_str!("../../../bench/packages/text/lower-table.bench"),
            ),
            (
                "upper-table.bench",
                include_str!("../../../bench/packages/text/upper-table.bench"),
            ),
            (
                "fold-table.bench",
                include_str!("../../../bench/packages/text/fold-table.bench"),
            ),
            ("text.bench", include_str!("../../../bench/packages/text/text.bench")),
        ]),
        "regex" => Some(&[("regex", include_str!("../../../bench/packages/regex/regex.bench"))]),
        "wav" => Some(&[("wav", include_str!("../../../bench/packages/wav/wav.bench"))]),
        "date" => Some(&[("date", include_str!("../../../bench/packages/date/date.bench"))]),
        "json" => Some(&[
            ("value.bench", include_str!("../../../bench/packages/json/value.bench")),
            ("parse.bench", include_str!("../../../bench/packages/json/parse.bench")),
            ("print.bench", include_str!("../../../bench/packages/json/print.bench")),
        ]),
        _ => None,
    }
}

/// One file of a built-in package, by its path in the package.
pub(crate) fn file(name: &str, path: &str) -> Option<&'static str> {
    files(name)?.iter().find(|(p, _)| *p == path).map(|(_, text)| *text)
}
