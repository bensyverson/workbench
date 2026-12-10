//! The kit's own packages, built in (WORKBENCH.md `[wb.kit-package]`): `use workbench`,
//! `use view`, `use units`, `use shade` and `use host` resolve to these before any package a host holds, so a workbench file needs no
//! folder for them. The text is the kit's, `bench/packages/<package>/<package>.bench`.

/// Whether `use <name>` is one of the kit's own packages, which need no folder.
pub fn is_builtin(name: &str) -> bool {
    text(name).is_some()
}

/// The text of a built-in package, by the name `use` writes.
pub(crate) fn text(name: &str) -> Option<&'static str> {
    match name {
        "workbench" => Some(include_str!("../../../bench/packages/workbench/workbench.bench")),
        "view" => Some(include_str!("../../../bench/packages/view/view.bench")),
        "units" => Some(include_str!("../../../bench/packages/units/units.bench")),
        "host" => Some(include_str!("../../../bench/packages/host/host.bench")),
        "shade" => Some(include_str!("../../../bench/packages/shade/shade.bench")),
        _ => None,
    }
}
