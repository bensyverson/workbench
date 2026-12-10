//! The C engine as a child process: compile the emitted C, spawn it, and speak its pipe protocol
//! (`c/rt_main.c`): messages `[u32 type][u32 length][payload]`, little-endian.

use std::io::{Read, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::time::{Duration, Instant};

pub const PING: u32 = 1;
pub const CALL: u32 = 2;
pub const CALLBACK_REPLY: u32 = 3;
pub const QUIT: u32 = 4;
pub const DUMP: u32 = 5;
pub const ERROR: u32 = 9;
pub const PONG: u32 = 11;
pub const RESULT: u32 = 12;
pub const CALLBACK: u32 = 13;
pub const MEMORY: u32 = 14;

/// The compiler line the brief fixes, plus the optimization level and any extra defines.
pub fn compile(c_path: &Path, out: &Path, opt: &str, defines: &[&str]) -> Result<Duration, String> {
    let t = Instant::now();
    let mut cmd = Command::new("cc");
    cmd.args(["-std=c11", opt, "-ffp-contract=off"]);
    if let Ok(extra) = std::env::var("C_SPIKE_CC_EXTRA") {
        cmd.args(extra.split_whitespace()); // a flag after the fixed ones, to prove one of them matters
    }
    cmd.args(["-w"]); // the emitted C is held to the interpreter, not to the warning set
    for d in defines {
        cmd.arg(d);
    }
    cmd.arg("-o").arg(out).arg(c_path).arg("-lm");
    let o = cmd.output().map_err(|e| format!("cc: {e}"))?;
    let dt = t.elapsed();
    if !o.status.success() {
        return Err(format!("cc failed:\n{}", String::from_utf8_lossy(&o.stderr)));
    }
    Ok(dt)
}

pub struct Proc {
    child: Child,
    to: ChildStdin,
    from: ChildStdout,
}

impl Proc {
    pub fn spawn(exe: &Path) -> Result<Proc, String> {
        let mut child = Command::new(exe)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .map_err(|e| format!("spawn {}: {e}", exe.display()))?;
        let to = child.stdin.take().ok_or("no stdin")?;
        let from = child.stdout.take().ok_or("no stdout")?;
        Ok(Proc { child, to, from })
    }

    pub fn send(&mut self, ty: u32, payload: &[u8]) -> Result<(), String> {
        let mut m = Vec::with_capacity(8 + payload.len());
        m.extend_from_slice(&ty.to_le_bytes());
        m.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        m.extend_from_slice(payload);
        self.to.write_all(&m).map_err(|e| format!("write to child: {e}"))
    }

    pub fn recv(&mut self) -> Result<(u32, Vec<u8>), String> {
        let mut h = [0u8; 8];
        self.from
            .read_exact(&mut h)
            .map_err(|e| format!("the child's pipe closed: {e}"))?;
        let ty = u32::from_le_bytes([h[0], h[1], h[2], h[3]]);
        let n = u32::from_le_bytes([h[4], h[5], h[6], h[7]]) as usize;
        let mut p = vec![0u8; n];
        self.from
            .read_exact(&mut p)
            .map_err(|e| format!("the child's pipe closed: {e}"))?;
        Ok((ty, p))
    }

    /// Asks the child to stop and waits for it.
    pub fn quit(mut self) {
        let _ = self.send(QUIT, &[]);
        let _ = self.child.wait();
    }
}

/// Little-endian reads over a payload.
pub struct Reader<'a> {
    b: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    pub fn new(b: &'a [u8]) -> Reader<'a> {
        Reader { b, at: 0 }
    }
    pub fn u32(&mut self) -> u32 {
        let v = u32::from_le_bytes(self.b[self.at..self.at + 4].try_into().unwrap_or([0; 4]));
        self.at += 4;
        v
    }
    pub fn u64(&mut self) -> u64 {
        let v = u64::from_le_bytes(self.b[self.at..self.at + 8].try_into().unwrap_or([0; 8]));
        self.at += 8;
        v
    }
    pub fn bytes(&mut self, n: usize) -> &'a [u8] {
        let s = &self.b[self.at..self.at + n];
        self.at += n;
        s
    }
}
