//! Host functions: signatures a host adds to the core file, whose calls the host answers (the in-page agent's `wb` verbs).

use bench_check::{MemorySources, check_with_core};
use bench_eval::{Budget, HostCalls, Outcome, Program, Val};
use std::cell::Cell;
use std::rc::Rc;

/// Answers `shout(s)` with the text in capitals and counts the calls it was asked.
struct Shouter {
    calls: Cell<usize>,
}

impl HostCalls for Shouter {
    fn handles(&self, name: &str) -> bool {
        name == "shout"
    }
    fn call(&self, _name: &str, args: &[Val]) -> Val {
        self.calls.set(self.calls.get() + 1);
        match args.first() {
            Some(Val::Str(s)) => Val::Str(Rc::new(s.to_uppercase())),
            _ => Val::Unit,
        }
    }
}

const DECLS: &str = "fn shout(s: String) -> String {}\n";
const SOURCE: &str = "bench 1
pub fn main() -> String {
  let a = shout(\"a\")
  return a + shout(\"b\") + \"!\"
}
";

fn answer(o: Result<Outcome, bench_eval::RunError>) -> String {
    match o {
        Ok(Outcome::Value(Val::Str(ref s))) => (**s).clone(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_host_function_is_checked_and_answered_by_the_host() {
    let ck = check_with_core("main.bench", SOURCE, &MemorySources::new(), DECLS);
    assert!(ck.ok(), "{:?}", ck.diagnostics);
    let host = Rc::new(Shouter { calls: Cell::new(0) });
    let mut p = Program::new(&ck, Budget::default()).expect("builds");
    p.set_host(host.clone());
    assert_eq!(answer(p.call("main", vec![])), "AB!");
    assert_eq!(host.calls.get(), 2);
}

#[test]
fn without_the_declaration_the_call_is_a_finding() {
    let ck = bench_check::check_source(SOURCE);
    assert!(!ck.ok());
}

#[test]
fn a_host_function_is_type_checked_like_any_call() {
    let bad = "bench 1\npub fn main() -> String { return shout(1) }\n";
    let ck = check_with_core("main.bench", bad, &MemorySources::new(), DECLS);
    assert!(!ck.ok());
}

// ---- the host package's localMs and localDay (bench/HOST.md `[host.date]`) ----

fn day_of(epoch_ms: i64, offset_minutes: i64) -> (i64, i64) {
    let src = format!(
        "bench 1\nuse host {{ WallTime, localMs, localDay }}\n\
         pub fn ms() -> i64 {{ return localMs(WallTime(epochMs: {epoch_ms}, offsetMinutes: {offset_minutes})) }}\n\
         pub fn day() -> i64 {{ return localDay(WallTime(epochMs: {epoch_ms}, offsetMinutes: {offset_minutes})) }}\n"
    );
    let ck = bench_check::check_source(&src);
    assert!(ck.ok(), "{:?}", ck.diagnostics);
    let mut p = Program::new(&ck, Budget::default()).expect("builds");
    let mut num = |f: &str| match p.call(f, vec![]) {
        Ok(Outcome::Value(v)) => v.as_int(),
        other => panic!("{other:?}"),
    };
    (num("ms"), num("day"))
}

#[test]
fn local_ms_adds_the_zone_and_local_day_floors_at_local_midnight() {
    // 2026-01-01T12:00:00Z is day 20454
    assert_eq!(day_of(1_767_268_800_000, 0), (1_767_268_800_000, 20_454));
    // thirteen hours east is already the 2nd; five behind is still the 1st
    assert_eq!(day_of(1_767_268_800_000, 13 * 60).1, 20_455);
    assert_eq!(
        day_of(1_767_268_800_000, -5 * 60),
        (1_767_268_800_000 - 18_000_000, 20_454)
    );
    // the last millisecond of a day and the first of the next
    assert_eq!(day_of(86_400_000 - 1, 0).1, 0);
    assert_eq!(day_of(86_400_000, 0).1, 1);
    // before 1970 the day floors toward the past
    assert_eq!(day_of(-1, 0).1, -1);
    assert_eq!(day_of(-86_400_000, 0).1, -1);
    assert_eq!(day_of(-86_400_001, 0).1, -2);
}
