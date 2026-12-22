//! An event stream read whole (the HTML standard's `text/event-stream`): the data of each event that was finished.

/// The `data` of each event, its lines joined by a newline. An event the stream ended inside is none, nor is one whose
/// data is not UTF-8.
pub(crate) fn data(body: &[u8]) -> Vec<String> {
    let body = body.strip_prefix(b"\xef\xbb\xbf").unwrap_or(body);
    let mut events = Vec::new();
    let mut event: Vec<&[u8]> = Vec::new();
    let mut rest = body;
    while let Some(end) = rest.iter().position(|&b| b == b'\n' || b == b'\r') {
        let line = &rest[..end];
        let ending = if rest[end..].starts_with(b"\r\n") { 2 } else { 1 };
        rest = &rest[end + ending..];
        if line.is_empty() {
            let joined = event.join(&b'\n');
            event.clear();
            events.extend(String::from_utf8(joined).ok().filter(|d| !d.is_empty()));
        } else if let Some(value) = line.strip_prefix(b"data") {
            // `data` alone is an empty line of data; `datax:` is another field
            if let Some(value) = value.strip_prefix(b":") {
                event.push(value.strip_prefix(b" ").unwrap_or(value));
            } else if value.is_empty() {
                event.push(value);
            }
        }
    }
    events
}
