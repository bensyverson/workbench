//! Review probes for the `Ask` slice (RlpcJ2): the `.json` rule on hostile replies.

use std::time::Instant;
use wb_host::ask::json_reply;

#[test]
fn hostile_replies_come_back_as_slices_and_quickly() {
    let deep = 100_000;
    for reply in [
        "[".repeat(deep) + &"]".repeat(deep),
        "x ".to_string() + &"{\"a\":".repeat(deep),
        format!("{{\"a\":\"{}\"}}", "é☃".repeat(200_000)),
        format!("é{{\"a\":\"}}{}\"}}é", "```".repeat(100_000)),
        "}]é[{".to_string(),
        "```".to_string(),
        "``````".to_string(),
        "```é\n{}\n```".to_string(),
        "é".repeat(500_000) + "[1,",
    ] {
        let at = Instant::now();
        let got = json_reply(&reply);
        assert!(reply.contains(got));
        assert!(
            at.elapsed().as_secs() < 2,
            "{:?} for {} bytes",
            at.elapsed(),
            reply.len()
        );
    }
}
