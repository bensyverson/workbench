//! What every child of this crate is started and ended by: the program's lookup, the environment it is given, the wait.

use std::ffi::{OsStr, OsString};
use std::path::PathBuf;
use std::process::{Child, ExitStatus};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// The variables a child that reaches the network is given, beside those of its own list.
pub(crate) const PROXY_AND_CERTIFICATES: [&str; 9] = [
    "https_proxy",
    "HTTPS_PROXY",
    "all_proxy",
    "ALL_PROXY",
    "no_proxy",
    "NO_PROXY",
    "SSL_CERT_FILE",
    "SSL_CERT_DIR",
    "CURL_CA_BUNDLE",
];

/// The variables of `vars` that `passed` or [`PROXY_AND_CERTIFICATES`] names and `withheld` does not.
pub(crate) fn environment(
    vars: impl IntoIterator<Item = (OsString, OsString)>,
    passed: &[&str],
    withheld: &[String],
) -> Vec<(OsString, OsString)> {
    let named = |n: &str| passed.contains(&n) || PROXY_AND_CERTIFICATES.contains(&n);
    vars.into_iter()
        .filter(|(name, _)| {
            name.to_str()
                .is_some_and(|n| named(n) && !withheld.iter().any(|w| w == n))
        })
        .collect()
}

/// The `name` of the first absolute entry of `path` that has one. A relative or an empty entry names the folder `wb`
/// runs in, whose files are not the person's.
pub(crate) fn find(name: &str, path: &OsStr) -> Option<PathBuf> {
    let runs = |file: &PathBuf| {
        let Ok(meta) = std::fs::metadata(file) else {
            return false;
        };
        #[cfg(unix)]
        if std::os::unix::fs::PermissionsExt::mode(&meta.permissions()) & 0o111 == 0 {
            return false;
        }
        meta.is_file()
    };
    std::env::split_paths(path)
        .filter(|folder| folder.is_absolute())
        .map(|folder| folder.join(format!("{name}{}", std::env::consts::EXE_SUFFIX)))
        .find(runs)
}

/// Waits for `child`, ending it at `deadline` or when `over` is set. `None`: it was ended here.
pub(crate) fn wait(child: &mut Child, deadline: Instant, over: &AtomicBool) -> Option<ExitStatus> {
    let mut pause = Duration::from_micros(200);
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Some(status),
            Ok(None) if !over.load(Ordering::Relaxed) && Instant::now() < deadline => {
                std::thread::sleep(pause);
                pause = (pause * 2).min(Duration::from_millis(10));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}
