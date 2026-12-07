//! Which kind of file the agent has open: a workbench file, a Bench file that is one or more Programs and no workbench, or a
//! library of records and functions. A file that does not build is taken as a workbench file: its findings say what is wrong.

use bench_check::{MemorySources, UiEntryKind, check};
use bench_eval::{Budget, Program};
use wb_agent::{FileKind, ProgramInfo};
use wb_workbench::workbenches;

pub(super) fn file_kind(name: &str, text: &str, sources: &MemorySources) -> FileKind {
    let ck = check(name, text, sources);
    if !ck.ok() {
        return FileKind::Workbench;
    }
    let Ok(built) = Program::build(&ck, Budget::default()) else {
        return FileKind::Workbench;
    };
    if !workbenches(&ck, &built.program).is_empty() {
        return FileKind::Workbench;
    }
    let names = built.program.programs();
    if names.is_empty() {
        let Ok(program) = Program::new(&ck, Budget::default()) else {
            return FileKind::Library(Vec::new());
        };
        let bare = program
            .functions()
            .into_iter()
            .filter(|f| program.signature(f).is_some_and(|s| s.required == 0))
            .collect();
        return FileKind::Library(bare);
    }
    // views are the file's `ui` blocks'; with several Programs they cannot be told apart by name, so none are listed
    let views: Vec<String> = if names.len() == 1 {
        ck.uis
            .iter()
            .flat_map(|u| &u.entries)
            .filter_map(|e| match e.kind {
                UiEntryKind::View => Some(format!("view {}", e.name)),
                UiEntryKind::Panel => Some(format!("panel {}", e.name)),
                _ => None,
            })
            .collect()
    } else {
        Vec::new()
    };
    FileKind::Programs(
        names
            .into_iter()
            .map(|name| ProgramInfo {
                name,
                views: views.clone(),
            })
            .collect(),
    )
}
