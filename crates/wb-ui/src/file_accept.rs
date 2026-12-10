//! What a `.file` Control accepts (bench/HOST.md `[host.file-control]`): its `accept` list holds media types
//! (`text/plain`), `<type>/*` and extensions (`.csv`); an empty list takes any file. One rule for the picker's filter,
//! a drop, and `wb run`'s `pick`.

/// Whether a file called `name`, of media type `media` (`""` when unknown), is one `accept` takes.
pub fn accepts(accept: &[String], name: &str, media: &str) -> bool {
    if accept.is_empty() {
        return true;
    }
    let name = name.to_ascii_lowercase();
    let media = media.to_ascii_lowercase();
    accept.iter().any(|a| {
        let a = a.trim().to_ascii_lowercase();
        if let Some(ext) = a.strip_prefix('.') {
            name.len() > ext.len() + 1 && name.ends_with(&format!(".{ext}"))
        } else if let Some(kind) = a.strip_suffix("/*") {
            media.strip_prefix(kind).is_some_and(|rest| rest.starts_with('/'))
        } else {
            !media.is_empty() && media == a
        }
    })
}

/// The media type a file's extension names, `""` when it names none this table knows.
pub fn media_of(name: &str) -> &'static str {
    let ext = name.rsplit_once('.').map_or("", |(_, e)| e).to_ascii_lowercase();
    match ext.as_str() {
        "txt" => "text/plain",
        "csv" => "text/csv",
        "json" => "application/json",
        "html" | "htm" => "text/html",
        "md" => "text/markdown",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "wav" => "audio/wav",
        "mp3" => "audio/mpeg",
        "mid" | "midi" => "audio/midi",
        "pdf" => "application/pdf",
        _ => "",
    }
}

/// The accept list as the person reads it: `.txt, image/*`, or `any file`.
pub fn describe(accept: &[String]) -> String {
    if accept.is_empty() {
        "any file".to_string()
    } else {
        accept.join(", ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn an_empty_list_takes_any_file() {
        assert!(accepts(&[], "x", ""));
    }

    #[test]
    fn an_extension_matches_the_name_case_insensitively_and_needs_a_stem() {
        let a = list(&[".CSV"]);
        assert!(accepts(&a, "Data.csv", ""));
        assert!(accepts(&a, "data.CSV", "anything"));
        assert!(!accepts(&a, "data.csv.txt", ""));
        assert!(
            !accepts(&a, ".csv", ""),
            "a name that is only the extension has no stem"
        );
        assert!(!accepts(&a, "csv", ""));
    }

    #[test]
    fn a_media_type_matches_exactly_and_a_wildcard_matches_its_type() {
        let a = list(&["image/*", "text/plain"]);
        assert!(accepts(&a, "a.bin", "image/png"));
        assert!(accepts(&a, "a.bin", "text/plain"));
        assert!(!accepts(&a, "a.bin", "text/csv"));
        assert!(!accepts(&a, "a.bin", "imagex/png"));
        assert!(!accepts(&a, "a.png", ""), "an unknown media matches no type");
    }

    #[test]
    fn the_extension_names_a_media_type() {
        assert_eq!(media_of("a.PNG"), "image/png");
        assert_eq!(media_of("a.ch8"), "");
        assert_eq!(media_of("noext"), "");
    }

    #[test]
    fn the_list_is_described_for_a_message() {
        assert_eq!(describe(&list(&[".txt", "image/*"])), ".txt, image/*");
        assert_eq!(describe(&[]), "any file");
    }
}
