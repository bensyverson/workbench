//! The GPU's table of uniforms and the page's answer to a draw or a read: round trips, refusals,
//! and the bytes `web/abi.js` writes (held to the same file as `web/test/gpu.test.mjs`).

use wb_abi::schema::{gpu_answer, gpu_texture_format, gpu_type};
use wb_abi::{GpuAnswer, GpuOutcome, GpuTable, GpuTexture, GpuUniform, RunDecodeError};

fn table() -> GpuTable {
    GpuTable {
        uniforms: vec![
            GpuUniform {
                name: "u_t".into(),
                ty: gpu_type::F32,
                size: 1,
                len: 1,
            },
            GpuUniform {
                name: "u_pts".into(),
                ty: gpu_type::F32,
                size: 2,
                len: 3,
            },
            GpuUniform {
                name: "u_n".into(),
                ty: gpu_type::I32,
                size: 3,
                len: 1,
            },
            GpuUniform {
                name: "u_mask".into(),
                ty: gpu_type::U32,
                size: 4,
                len: 2,
            },
        ],
        textures: Vec::new(),
    }
}

fn with_textures() -> GpuTable {
    GpuTable {
        uniforms: vec![GpuUniform {
            name: "u_n".into(),
            ty: gpu_type::I32,
            size: 1,
            len: 1,
        }],
        textures: vec![
            GpuTexture {
                name: "u_pic".into(),
                format: gpu_texture_format::RGBA8,
                width: 8,
                height: 6,
            },
            GpuTexture {
                name: "u_other".into(),
                format: gpu_texture_format::RGBA8,
                width: 1,
                height: 1,
            },
        ],
    }
}

#[test]
fn a_table_with_textures_round_trips_and_the_textures_add_no_words() {
    let t = with_textures();
    assert_eq!(GpuTable::decode(&t.encode()), Ok(t.clone()));
    // a texture's bytes ride the draws after the words; the words are the uniforms only
    assert_eq!(t.words(), 1);
    assert_eq!(GpuTable::decode(&table().encode()).unwrap().textures, Vec::new());
}

#[test]
fn a_textures_texels_are_words_after_the_uniforms_and_the_cap_counts_both() {
    let t = with_textures();
    // RGBA8 is one word a texel: 8 by 6 and 1 by 1
    assert_eq!(t.textures[0].words(), 48);
    assert_eq!(t.texture_words(), 49);
    assert_eq!(t.words(), 1, "the uniforms' words are unchanged");
    // sixteen-byte texels are four words each; 70 of them at the largest side pass the draw's byte length
    let big = GpuTable {
        uniforms: Vec::new(),
        textures: (0..70)
            .map(|i| GpuTexture {
                name: format!("t{i}"),
                format: gpu_texture_format::RGBA32F,
                width: 2048,
                height: 2048,
            })
            .collect(),
    };
    assert_eq!(
        GpuTable::decode(&big.encode()),
        Err(RunDecodeError::Corrupt("draw words"))
    );
    let fits = GpuTable {
        textures: big.textures[..16].to_vec(),
        ..big
    };
    assert!(GpuTable::decode(&fits.encode()).is_ok());
}

#[test]
fn a_name_that_is_not_utf_8_is_refused_as_the_page_refuses_it() {
    // `web/test/gpu-textures.test.mjs` holds `readGpuTable` to the same bytes
    let mut bytes = table().encode();
    bytes[16] = 0xff;
    bytes[17] = 0xfe;
    assert!(matches!(GpuTable::decode(&bytes), Err(RunDecodeError::Corrupt(_))));
}

#[test]
fn a_texture_row_that_cannot_be_a_texture_is_refused() {
    let mut t = with_textures();
    t.textures[0].format = 9;
    assert_eq!(
        GpuTable::decode(&t.encode()),
        Err(RunDecodeError::Corrupt("texture format"))
    );
    let mut t = with_textures();
    t.textures[0].width = 0;
    assert_eq!(
        GpuTable::decode(&t.encode()),
        Err(RunDecodeError::Corrupt("texture size"))
    );
    let mut t = with_textures();
    t.textures[1].height = 0;
    assert_eq!(
        GpuTable::decode(&t.encode()),
        Err(RunDecodeError::Corrupt("texture size"))
    );
    let mut t = with_textures();
    t.textures[0].width = wb_abi::MAX_TEXTURE_SIZE + 1;
    assert_eq!(
        GpuTable::decode(&t.encode()),
        Err(RunDecodeError::Corrupt("texture size"))
    );
    let t = with_textures();
    let bytes = t.encode();
    assert_eq!(GpuTable::decode(&bytes[..bytes.len() - 4]), Err(RunDecodeError::Short));
}

