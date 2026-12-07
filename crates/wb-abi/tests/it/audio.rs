//! Audio out's two requests (version 14): the format of what the run plays, and blocks of f32 samples. The page reads
//! both with the generated `readFrame` (`web/abi.js`); `web/test/audio.test.mjs` holds that reader to these bytes.

use wb_abi::schema::request;
use wb_abi::{Frame, Request, abi_js};

fn round(r: Request) -> Request {
    let mut bytes = Vec::new();
    Frame {
        requests: vec![r],
        ..Frame::default()
    }
    .encode(&mut bytes);
    Frame::decode(&bytes).expect("decodes").requests.remove(0)
}

#[test]
fn the_format_round_trips_and_zero_means_no_sound() {
    let on = Request::AudioFormat {
        rate: 48000,
        channels: 2,
        block: 256,
    };
    assert_eq!(round(on.clone()), on);
    let off = Request::AudioFormat {
        rate: 0,
        channels: 0,
        block: 0,
    };
    assert_eq!(round(off.clone()), off);
}

#[test]
fn blocks_round_trip_bit_for_bit_planar_by_channel() {
    let samples: Vec<f32> = vec![0.0, -0.0, 1.0, -1.0, f32::MIN_POSITIVE, 0.123_456_79, 1e-30, 0.5];
    let blocks = Request::AudioBlocks {
        channels: 2,
        block: 2,
        samples: samples.clone(),
    };
    let Request::AudioBlocks {
        channels,
        block,
        samples: back,
    } = round(blocks)
    else {
        panic!("not blocks");
    };
    assert_eq!((channels, block), (2, 2));
    assert_eq!(
        back.iter().map(|x| x.to_bits()).collect::<Vec<_>>(),
        samples.iter().map(|x| x.to_bits()).collect::<Vec<_>>()
    );
}

#[test]
fn a_blocks_request_whose_samples_are_not_whole_blocks_is_refused() {
    let mut bytes = Vec::new();
    Frame {
        requests: vec![Request::AudioBlocks {
            channels: 2,
            block: 4,
            samples: vec![0.0; 7],
        }],
        ..Frame::default()
    }
    .encode(&mut bytes);
    assert!(Frame::decode(&bytes).is_err());
}

#[test]
fn the_page_s_reader_knows_both_kinds() {
    let js = abi_js();
    assert!(js.contains("AUDIO_FORMAT") && js.contains("AUDIO_BLOCKS"));
    assert_eq!(request::AUDIO_FORMAT, 23);
    assert_eq!(request::AUDIO_BLOCKS, 24);
}
