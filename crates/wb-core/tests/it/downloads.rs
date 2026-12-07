//! Downloads are decided in the core: an outcome names its tag, a refused extension is answered with a store-only zip of the
//! one file (never a zip again), and the line beside the button says how it came out (leaf GUsoRN).

use wb_abi::Request;
use wb_abi::schema::{mime, save_outcome};
use wb_core::downloads::Downloads;
use wb_package::{ZipEntry, zip_stored};

fn download(r: &Request) -> (&str, u32, &[u8], u32) {
    match r {
        Request::Download { name, mime, bytes, tag } => (name, *mime, bytes, *tag),
        other => panic!("not a download: {other:?}"),
    }
}

#[test]
fn an_offer_carries_a_tag_the_outcome_names() {
    let mut d = Downloads::default();
    let a = d.offer("a.csv", mime::TEXT, b"x,y\n".to_vec());
    let b = d.offer("b.csv", mime::TEXT, b"1\n".to_vec());
    let (ta, tb) = (download(&a).3, download(&b).3);
    assert_ne!(ta, 0, "tag 0 is a download nobody waits on");
    assert_ne!(ta, tb);
    let done = d.answer(tb, save_outcome::SAVED, "");
    assert_eq!(done.line, "saved b.csv (2 bytes)");
    assert!(done.again.is_none());
    let done = d.answer(ta, save_outcome::DOWNLOADED, "");
    assert_eq!(done.line, "downloaded a.csv (4 bytes)");
}

#[test]
fn a_rejected_extension_is_answered_with_a_store_only_zip_of_the_one_file() {
    let mut d = Downloads::default();
    let first = d.offer("lens.zmx", mime::TEXT, b"VERS 1\n".to_vec());
    let done = d.answer(download(&first).3, save_outcome::REFUSED, "rejected_extension");
    let again = done.again.expect("offered again");
    let (name, kind, bytes, tag) = download(&again);
    assert_eq!(name, "lens.zmx.zip");
    assert_eq!(kind, mime::ZIP);
    assert_ne!(tag, download(&first).3, "the second offer has its own tag");
    let want = zip_stored(&[ZipEntry {
        name: "lens.zmx",
        bytes: b"VERS 1\n",
    }])
    .unwrap();
    assert_eq!(bytes, want.as_slice(), "the bytes are wb-package's zip");
    assert!(done.line.contains("lens.zmx.zip"), "{}", done.line);
    let done = d.answer(tag, save_outcome::SAVED, "");
    assert!(done.line.starts_with("saved lens.zmx.zip"), "{}", done.line);
    assert!(done.line.contains("zip"), "{}", done.line);
}

#[test]
fn a_refused_zip_is_not_wrapped_again_and_other_refusals_are_not_zipped() {
    let mut d = Downloads::default();
    let z = d.offer("a.zip", mime::ZIP, vec![0x50, 0x4b]);
    let done = d.answer(download(&z).3, save_outcome::REFUSED, "rejected_extension");
    assert!(done.again.is_none());
    assert!(done.line.starts_with("not saved"), "{}", done.line);
    assert!(done.line.contains("rejected_extension"), "{}", done.line);

    let t = d.offer("a.txt", mime::TEXT, b"hi".to_vec());
    let done = d.answer(download(&t).3, save_outcome::REFUSED, "declined");
    assert!(done.again.is_none(), "only rejected_extension is answered with a zip");
    assert_eq!(done.line, "not saved: declined");
}

#[test]
fn an_outcome_for_a_tag_nobody_asked_changes_nothing() {
    let mut d = Downloads::default();
    let done = d.answer(99, save_outcome::SAVED, "");
    assert!(done.again.is_none());
    assert!(done.line.is_empty());
}
