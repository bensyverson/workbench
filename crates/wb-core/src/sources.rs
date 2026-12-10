//! The packages a run job's files make (leaf 4jWnye): the run worker checks, runs and composes the Program against
//! them, so a workbench file's `use <package>` finds what the page opened. A file is named
//! `<package>/<path in the package>` (`Texts::run_files` writes them); a path with no package is not a module. A
//! `.bench` file is a module; any other file is data a `file` declaration may read.

use crate::texts::{Role, role_of};
use bench_check::MemorySources;
use wb_abi::RunFile;
use wb_package::{MANIFEST_PATH, check_manifest};

/// A file of a package: its path in the package and its bytes.
type Held<'a> = (&'a str, &'a [u8]);

/// The files of a package `use` may load: with a valid manifest, all but the manifest, the examples and the
/// refusals (those are the package's own tests, run alone); with no manifest at all (loose files), every file. A package
/// whose manifest is present and invalid never reaches here: the page refuses it (`Texts::run_files`).
fn loadable(list: Vec<Held<'_>>) -> Vec<Held<'_>> {
    let manifest = list
        .iter()
        .find(|(path, _)| *path == MANIFEST_PATH)
        .and_then(|(_, bytes)| check_manifest(std::str::from_utf8(bytes).ok()?).ok());
    let Some(manifest) = manifest else {
        return list;
    };
    list.into_iter()
        .filter(|(path, _)| {
            *path != MANIFEST_PATH && !matches!(role_of(&manifest, path).0, Role::Example | Role::Refusal)
        })
        .collect()
}

/// The sources a job's `files` make: each package with its modules, in the order given.
pub fn sources_of(files: &[RunFile]) -> MemorySources {
    let mut packages: Vec<(&str, Vec<Held>)> = Vec::new();
    for f in files {
        let Some((package, path)) = f.path.split_once('/') else {
            continue;
        };
        match packages.iter_mut().find(|(p, _)| *p == package) {
            Some((_, list)) => list.push((path, f.bytes.as_slice())),
            None => packages.push((package, vec![(path, f.bytes.as_slice())])),
        }
    }
    packages.into_iter().fold(MemorySources::new(), |m, (p, list)| {
        let list = loadable(list);
        let (modules, data): (Vec<_>, Vec<_>) = list.into_iter().partition(|(path, _)| path.ends_with(".bench"));
        let m = data
            .into_iter()
            .fold(m, |m, (path, bytes)| m.with_package_data_file(p, path, bytes));
        // a module is text (a package whose module is not never opens: K007), so one that is not is no module
        let modules: Vec<(&str, &str)> = modules
            .into_iter()
            .filter_map(|(path, bytes)| Some((path, std::str::from_utf8(bytes).ok()?)))
            .collect();
        m.with_package_files(p, &modules)
    })
}
