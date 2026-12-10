//! What a `.file` Control accepts (bench/HOST.md `[host.file-control]`): its `accept` list holds media types
//! (`text/plain`), `<type>/*` and extensions (`.csv`); an empty list takes any file. One rule, the browser picker's,
//! for the page's picker and drop and for `wb run`'s `pick` and `drop`.

/// Whether a file called `name`, of media type `media` (`""` when unknown), is one `accept` takes.
pub fn accepts(accept: &[String], name: &str, media: &str) -> bool {
    if accept.is_empty() {
        return true;
    }
    let name = name.to_ascii_lowercase();
    let media = media.to_ascii_lowercase();
    let named = media_of(&name);
    accept.iter().any(|a| {
        let a = a.trim().to_ascii_lowercase();
        if let Some(ext) = a.strip_prefix('.') {
            name.ends_with(&format!(".{ext}"))
        } else if let Some(kind) = a.strip_suffix("/*") {
            [media.as_str(), named]
                .iter()
                .any(|m| m.strip_prefix(kind).is_some_and(|rest| rest.starts_with('/')))
        } else {
            !a.is_empty() && (media == a || named == a)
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

/// The media type a file has: what the place reports, else what the extension names (a browser reports `""` for a type
/// it does not know).
pub fn media_for(name: &str, reported: &str) -> String {
    if reported.is_empty() {
        media_of(name).to_string()
    } else {
        reported.to_string()
    }
}

/// Why the files `(name, reported media)` may not be played into the Control `control`, or `None` when they all may. The
/// files of one pick or drop are taken or refused together.
pub fn refusal(control: &str, accept: &[String], multiple: bool, files: &[(&str, &str)]) -> Option<String> {
    if files.len() > 1 && !multiple {
        return Some(format!(
            "`{control}` takes one file at a time, and {} were given",
            files.len()
        ));
    }
    files
        .iter()
        .find(|(name, media)| !accepts(accept, name, &media_for(name, media)))
        .map(|(name, _)| {
            format!(
                "`{name}` is not a file `{control}` takes: it accepts {}",
                describe(accept)
            )
        })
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
    fn an_extension_matches_the_end_of_the_name_case_insensitively() {
        let a = list(&[".CSV"]);
        assert!(accepts(&a, "Data.csv", ""));
        assert!(accepts(&a, "data.CSV", "anything"));
        assert!(!accepts(&a, "data.csv.txt", ""));
        assert!(
            accepts(&a, ".csv", ""),
            "the browser's picker takes a name that is only the extension"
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
        assert!(
            !accepts(&a, "a.bin", ""),
            "a type neither reported nor named matches nothing"
        );
        assert!(accepts(&a, "a.png", ""), "the extension names a type");
    }

    #[test]
    fn the_extension_names_a_media_type() {
        assert_eq!(media_of("a.PNG"), "image/png");
        assert_eq!(media_of("a.ch8"), "");
        assert_eq!(media_of("noext"), "");
    }

    #[test]
    fn a_media_type_takes_a_file_its_extension_names_whatever_the_place_reports() {
        // Windows with Excel reports a `.csv` as Excel's type; the picker still offers it
        let excel = "application/vnd.ms-excel";
        assert!(accepts(&list(&["text/csv"]), "a.csv", excel));
        assert!(accepts(&list(&["text/*"]), "a.csv", excel));
        assert!(
            accepts(&list(&[excel]), "a.csv", excel),
            "the reported type still counts"
        );
        assert!(!accepts(&list(&["text/csv"]), "a.xls", excel));
        assert!(!accepts(&list(&["image/*"]), "a.csv", excel));
    }

    #[test]
    fn a_files_media_is_what_the_place_reports_else_what_its_extension_names() {
        assert_eq!(
            media_for("a.csv", "application/vnd.ms-excel"),
            "application/vnd.ms-excel"
        );
        assert_eq!(media_for("a.csv", ""), "text/csv");
        assert_eq!(media_for("a.ch8", ""), "");
    }

    #[test]
    fn a_pick_is_refused_whole_when_one_file_is_not_taken() {
        let a = list(&[".csv"]);
        let two = [("a.csv", ""), ("b.csv", "")];
        assert_eq!(refusal("data", &a, true, &two), None);
        assert_eq!(
            refusal("data", &a, false, &two).unwrap(),
            "`data` takes one file at a time, and 2 were given"
        );
        assert_eq!(
            refusal("data", &a, true, &[("a.csv", ""), ("p.png", "image/png")]).unwrap(),
            "`p.png` is not a file `data` takes: it accepts .csv"
        );
    }

    #[test]
    fn the_list_is_described_for_a_message() {
        assert_eq!(describe(&list(&[".txt", "image/*"])), ".txt, image/*");
        assert_eq!(describe(&[]), "any file");
    }
}
