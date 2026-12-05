//! Checks and runs a function of the open document by calling the `wb` verbs, so the page and
//! the command line cannot disagree.

use crate::result::Outcome;
use bench_check::SourceProvider;
use wb_base::{Value, parse};
use wb_commands::{Exit, Host, run_cli};

/// The one document the page has open, as a `wb` host: no other file exists.
struct OpenDoc<'a> {
    name: &'a str,
    text: &'a str,
}

impl SourceProvider for OpenDoc<'_> {
    fn file(&self, _path: &str) -> Option<String> {
        None
    }
    fn package(&self, _name: &str) -> Option<String> {
        None
    }
}

impl Host for OpenDoc<'_> {
    fn read_entry(&self, path: &str) -> Result<String, String> {
        if path == self.name {
            Ok(self.text.to_string())
        } else {
            Err("no such document".into())
        }
    }
    fn read_bytes(&self, _path: &str) -> Result<Vec<u8>, String> {
        Err("the page reads no files".into())
    }
    fn write_file(&self, _path: &str, _bytes: &[u8]) -> Result<(), String> {
        Err("the page writes no files".into())
    }
}

/// `wb bench run <name> <function>` on `text`, as an outcome.
pub fn run_function(name: &str, text: &str, function: &str) -> Outcome {
    let args = [
        "bench".to_string(),
        "run".into(),
        name.to_string(),
        function.to_string(),
    ];
    let out = run_cli(&args, &OpenDoc { name, text });
    interpret(out.exit, &out.stdout, &out.stderr)
}

/// What a `wb bench run` answer means.
pub fn interpret(exit: Exit, stdout: &str, stderr: &str) -> Outcome {
    match exit {
        Exit::Ok => match parse(stdout.trim()) {
            Ok(v) => Outcome::Value(v),
            Err(_) => Outcome::Stopped(format!("the result is not JSON: {}", stdout.trim())),
        },
        Exit::No => match parse(stdout.trim()) {
            Ok(Value::Object(o)) if o.len() == 1 && o.contains_key("failed") => {
                Outcome::Failed(o.get("failed").cloned().unwrap_or(Value::Null))
            }
            _ => Outcome::Stopped(stderr.trim().to_string()),
        },
        _ => Outcome::Stopped(stderr.trim().to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SRC: &str = "bench 1\n\
fn n() -> int { return 42 }\n\
fn pts() -> [vec2] { return [vec2(0.0, 1.0), vec2(2.0, 3.0)] }\n\
fn bad() -> int fails { fail(\"nope\") }\n\
fn loops() -> int { var i = 0\n while true { i += 1 }\n return i }\n\
fn idx() -> int { let xs: [int] = []\n return xs[3] }\n";

    #[test]
    fn a_value_function_gives_its_json() {
        assert_eq!(run_function("a.bench", SRC, "n"), Outcome::Value(Value::Number(42.0)));
        let Outcome::Value(v) = run_function("a.bench", SRC, "pts") else {
            panic!("not a value")
        };
        assert_eq!(wb_base::canonical(&v), "[[0,1],[2,3]]");
    }

    #[test]
    fn a_failure_a_budget_and_a_trap_are_stops_with_their_words() {
        assert_eq!(
            run_function("a.bench", SRC, "bad"),
            Outcome::Failed(Value::string("nope"))
        );
        let Outcome::Stopped(s) = run_function("a.bench", SRC, "loops") else {
            panic!("a loop must stop")
        };
        assert!(s.starts_with("trap "), "{s}");
        let Outcome::Stopped(t) = run_function("a.bench", SRC, "idx") else {
            panic!("an index trap must stop")
        };
        assert!(t.contains("trap"), "{t}");
    }

    #[test]
    fn an_unknown_function_is_a_stop_that_names_the_choices() {
        let Outcome::Stopped(s) = run_function("a.bench", SRC, "nothing") else {
            panic!("must stop")
        };
        assert!(s.contains("no function `nothing`"), "{s}");
    }
}