#[test]
fn a_texture_table_of_another_shape_is_no_trailing_bytes() {
    // the reserved formats decode (the page half comes later); an unknown id does not
    let mut t = with_textures();
    t.textures[0].format = gpu_texture_format::RGBA32F;
    assert!(GpuTable::decode(&t.encode()).is_ok());
    t.textures[0].format = gpu_texture_format::RGBA32UI;
    assert!(GpuTable::decode(&t.encode()).is_ok());
}

#[test]
fn a_texture_row_named_like_another_row_is_refused() {
    // a name is one binding: the page looks a uniform or a sampler up by it
    let mut t = with_textures();
    t.textures[1].name = "u_pic".into();
    assert_eq!(
        GpuTable::decode(&t.encode()),
        Err(RunDecodeError::Corrupt("duplicate texture name"))
    );
    let mut t = with_textures();
    t.textures[0].name = "u_n".into();
    assert_eq!(
        GpuTable::decode(&t.encode()),
        Err(RunDecodeError::Corrupt("duplicate texture name"))
    );
    // distinct names still decode
    assert!(GpuTable::decode(&with_textures().encode()).is_ok());
}

#[test]
fn an_explicit_zero_texture_count_is_not_canonical() {
    // a table without textures ends after its uniforms; a zero count would decode and re-encode
    // to different bytes
    let mut bytes = table().encode();
    bytes.extend_from_slice(&0u32.to_le_bytes());
    assert_eq!(
        GpuTable::decode(&bytes),
        Err(RunDecodeError::Corrupt("zero texture count"))
    );
}

#[test]
fn a_table_without_textures_encodes_to_the_bytes_the_version_9_page_reads() {
    // VERSION 18, kind 6, then the uniform count and each row: name (length, bytes), type, size, len
    let t = GpuTable {
        uniforms: vec![
            GpuUniform {
                name: "u_t".into(),
                ty: gpu_type::F32,
                size: 1,
                len: 1,
            },
            GpuUniform {
                name: "u_n".into(),
                ty: gpu_type::I32,
                size: 3,
                len: 2,
            },
        ],
        textures: Vec::new(),
    };
    let expected = concat!(
        "12000000", "06000000", "02000000", // version, kind, two uniforms
        "03000000", "755f74", "01000000", "01000000", "01000000", // u_t: f32, 1, 1
        "03000000", "755f6e", "02000000", "03000000", "02000000", // u_n: i32, 3, 2
    );
    assert_eq!(hex(&t.encode()), expected);
}

#[test]
fn a_table_round_trips_and_counts_its_words() {
    let t = table();
    assert_eq!(GpuTable::decode(&t.encode()), Ok(t.clone()));
    assert_eq!(t.words(), 1 + 6 + 3 + 8);
    assert_eq!(GpuTable::decode(&GpuTable::default().encode()), Ok(GpuTable::default()));
}

#[test]
fn a_table_with_a_bad_type_or_size_is_refused() {
    let mut t = table();
    t.uniforms[0].ty = 9;
    assert_eq!(
        GpuTable::decode(&t.encode()),
        Err(RunDecodeError::Corrupt("uniform type"))
    );
    let mut t = table();
    t.uniforms[1].size = 5;
    assert_eq!(
        GpuTable::decode(&t.encode()),
        Err(RunDecodeError::Corrupt("uniform size"))
    );
    let mut t = table();
    t.uniforms[1].size = 0;
    assert_eq!(
        GpuTable::decode(&t.encode()),
        Err(RunDecodeError::Corrupt("uniform size"))
    );
}

