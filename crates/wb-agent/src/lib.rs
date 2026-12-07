#![doc = include_str!("../README.md")]

mod failure;
mod file_kind;
mod ledger;
mod prompt;
mod requests;
mod shorthand;
mod snippet;
mod tool;

pub use failure::{Failure, FailureAct, GONE, SAMPLE_FAILURES, failure_of};
pub use file_kind::{Document, FileKind, ProgramInfo};
pub use ledger::Ledger;
pub use prompt::{MAX_PROMPT_BYTES, PackageText, PromptInput, build_prompt};
pub use requests::{Done, Finished, Phase, RequestView, Requests, State, Step};
pub use shorthand::command_to_snippet;
pub use snippet::{Call, CliAnswer, VERBS, World, host_decls, run_input};
pub use tool::{MAX_RESULT_BYTES, TOOL_NAME, cut, tool_json};
