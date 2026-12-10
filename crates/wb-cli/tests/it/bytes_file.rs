//! `file <c>: Bytes = "<path>"` (`[file.bytes]`): the file's raw bytes, whatever they are, give the
//! same value headless (`wb bench run`, on every engine) and through the page core's run path
//! (`wb_core::run`, the function the page's runs call, over sources that hold the same bytes).

use std::path::PathBuf;
use std::process::{Command, Output};
use wb_base::Value;
use wb_core::result::Outcome;

const WB: &str = env!("CARGO_BIN_EXE_wb");

const PROGRAM: &str = "bench 1\nfile blob: Bytes = \"data/blob.bin\"\n\
fn all() -> Bytes { return blob }\n\
fn sums() -> (int, u32, int) { return (blob.count, blob.u32le(0), int(blob[blob.count - 1])) }\n";

/// A fresh folder with `m.bench` and the file `data/blob.bin`; the path of `m.bench`.
fn folder(name: &str, blob: &[u8]) -> String {
    let dir: PathBuf = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("wb-bytes-file-tests")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("data")).expect("mkdir");
    std::fs::write(dir.join("m.bench"), PROGRAM).expect("write");
    std::fs::write(dir.join("data/blob.bin"), blob).expect("write");
    dir.join("m.bench").to_string_lossy().into_owned()
}

fn wb(args: &[&str]) -> Output {
    Command::new(WB).args(args).output().expect("run wb")
}

fn headless(m: &str, function: &str, engine: &str) -> String {
    let o = wb(&["bench", "run", m, function, "--engine", engine]);
    assert!(
        o.status.success(),
        "{engine} {function}: {}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
    String::from_utf8(o.stdout).expect("UTF-8").trim().to_string()
}

/// What the page's run path gives for `function` over sources holding the same file.
fn in_the_page(blob: &[u8], function: &str) -> String {
    let sources = bench_check::MemorySources::new().with_data_file("data/blob.bin", blob);
    match wb_core::run::run_function_in("m.bench", PROGRAM, function, &sources, None) {
        Outcome::Value(v) => wb_base::canonical(&v),
        other => panic!("{function}: {other:?}"),
    }
}

fn norm(text: &str) -> String {
    wb_base::canonical(&wb_base::parse(text).expect("JSON"))
}

#[test]
fn every_byte_value_reads_alike_headless_on_every_engine_and_in_the_page() {
    let blob: Vec<u8> = (0..=255u8).chain([0x80, 0xff, 0xfe, 0, 7]).collect();
    let m = folder("all-values", &blob);
    let want = Value::Array(blob.iter().map(|b| Value::Number(f64::from(*b))).collect());
    for engine in ["tree", "ir", "lir", "wasm"] {
        assert_eq!(
            norm(&headless(&m, "all", engine)),
            wb_base::canonical(&want),
            "{engine}"
        );
        assert_eq!(
            norm(&headless(&m, "sums", engine)),
            norm(&in_the_page(&blob, "sums")),
            "{engine} sums"
        );
    }
    assert_eq!(in_the_page(&blob, "all"), wb_base::canonical(&want));
}

#[test]
fn text_that_is_not_ascii_is_bytes_too() {
    // A CSV with multi-byte text, as the CSV explorer reads it: the bytes, not code points.
    let csv = "id,name\n1,Ada Löwe\n2,日本語\n".as_bytes();
    let m = folder("csv", csv);
    let page = in_the_page(csv, "sums");
    for engine in ["tree", "wasm"] {
        assert_eq!(norm(&headless(&m, "sums", engine)), norm(&page), "{engine}");
    }
    assert!(page.starts_with(&format!("[{},", csv.len())), "{page}");
}

#[test]
fn an_empty_file_is_empty_bytes_and_a_missing_one_is_refused() {
    let m = folder("empty", &[]);
    assert_eq!(norm(&headless(&m, "all", "tree")), "[]");
    let dir = std::path::Path::new(&m).parent().expect("dir").to_path_buf();
    std::fs::remove_file(dir.join("data/blob.bin")).expect("rm");
    let o = wb(&["bench", "run", &m, "all"]);
    assert!(!o.status.success());
}

// ---- a package's file the page holds as bytes ----

use wb_core::result::Outcome as PageOutcome;
use wb_core::session::Session;
use wb_core::texts::{Doc, Open, PackageDoc, Texts, open_from_docs};

/// A PNG's signature and a few bytes no UTF-8 text holds: a picture the package carries.
fn picture() -> Vec<u8> {
    let mut png = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D];
    png.extend((0..=255u8).rev());
    png
}

