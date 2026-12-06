use wb_base::OrderedMap;
use wb_package::{BUNDLE_FORMAT, Files, read_bundle, write_bundle};

fn files(list: &[(&str, &[u8])]) -> Files {
    list.iter()
        .map(|(p, b)| (p.to_string(), b.to_vec()))
        .collect::<OrderedMap<_, _>>()
}

fn codes(text: &str) -> Vec<&'static str> {
    match read_bundle(text) {
        Ok(_) => panic!("accepted {text}"),
        Err(d) => d.iter().map(|d| d.code).collect(),
    }
}

#[test]
fn write_then_read_returns_the_same_map() {
    let f = files(&[
        ("b.bench", b"pub fn f() {}\n"),
        ("a/c.bench", "é\n".as_bytes()),
        ("wb-package.json", b"{}"),
        ("logo.png", &[0x89, 0xff, 0x00]),
    ]);
    let back = read_bundle(&write_bundle(&f)).unwrap();
    assert_eq!(back.len(), 4);
    for (p, b) in f.iter() {
        assert_eq!(back.get(p.as_str()), Some(b), "{p}");
    }
}

#[test]
fn the_text_is_deterministic_format_first_paths_sorted() {
    let a = write_bundle(&files(&[("b.bench", b"1"), ("a.bench", b"2")]));
    assert_eq!(a, write_bundle(&files(&[("a.bench", b"2"), ("b.bench", b"1")])));
    assert_eq!(
        a,
        "{\n  \"format\": \"wb-bundle\",\n  \"files\": {\n    \"a.bench\": \"2\",\n    \"b.bench\": \"1\"\n  }\n}\n"
    );
    assert_eq!(
        write_bundle(&files(&[])),
        "{\n  \"format\": \"wb-bundle\",\n  \"files\": {}\n}\n"
    );
}

#[test]
fn a_file_that_is_not_utf8_is_written_as_base64() {
    let text = write_bundle(&files(&[("x.bin", &[0xff, 0xfe])]));
    assert!(text.contains("\"base64\": \"//4=\""), "{text}");
}

#[test]
fn a_malformed_bundle_is_k010_with_a_fix() {
    for t in [
        "",
        "{",
        "[]",
        "{\"files\":{}}",
        "{\"format\":\"other\",\"files\":{}}",
        "{\"format\":\"wb-bundle\"}",
        "{\"format\":\"wb-bundle\",\"files\":[]}",
        "{\"format\":\"wb-bundle\",\"files\":{\"a.bench\":3}}",
        "{\"format\":\"wb-bundle\",\"files\":{},\"extra\":1}",
        "{\"format\":\"wb-bundle\",\"files\":{\"a\":{\"base64\":\"Zg==\",\"x\":1}}}",
        "{\"format\":\"wb-bundle\",\"files\":{\"a\":{\"base64\":3}}}",
        "{\"format\":\"wb-bundle\",\"files\":{\"a\":{\"base64\":\"!\"}}}",
        "{\"format\":\"wb-bundle\",\"files\":{\"a\":\"x\",\"a\":\"y\"}}",
    ] {
        let d = read_bundle(t).err().unwrap_or_else(|| panic!("accepted {t}"));
        assert_eq!(d.iter().map(|d| d.code).collect::<Vec<_>>(), ["K010"], "{t}");
        assert!(!d[0].fix.is_empty());
    }
}

#[test]
fn a_bundle_path_that_is_not_a_package_path_is_refused() {
    for p in ["/a.bench", "../a.bench", "a//b", "a\\\\b"] {
        let t = format!("{{\"format\":\"{BUNDLE_FORMAT}\",\"files\":{{\"{p}\":\"\"}}}}");
        assert_eq!(codes(&t), ["K010"], "{p}");
    }
}

#[test]
fn a_byte_order_mark_and_every_escape_survive() {
    let f = files(&[("q.txt", "\u{feff}a\"b\\c\n\t\u{1}\u{7f}/\u{2028}é\u{1f600}".as_bytes())]);
    let back = read_bundle(&write_bundle(&f)).unwrap();
    assert_eq!(back.get("q.txt"), f.get("q.txt"));
}

#[test]
fn a_dotfile_in_a_bundle_is_kept_for_the_checker_to_drop() {
    let t = "{\"format\":\"wb-bundle\",\"files\":{\".DS_Store\":\"x\"}}";
    assert!(read_bundle(t).unwrap().get(".DS_Store").is_some());
}
