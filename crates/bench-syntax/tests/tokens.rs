//! `parse` returns its tokens, comments included, for an editor's highlighter and a formatter.

use bench_syntax::lexer::{SourceToken, TokenKind};
use bench_syntax::parse;

fn kinds(src: &str) -> Vec<(TokenKind, &str)> {
    parse(src)
        .tokens
        .iter()
        .map(|t| (t.kind, &src[t.start..t.end]))
        .collect()
}

#[test]
fn tokens_come_in_source_order_with_comments_between() {
    let src = "bench 1\n// first\nlet x = 1.5 // trailing\n/// doc\nfn f() {}\n";
    let k = kinds(src);
    assert_eq!(k[0], (TokenKind::Keyword, "bench"));
    assert_eq!(k[1], (TokenKind::Int, "1"));
    assert_eq!(k[2], (TokenKind::Comment, "// first"));
    assert_eq!(k[3], (TokenKind::Keyword, "let"));
    assert_eq!(k[4], (TokenKind::Ident, "x"));
    assert_eq!(k[5], (TokenKind::Punct, "="));
    assert_eq!(k[6], (TokenKind::Float, "1.5"));
    assert_eq!(k[7], (TokenKind::Comment, "// trailing"));
    assert_eq!(k[8], (TokenKind::DocComment, "/// doc"));
    assert_eq!(k[9], (TokenKind::Keyword, "fn"));
    let starts: Vec<usize> = parse(src).tokens.iter().map(|t| t.start).collect();
    assert!(starts.windows(2).all(|w| w[0] < w[1]), "sorted, no overlaps");
}

#[test]
fn a_doc_comment_is_three_slashes_on_a_line_of_its_own() {
    let k = kinds("bench 1\nlet x = 1 /// not a doc\n//// four slashes\n/// a doc\n");
    assert!(k.contains(&(TokenKind::Comment, "/// not a doc")));
    assert!(k.contains(&(TokenKind::Comment, "//// four slashes")));
    assert!(k.contains(&(TokenKind::DocComment, "/// a doc")));
}

#[test]
fn strings_and_chars_are_single_tokens_and_slashes_inside_them_are_not_comments() {
    let k = kinds("bench 1\nlet s = \"a // b {1 + 1}\"\nlet c = 'x'\n");
    assert!(k.contains(&(TokenKind::Str, "\"a // b {1 + 1}\"")));
    assert!(k.contains(&(TokenKind::Char, "'x'")));
    assert!(!k.iter().any(|(kind, _)| *kind == TokenKind::Comment));
}

#[test]
fn comment_offsets_are_utf8_bytes_and_end_before_the_newline() {
    let src = "// h\u{e9}llo \u{1F600}\r\nlet a = 1\n";
    let t: Vec<SourceToken> = parse(src).tokens;
    assert_eq!(t[0].kind, TokenKind::Comment);
    assert_eq!(t[0].start, 0);
    assert_eq!(&src[t[0].start..t[0].end], "// h\u{e9}llo \u{1F600}\r");
}

#[test]
fn a_file_of_only_comments_and_an_empty_file_have_tokens_without_eof() {
    assert_eq!(kinds("// only\n"), vec![(TokenKind::Comment, "// only")]);
    assert!(kinds("").is_empty());
}

#[test]
fn tokens_are_there_even_when_the_file_has_findings() {
    let p = parse("bench 1\nlet = = // note\n");
    assert!(!p.ok());
    assert!(p.tokens.iter().any(|t| t.kind == TokenKind::Comment));
}
