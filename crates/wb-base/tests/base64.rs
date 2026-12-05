use wb_base::base64::{decode, encode};

#[test]
fn encodes_padded_standard_base64() {
    assert_eq!(encode(b""), "");
    assert_eq!(encode(b"f"), "Zg==");
    assert_eq!(encode(b"fo"), "Zm8=");
    assert_eq!(encode(b"foo"), "Zm9v");
    assert_eq!(encode(&[0xfb, 0xff, 0xfe]), "+//+");
}

#[test]
fn matches_the_rfc_4648_vectors() {
    for (i, o) in [
        ("", ""),
        ("f", "Zg=="),
        ("fo", "Zm8="),
        ("foo", "Zm9v"),
        ("foob", "Zm9vYg=="),
        ("fooba", "Zm9vYmE="),
        ("foobar", "Zm9vYmFy"),
    ] {
        assert_eq!(encode(i.as_bytes()), o);
        assert_eq!(decode(o), Some(i.as_bytes().to_vec()));
    }
    assert_eq!(encode(&[0xff, 0xfe, 0xfd, 0x00]), "//79AA==");
}

#[test]
fn decodes_what_it_encodes() {
    for n in 0..40usize {
        let bytes: Vec<u8> = (0..n).map(|i| (i * 37 + 11) as u8).collect();
        assert_eq!(decode(&encode(&bytes)), Some(bytes));
    }
}

#[test]
fn decodes_as_atob_does() {
    assert_eq!(decode("Zg"), Some(b"f".to_vec()), "padding may be left off");
    assert_eq!(decode("Zm 9v\n"), Some(b"foo".to_vec()), "ASCII whitespace is skipped");
    assert_eq!(decode("Zg=="), Some(b"f".to_vec()));
}

#[test]
fn refuses_what_is_not_base64() {
    for bad in ["Z", "Zg=", "Zg===", "Zm9v!", "Zg=g", "Z=g=", "-_-_", "é"] {
        assert_eq!(decode(bad), None, "{bad:?}");
    }
}
