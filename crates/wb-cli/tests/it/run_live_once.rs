//! A live server has `wb run` open the page twice, once before its listing is known and once with it. A file the command
//! line names is read once for both: a pipe (`--policy <(...)`) holds its text once.

use crate::run_live_tools::{ALLOW, DESK, child, dir, live, settings};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Runs `wb run` live with `flag` naming a pipe that is written `text` once, and waits for it to end well.
fn run_with_pipe(name: &str, flag: &str, text: &'static str) {
    let d = dir(name);
    d.put("s.json", &settings("", &[child("desk", &[], &[])]));
    let fifo = d.0.join("file.pipe");
    assert!(Command::new("mkfifo").arg(&fifo).status().expect("mkfifo").success());
    std::thread::spawn(move || std::fs::write(fifo, text));
    let mut run = Command::new(env!("CARGO_BIN_EXE_wb"))
        .args(live(DESK, &[flag, "file.pipe"]))
        .current_dir(&d.0)
        .env("XDG_CONFIG_HOME", d.0.join("config"))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("wb");
    let started = Instant::now();
    while run.try_wait().expect("wait").is_none() {
        if started.elapsed() > Duration::from_secs(20) {
            let _ = run.kill();
            panic!("`wb run` waits for the pipe of `{flag}` a second time");
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(run.wait().expect("wait").success(), "{flag}");
}

#[test]
fn a_policy_from_a_pipe_is_read_once() {
    run_with_pipe("policy-pipe", "--policy", ALLOW);
}

#[test]
fn responses_from_a_pipe_are_read_once() {
    run_with_pipe("responses-pipe", "--responses", "[]");
}
