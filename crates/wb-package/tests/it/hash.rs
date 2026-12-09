//! Hashes and the content key. (the retired JS package module's bytes are the golden, in golden.rs.)

use wb_base::sha256_sri;
use wb_package::{FileHashes, MANIFEST_PATH, content_key, hash_bytes};

fn map(list: &[(&str, &str)]) -> FileHashes {
    list.iter().map(|(p, h)| (p.to_string(), h.to_string())).collect()
}

#[test]
fn a_hash_is_the_subresource_integrity_spelling_of_sha256() {
    assert_eq!(hash_bytes(b""), "sha256-47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU=");
    assert_eq!(
        hash_bytes(b"abc"),
        "sha256-ungWv48Bz+pBQUDeXa4iI7ADYaOWF3qctBD/YfIAFa0="
    );
    assert_eq!(hash_bytes("é".as_bytes()), sha256_sri("é".as_bytes()));
}

#[test]
fn the_key_does_not_depend_on_the_order_the_map_was_written_in_but_on_everything_else() {
    let a = content_key(&map(&[("a.bench", "sha256-1"), ("b.bench", "sha256-2")]), "{}");
    assert_eq!(
        a,
        content_key(&map(&[("b.bench", "sha256-2"), ("a.bench", "sha256-1")]), "{}")
    );
    assert_ne!(
        a,
        content_key(&map(&[("a.bench", "sha256-1"), ("b.bench", "sha256-3")]), "{}")
    );
    assert_ne!(
        a,
        content_key(&map(&[("a.bench", "sha256-1"), ("c.bench", "sha256-2")]), "{}")
    );
    assert_ne!(
        a,
        content_key(&map(&[("a.bench", "sha256-1"), ("b.bench", "sha256-2")]), "{ }"),
        "the manifest's text counts byte for byte"
    );
}

#[test]
fn the_key_is_the_hash_of_sorted_path_hash_lines_then_the_manifest_s_line() {
    let files = map(&[("b", "H2"), ("a", "H1")]);
    let manifest = "{\"n\":1}";
    let text = format!("a\0H1\nb\0H2\n{MANIFEST_PATH}\0{}\n", hash_bytes(manifest.as_bytes()));
    assert_eq!(content_key(&files, manifest), hash_bytes(text.as_bytes()));
}