const PAGE_PROGRAM: &str = "bench 1\nuse pic { image }\nfn all() -> Bytes { return image() }\n";

/// The workbench the page opens: a Program, and the package `pic` whose module reads `img.png`.
fn pic_workbench(png: &[u8]) -> Open {
    let module = "bench 1\nfile IMG: Bytes = \"img.png\"\nexport fn image() -> Bytes { return IMG }\n";
    let manifest = format!(
        "{{\"name\": \"pic\", \"version\": \"0.1.0\", \"modules\": [\"pic.bench\"], \"files\": {{\"img.png\": \"{}\", \"pic.bench\": \"{}\"}}}}",
        wb_package::hash_bytes(png),
        wb_package::hash_bytes(module.as_bytes())
    );
    let doc = |path: &str, bytes: &[u8]| Doc {
        path: path.into(),
        bytes: bytes.to_vec(),
    };
    Open {
        program: Some(("m.bench".into(), PAGE_PROGRAM.into())),
        packages: vec![PackageDoc {
            label: "pic".into(),
            files: vec![
                doc("wb-package.json", manifest.as_bytes()),
                doc("img.png", png),
                doc("pic.bench", module.as_bytes()),
            ],
        }],
        book: Vec::new(),
    }
}

/// What the page core's run gives for `all` over the files a page opened on `open` hands the run worker.
fn page_all(open: Open) -> String {
    let texts = Texts::open(open);
    let sources = wb_core::sources::sources_of(&texts.run_files());
    match wb_core::run::run_function_in("m.bench", PAGE_PROGRAM, "all", &sources, None) {
        PageOutcome::Value(v) => wb_base::canonical(&v),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_png_constant_of_a_package_gives_the_page_core_the_same_bytes_as_headless() {
    let png = picture();
    assert!(std::str::from_utf8(&png).is_err(), "a picture is no text");
    let m = folder("png-headless", &png);
    let headless_bytes = norm(&headless(&m, "all", "tree"));
    assert_eq!(page_all(pic_workbench(&png)), headless_bytes);
}

#[test]
fn a_page_saved_with_a_png_opens_to_the_same_bytes_again() {
    let png = picture();
    let mut s = Session::new();
    s.load_texts(pic_workbench(&png), 0.0);
    let f = s.bundle(&[0, 97, 115, 109]);
    let Some(wb_abi::Request::Download { bytes, .. }) = f
        .requests
        .iter()
        .find(|r| matches!(r, wb_abi::Request::Download { .. }))
    else {
        panic!("no download")
    };
    let html = String::from_utf8(bytes.clone()).expect("text");
    let from = html.find("id=\"wb-docs\">").expect("the docs") + "id=\"wb-docs\">".len();
    let json = &html[from..from + html[from..].find("</script>").expect("closed")];
    let saved = open_from_docs(json).expect("a docs list");
    let file = saved.packages[0]
        .files
        .iter()
        .find(|d| d.path == "img.png")
        .expect("img.png");
    assert_eq!(file.bytes, png, "the saved page holds the picture byte for byte");
    let m = folder("png-saved", &png);
    assert_eq!(page_all(saved), norm(&headless(&m, "all", "tree")));
}
