//! What `curl` dumps of a response's headers: each block it was sent, the interim ones and a proxy's among them, then
//! any trailers after a blank line.

/// The status and headers of the last block that starts `HTTP/` and is no 1xx.
pub(crate) fn parse(dump: &[u8]) -> Option<(u16, Vec<(String, String)>)> {
    let mut last = None;
    let mut block: Option<(u16, Vec<(String, String)>)> = None;
    for line in dump.split(|&b| b == b'\n') {
        let line = String::from_utf8_lossy(line.strip_suffix(b"\r").unwrap_or(line));
        if line.is_empty() {
            last = block.take().filter(|(status, _)| *status >= 200).or(last);
        } else if let Some(rest) = line.strip_prefix("HTTP/").filter(|_| block.is_none()) {
            let status = rest.split_whitespace().nth(1)?.parse().ok()?;
            block = (100..=599).contains(&status).then(|| (status, Vec::new()));
        } else if let (Some((_, headers)), Some((name, value))) = (block.as_mut(), line.split_once(':')) {
            headers.push((name.to_string(), value.trim().to_string()));
        }
    }
    block.filter(|(status, _)| *status >= 200).or(last)
}
