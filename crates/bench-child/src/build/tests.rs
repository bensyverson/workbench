use super::private;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt, symlink};
use std::path::PathBuf;

/// A fresh scratch folder for one test, removed on drop.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!("wb-private-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
        Scratch(dir)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn refusal(dir: &std::path::Path) -> String {
    match private(dir) {
        Ok(()) => panic!("`{}` was accepted", dir.display()),
        Err(f) => f.why(),
    }
}

#[test]
fn a_private_folder_of_ours_is_made_and_reused() {
    let s = Scratch::new("ok");
    let dir = s.0.join("wb-c");
    private(&dir).ok().expect("made");
    assert_eq!(std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777, 0o700);
    private(&dir).ok().expect("reused");
}

#[test]
fn a_folder_writable_by_others_is_refused() {
    let s = Scratch::new("mode");
    let dir = s.0.join("wb-c");
    std::fs::create_dir(&dir).unwrap();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o770)).unwrap();
    assert!(refusal(&dir).contains("writable by others"));
}

#[test]
fn a_symlink_to_a_folder_of_ours_is_refused() {
    let s = Scratch::new("link");
    let real = s.0.join("real");
    std::fs::DirBuilder::new().mode(0o700).create(&real).unwrap();
    let dir = s.0.join("wb-c");
    symlink(&real, &dir).unwrap();
    assert!(refusal(&dir).contains("no folder"));
}

#[test]
fn a_planted_file_is_refused() {
    let s = Scratch::new("file");
    let dir = s.0.join("wb-c");
    std::fs::write(&dir, b"x").unwrap();
    assert!(refusal(&dir).contains("no folder"));
}

#[test]
fn a_folder_owned_by_someone_else_is_refused_though_its_mode_is_safe() {
    // `/` is root's, mode 0755: nothing in its mode is wrong, only its owner
    let root = std::path::Path::new("/");
    assert_eq!(std::fs::metadata(root).unwrap().permissions().mode() & 0o022, 0);
    let why = refusal(root);
    assert!(why.contains("not owned by you"), "{why}");
}
