use super::{Cache, PAGE};

fn page(of: u8) -> Vec<u8> {
    vec![of; PAGE as usize]
}

#[test]
fn what_only_this_end_writes_is_read_here_and_follows_the_writes() {
    let mut c = Cache::default();
    c.host_only(100, 8);
    assert_eq!(c.own(100, 8), Some(&[0; 8][..]), "a chunk just made is zeros");
    // a write that starts before the range and ends inside it
    c.written(98, &[1, 2, 3, 4]);
    assert_eq!(c.own(100, 3), Some(&[3, 4, 0][..]));
    assert_eq!(c.own(99, 2), None, "not wholly inside");
    assert_eq!(c.own(104, 8), None);
}

#[test]
fn a_write_changes_the_pages_it_meets_and_drops_a_page_too_short_for_it() {
    let mut c = Cache::default();
    c.insert(0, page(0));
    c.insert(1, vec![0; 4]);
    c.written(PAGE - 2, &[7; 4]);
    assert_eq!(c.bytes(PAGE - 2, 4), Some(vec![7; 4]), "across two pages");
    c.written(PAGE + 8, &[1]);
    assert_eq!(c.bytes(PAGE, 1), None, "the short page is gone");
    assert_eq!(c.missing(0, 1), Some((1, 1)));
}

#[test]
fn counts_added_in_the_child_forget_their_pages_only() {
    let mut c = Cache::default();
    (0..3).for_each(|p| c.insert(p, page(0)));
    c.forget_at(2 * PAGE - 2, 4);
    assert_eq!(c.missing(0, 2), Some((1, 2)));
    assert!(c.bytes(0, 4).is_some());
}

#[test]
fn a_call_asks_for_the_pages_read_after_the_last_call_of_its_hook() {
    let mut c = Cache::default();
    assert_eq!(c.call(2), Vec::<u32>::new());
    c.touch(5, 6);
    c.touch(5, 5);
    assert_eq!(c.call(3), Vec::<u32>::new(), "the first call of hook 3");
    c.touch(9, 9);
    assert_eq!(c.call(2), vec![5, 6]);
    assert_eq!(c.call(3), vec![9]);
}
