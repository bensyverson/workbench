//! What kind of file is open, which decides what the verbs mean: a workbench file composes parts, a Bench file that is one
//! Program (or several, none a workbench) plays that Program, and a file of neither is a library of records and functions.

use bench_check::MemorySources;

/// A Program of a file, as `show()` and the prompt name it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProgramInfo {
    pub name: String,
    /// Its views and panels, each as `view <name>` or `panel <name>`.
    pub views: Vec<String>,
}

/// The kind of the file in force.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum FileKind {
    /// A workbench file, or one that does not build (its own findings say so): the `wb` workbench commands.
    #[default]
    Workbench,
    /// Builds, holds Programs and no workbench.
    Programs(Vec<ProgramInfo>),
    /// Builds and holds neither: its functions without parameters, which `play()` calls.
    Library(Vec<String>),
}

/// The open file as a snippet sees it: its text and what its imports are found in.
#[derive(Clone, Debug)]
pub struct Document {
    pub name: String,
    pub text: String,
    pub sources: MemorySources,
}

impl FileKind {
    /// The sentence the prompt says about the open file.
    pub fn describe(&self) -> String {
        match self {
            FileKind::Workbench => {
                "The open file is a workbench file: `check()`, `show()` and `play()` act on the workbench it composes.".into()
            }
            FileKind::Programs(ps) => {
                let names: Vec<String> = ps.iter().map(|p| format!("`{}`", p.name)).collect();
                format!(
                    "The open file is a single-Program file, not a workbench (Program {}): there are no parts and no workbench to compose. \
`check()` gives the file's findings and builds it; `play(until)` runs its Program and says what it holds at the last instant, and `run(lines)` presses its views' elements and reads the change; \
`show()` lists its Programs, their views and the file's status.",
                    names.join(", ")
                )
            }
            FileKind::Library(_) => "The open file holds no Program and no workbench, only records and functions: `check()` gives its findings, \
`play()` calls its functions that take no parameters, `show()` lists them."
                .into(),
        }
    }

    /// The head `show()` prints before the file's status.
    pub(crate) fn show_head(&self, name: &str) -> String {
        match self {
            FileKind::Workbench => String::new(),
            FileKind::Programs(ps) => {
                let mut s = format!("{name} is a single-Program file, not a workbench. Programs:\n");
                for p in ps {
                    if p.views.is_empty() {
                        s.push_str(&format!("  {}\n", p.name));
                    } else {
                        s.push_str(&format!("  {} ({})\n", p.name, p.views.join(", ")));
                    }
                }
                s
            }
            FileKind::Library(fns) => {
                let list = if fns.is_empty() {
                    "none".to_owned()
                } else {
                    fns.join(", ")
                };
                format!(
                    "{name} holds no Program and no workbench: a library of records and functions. Functions without parameters: {list}.\n"
                )
            }
        }
    }
}