#[test]
fn an_answer_round_trips_for_pixels_and_each_failure() {
    for a in [
        GpuAnswer {
            tag: 5,
            outcome: GpuOutcome::Pixels {
                width: 2,
                height: 1,
                data: vec![0.0, 0.25, 0.5, 1.0, -1.5, 2.0, 3.0, 4.0],
            },
        },
        GpuAnswer {
            tag: 3,
            outcome: GpuOutcome::CompileFailed("0:4: 'x' : undeclared identifier\n".into()),
        },
        GpuAnswer {
            tag: 6,
            outcome: GpuOutcome::ReadFailed("no float color buffer".into()),
        },
    ] {
        assert_eq!(GpuAnswer::decode(&a.encode()), Ok(a));
    }
    assert_ne!(gpu_answer::PIXELS, gpu_answer::COMPILE_FAILED);
}

#[test]
fn an_answer_whose_pixels_do_not_fit_its_size_is_refused() {
    let a = GpuAnswer {
        tag: 1,
        outcome: GpuOutcome::Pixels {
            width: 2,
            height: 2,
            data: vec![0.0; 4],
        },
    };
    assert_eq!(
        GpuAnswer::decode(&a.encode()),
        Err(RunDecodeError::Corrupt("pixel count"))
    );
    let ok = GpuAnswer {
        tag: 1,
        outcome: GpuOutcome::Pixels {
            width: 1,
            height: 1,
            data: vec![0.0; 4],
        },
    };
    assert!(GpuAnswer::decode(&ok.encode()).is_ok());
    let bytes = ok.encode();
    assert!(GpuAnswer::decode(&bytes[..bytes.len() - 1]).is_err());
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn fixture(name: &str) -> String {
    let path = format!("{}/../../web/test/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(path).unwrap_or_default().trim().to_string()
}

/// `web/test/gpu.test.mjs` reads and writes the same messages with `readGpuTable` and `encodeGpuAnswer`.
#[test]
fn the_bytes_are_the_ones_the_page_reads_and_writes() {
    assert_eq!(hex(&table().encode()), fixture("gpu-table-bytes.hex"));
    assert_eq!(hex(&with_textures().encode()), fixture("gpu-texture-table-bytes.hex"));
    let pixels = GpuAnswer {
        tag: 5,
        outcome: GpuOutcome::Pixels {
            width: 2,
            height: 1,
            data: vec![0.0, 0.25, 0.5, 1.0, -1.5, 2.0, 3.0, 4.0],
        },
    };
    assert_eq!(hex(&pixels.encode()), fixture("gpu-answer-bytes.hex"));
    let failed = GpuAnswer {
        tag: 3,
        outcome: GpuOutcome::CompileFailed("0:4: 'x' : undeclared identifier\n".into()),
    };
    assert_eq!(hex(&failed.encode()), fixture("gpu-failed-bytes.hex"));
}

/// The accumulator's row (`GPU_ACCUMULATOR`, VIEWS.md `[gpu.accumulate]`): a program that reads the sum so far lists the
/// texture the page owns. It carries no texels, so a draw's words are what they were without it.
fn with_accumulator() -> GpuTable {
    GpuTable {
        uniforms: vec![GpuUniform {
            name: "u_n".into(),
            ty: gpu_type::I32,
            size: 1,
            len: 1,
        }],
        textures: vec![
            GpuTexture {
                name: "u_pic".into(),
                format: gpu_texture_format::RGBA8,
                width: 2,
                height: 2,
            },
            GpuTexture {
                name: wb_abi::GPU_ACCUMULATOR.into(),
                format: gpu_texture_format::RGBA32F,
                width: 1,
                height: 1,
            },
        ],
    }
}

#[test]
fn the_accumulator_row_round_trips_and_carries_no_texels() {
    let t = with_accumulator();
    assert_eq!(wb_abi::GPU_ACCUMULATOR, "wb_acc");
    assert_eq!(GpuTable::decode(&t.encode()).expect("decodes"), t);
    // the picture's four words and the uniform's one; the host's texture adds none
    assert_eq!(t.textures[1].words(), 0);
    assert_eq!(t.texture_words(), 4);
}

#[test]
fn the_accumulator_row_must_be_a_float_texture() {
    for format in [gpu_texture_format::RGBA8, gpu_texture_format::RGBA32UI] {
        let mut t = with_accumulator();
        t.textures[1].format = format;
        assert!(
            matches!(
                GpuTable::decode(&t.encode()),
                Err(RunDecodeError::Corrupt("accumulator format"))
            ),
            "{format}"
        );
    }
}
