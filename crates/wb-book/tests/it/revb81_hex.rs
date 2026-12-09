use wb_book::names::parse_number;

#[test]
fn hex_agrees_with_the_lexer() {
    for (t, v) in [
        ("0x10", 16.0),
        ("0XfF", 255.0),
        ("-0x1", -1.0),
        ("0x0", 0.0),
        ("0x1e5", 485.0),
    ] {
        assert_eq!(parse_number(t), Some(v), "{t}");
    }
    for bad in [
        "0x", "-0x", "0xg", "0x1.5", "0x-1", "+0x1", "0b1", "0o7", "0x_1", "0x1_0", " 0x1", "0x1 ", "--0x1", "0xé",
    ] {
        assert_eq!(parse_number(bad), None, "{bad:?}");
    }
}

#[test]
fn hex_past_128_bits_is_a_number_to_the_lexer() {
    // the lexer's js_number folds a long hex literal into an f64; Number("0x" + 40 digits) is finite in JS
    let t = format!("0x{}", "f".repeat(40));
    assert!(parse_number(&t).is_some());
}
