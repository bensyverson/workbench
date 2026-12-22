//! Bench packages as data: the manifest and its rules, the files map, content hashes, bundles
//! and the zip writer. Bytes and text in, bytes and text out: no I/O, no workbench vocabulary;
//! see the crate README.

pub mod bundle;
pub mod check;
pub mod codes;
pub mod hash;
pub mod license;
pub mod manifest;
pub mod notices;
pub mod origin;
pub mod paths;
pub mod pretty;
pub mod zip;

pub use bundle::{BUNDLE_FORMAT, read_bundle, write_bundle};
pub use check::{
    Checked, Files, PackageSource, check_package, check_package_from, duplicate_paths, file_hashes, not_utf8_module,
};
pub use codes::{CODES, PackageDiagnostic};
pub use hash::{FileHashes, content_key, hash_bytes};
pub use license::{LICENSE_PATH, LicenseName, is_license_file, is_license_text, license_name, link_hides_license};
pub use manifest::{
    MANIFEST_PATH, Manifest, OriginEntry, Refusal, check_manifest, is_source, manifest_from, unknown_target,
};
pub use notices::{
    FlaggedLicense, Notices, PackageNotice, Term, Unread, Warning, WarningKind, format_notices, license_terms,
    notices_json, notices_of, origin_line, visible,
};
pub use origin::{
    Arrival, Field, OriginChanges, Removal, folder_source, is_local_path, origin_changes, record_arrival,
    remove_last_origin,
};
pub use pretty::pretty;
pub use zip::{ZipEntry, ZipError, crc32, zip_stored};
