//! The files of the platform shipped beside an export: the CLI platform (files, the date, persist) and the
//! picture platform function. `export.rs` puts them in the folder; the C itself is in `c/`.

/// `c/platform_cli.c`: the CLI platform's definitions of `wb_cli.h`.
pub const CLI_C: &str = include_str!("../c/platform_cli.c");
/// `c/platform_cli.h`: what `CLI_C` holds (it includes `wb_cli.h`).
pub const CLI_H: &str = include_str!("../c/platform_cli.h");

/// `c/platform_pictures.c`: the policy of the `decode` and `encode` slots.
pub const PICTURES_C: &str = include_str!("../c/platform_pictures.c");
/// `c/platform_pictures.h`.
pub const PICTURES_H: &str = include_str!("../c/platform_pictures.h");
/// `c/platform_pictures_wuffs.c`: Wuffs, PNG and JPEG decode (includes `vendor/wuffs-v0.4.c`).
pub const PICTURES_WUFFS_C: &str = include_str!("../c/platform_pictures_wuffs.c");
/// `c/platform_pictures_stb.c`: stb_image_write, PNG and JPEG encode (includes `vendor/stb_image_write.h`).
pub const PICTURES_STB_C: &str = include_str!("../c/platform_pictures_stb.c");

/// The vendored files a picture build includes, with the licenses beside them, by their path in the folder.
pub const VENDOR: [(&str, &[u8]); 4] = [
    ("vendor/wuffs-v0.4.c", include_bytes!("../c/vendor/wuffs-v0.4.c")),
    (
        "vendor/stb_image_write.h",
        include_bytes!("../c/vendor/stb_image_write.h"),
    ),
    ("vendor/LICENSE-APACHE", include_bytes!("../c/vendor/LICENSE-APACHE")),
    ("vendor/LICENSE-MIT", include_bytes!("../c/vendor/LICENSE-MIT")),
];
