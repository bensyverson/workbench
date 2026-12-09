//! The writer is held to what the format says, read back by walking the bytes by offset.
//! (the retired JS zip module's bytes are the golden, in golden.rs.)

use wb_package::{ZipEntry, ZipError, crc32, zip_stored};

fn u16at(b: &[u8], at: usize) -> usize {
    u16::from_le_bytes([b[at], b[at + 1]]) as usize
}
fn u32at(b: &[u8], at: usize) -> usize {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]) as usize
}

fn zip(list: &[(&str, &[u8])]) -> Result<Vec<u8>, ZipError> {
    let entries: Vec<ZipEntry<'_>> = list.iter().map(|(n, b)| ZipEntry { name: n, bytes: b }).collect();
    zip_stored(&entries)
}

#[test]
fn crc32_is_the_zip_crc() {
    assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
    assert_eq!(crc32(b""), 0);
}

#[test]
fn an_entry_is_stored_as_is_behind_a_local_header() {
    let z = zip(&[("é.txt", b"hello")]).unwrap();
    assert_eq!(u32at(&z, 0), 0x0403_4b50);
    assert_eq!([u16at(&z, 6), u16at(&z, 8)], [0x0800, 0], "UTF-8 name flag, stored");
    assert_eq!([u16at(&z, 10), u16at(&z, 12)], [0, 0x0021], "1980-01-01");
    assert_eq!(u32at(&z, 14), crc32(b"hello") as usize);
    assert_eq!([u32at(&z, 18), u32at(&z, 22)], [5, 5]);
    let n = u16at(&z, 26);
    assert_eq!(&z[30..30 + n], "é.txt".as_bytes());
    assert_eq!(&z[30 + n..35 + n], b"hello");
    // The end record closes the file and points at the directory.
    let end = z.len() - 22;
    assert_eq!(u32at(&z, end), 0x0605_4b50);
    assert_eq!([u16at(&z, end + 8), u16at(&z, end + 10)], [1, 1]);
    assert_eq!(u32at(&z, end + 16) + u32at(&z, end + 12), end);
}

#[test]
fn no_entries_make_the_end_record_alone() {
    let z = zip(&[]).unwrap();
    assert_eq!(z.len(), 22);
    assert_eq!(u32at(&z, 0), 0x0605_4b50);
}

#[test]
fn names_that_are_not_plain_relative_paths_are_refused() {
    for name in ["", "/etc/x", "../x", "a/../x", "a//x", "a/", "./x", "a\\x", "a\0b"] {
        assert_eq!(
            zip(&[(name, b"x")]),
            Err(ZipError::BadName(name.to_string())),
            "{name:?}"
        );
    }
    // Dots inside a name are the name's, and ordinary nested paths pass.
    assert!(zip(&[("..a/b..", b"x"), ("c/d/e.bench", b"y")]).is_ok());
}

#[test]
fn a_name_given_twice_is_refused() {
    assert_eq!(
        zip(&[("a", b"x"), ("a", b"y")]),
        Err(ZipError::DuplicateName("a".into()))
    );
}

#[test]
fn what_a_plain_zip_cannot_count_is_refused() {
    let long = "n".repeat(65536);
    assert_eq!(zip(&[(&long, b"")]), Err(ZipError::NameTooLong(65536)));
    let ok = "n".repeat(65535);
    assert!(zip(&[(&ok, b"")]).is_ok(), "the largest name that is itself");
    let names: Vec<String> = (0..65535).map(|i| format!("f{i}")).collect();
    let entries: Vec<ZipEntry<'_>> = names.iter().map(|n| ZipEntry { name: n, bytes: b"" }).collect();
    assert_eq!(zip_stored(&entries), Err(ZipError::TooManyEntries(65535)));
    assert!(
        zip_stored(&entries[..65534]).is_ok(),
        "the largest count that is itself"
    );
}
