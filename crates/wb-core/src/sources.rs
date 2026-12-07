//! The packages a run job's files make (leaf 4jWnye): the run worker checks, runs and composes the Program against
//! them, so a workbench file's `use "<package>"` finds what the page opened. A file is named
//! `<package>/<path in the package>` (`Texts::run_files` writes them); a path with no package is not a module. A
//! `.bench` file is a module; any other file is data a `file` declaration may read.

use bench_check::MemorySources;
use wb_abi::RunFile;

/// The sources a job's `files` make: each package with its modules, in the order given.
pub fn sources_of(files: &[RunFile]) -> MemorySources {
    let mut packages: Vec<(&str, Vec<(&str, &str)>)> = Vec::new();
    for f in files {
        let Some((package, path)) = f.path.split_once('/') else {
            continue;
        };
        match packages.iter_mut().find(|(p, _)| *p == package) {
            Some((_, list)) => list.push((path, f.text.as_str())),
            None => packages.push((package, vec![(path, f.text.as_str())])),
        }
    }
    packages.into_iter().fold(MemorySources::new(), |m, (p, list)| {
        let (modules, data): (Vec<_>, Vec<_>) = list.into_iter().partition(|(path, _)| path.ends_with(".bench"));
        let m = data
            .into_iter()
            .fold(m, |m, (path, text)| m.with_package_data_file(p, path, text.as_bytes()));
        m.with_package_files(p, &modules)
    })
}
