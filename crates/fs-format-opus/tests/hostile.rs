//! The reader against hostile and broken files: every row builds its bytes by hand (no sample file is committed).

use fs_format_opus::{Bound, Limits, Refusal, read};

/// The Ogg CRC-32 (polynomial 0x04C11DB7, no reflection, no final xor).
fn crc(bytes: &[u8]) -> u32 {
    let mut crc = 0_u32;
    for &b in bytes {
        crc ^= u32::from(b) << 24;
        for _ in 0..8 {
            crc = if crc & 0x8000_0000 != 0 {
                (crc << 1) ^ 0x04C1_1DB7
            } else {
                crc << 1
            };
        }
    }
    crc
}

/// One page with the given packets (each shorter than 255 bytes per lacing run is split as the standard says).
fn page(serial: u32, seq: u32, kind: u8, granule: u64, body: &[u8]) -> Vec<u8> {
    let mut lacing = Vec::new();
    let mut left = body.len();
    while left >= 255 {
        lacing.push(255);
        left -= 255;
    }
    lacing.push(u8::try_from(left).unwrap());
    let mut out = b"OggS".to_vec();
    out.push(0);
    out.push(kind);
    out.extend_from_slice(&granule.to_le_bytes());
    out.extend_from_slice(&serial.to_le_bytes());
    out.extend_from_slice(&seq.to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    out.push(u8::try_from(lacing.len()).unwrap());
    out.extend_from_slice(&lacing);
    out.extend_from_slice(body);
    let sum = crc(&out);
    out[22..26].copy_from_slice(&sum.to_le_bytes());
    out
}

fn head(channels: u8, pre_skip: u16, family: u8) -> Vec<u8> {
    let mut p = b"OpusHead".to_vec();
    p.push(1);
    p.push(channels);
    p.extend_from_slice(&pre_skip.to_le_bytes());
    p.extend_from_slice(&44_100_u32.to_le_bytes());
    p.extend_from_slice(&0_i16.to_le_bytes());
    p.push(family);
    p
}

fn tags(vendor: &str, fields: &[&str]) -> Vec<u8> {
    let mut p = b"OpusTags".to_vec();
    p.extend_from_slice(&u32::try_from(vendor.len()).unwrap().to_le_bytes());
    p.extend_from_slice(vendor.as_bytes());
    p.extend_from_slice(&u32::try_from(fields.len()).unwrap().to_le_bytes());
    for f in fields {
        p.extend_from_slice(&u32::try_from(f.len()).unwrap().to_le_bytes());
        p.extend_from_slice(f.as_bytes());
    }
    p
}

fn good() -> Vec<u8> {
    let mut f = page(7, 0, 2, 0, &head(2, 312, 0));
    f.extend(page(
        7,
        1,
        0,
        0,
        &tags("enc 1.0", &["title=Song", "Artist=Ada", "broken", "=empty"]),
    ));
    f.extend(page(7, 2, 0, 48_312, &[0xFC; 40]));
    f.extend(page(7, 3, 4, 96_312, &[0xFC; 40]));
    f
}

fn run(bytes: &[u8], limits: &Limits) -> Result<fs_format_opus::Reading, Refusal> {
    read(bytes, limits, &|| false)
}

#[test]
fn a_minimal_file_gives_its_facts() {
    let r = run(&good(), &Limits::DEFAULT).expect("a good file");
    assert_eq!(r.channels, 2);
    assert_eq!(r.pre_skip, 312);
    assert_eq!(r.input_sample_rate, 44_100);
    assert_eq!(r.mapping_family, 0);
    assert_eq!(r.vendor, "enc 1.0");
    let names: Vec<_> = r
        .tags
        .iter()
        .map(|t| (t.name.as_str(), t.value.as_str()))
        .collect();
    assert_eq!(names, [("TITLE", "Song"), ("ARTIST", "Ada")]);
    assert_eq!(r.left_out_tags, 2);
    // (96312 - 312) samples at 48 kHz = 2 seconds
    assert_eq!(r.duration_micros, Some(2_000_000));
}

#[test]
fn what_is_not_ogg_opus_is_refused() {
    assert_eq!(run(b"", &Limits::DEFAULT).unwrap_err(), Refusal::NotOpus);
    assert_eq!(
        run(b"RIFF....WAVEfmt ................", &Limits::DEFAULT).unwrap_err(),
        Refusal::NotOpus
    );
    let vorbis = page(1, 0, 2, 0, b"\x01vorbis....................");
    assert_eq!(
        run(&vorbis, &Limits::DEFAULT).unwrap_err(),
        Refusal::NotOpus
    );
}

#[test]
fn a_file_that_ends_before_the_comment_header_has_no_headers() {
    let only_head = page(7, 0, 2, 0, &head(2, 0, 0));
    assert_eq!(
        run(&only_head, &Limits::DEFAULT).unwrap_err(),
        Refusal::NoHeaders
    );
}

#[test]
fn a_second_logical_stream_is_refused() {
    let mut f = good();
    f.extend(page(9, 0, 2, 0, &head(2, 0, 0)));
    assert_eq!(run(&f, &Limits::DEFAULT).unwrap_err(), Refusal::Chained);
}

#[test]
fn a_bad_checksum_is_damage() {
    let mut f = good();
    f[30] ^= 0xFF;
    assert_eq!(run(&f, &Limits::DEFAULT).unwrap_err(), Refusal::Damaged);
}

#[test]
fn a_wrong_version_zero_channels_and_a_bad_mapping_table_are_damage() {
    let mut p = head(2, 0, 0);
    p[8] = 0x10; // major version 1
    let f = [page(7, 0, 2, 0, &p), page(7, 1, 0, 0, &tags("v", &[]))].concat();
    assert_eq!(run(&f, &Limits::DEFAULT).unwrap_err(), Refusal::Damaged);
    let f = [
        page(7, 0, 2, 0, &head(0, 0, 0)),
        page(7, 1, 0, 0, &tags("v", &[])),
    ]
    .concat();
    assert_eq!(run(&f, &Limits::DEFAULT).unwrap_err(), Refusal::Damaged);
    let f = [
        page(7, 0, 2, 0, &head(6, 0, 1)),
        page(7, 1, 0, 0, &tags("v", &[])),
    ]
    .concat();
    assert_eq!(
        run(&f, &Limits::DEFAULT).unwrap_err(),
        Refusal::Damaged,
        "family 1 without its table"
    );
}

#[test]
fn the_tag_bounds_hold_and_a_lying_count_runs_out_of_bytes() {
    let many: Vec<String> = (0..20).map(|i| format!("a{i}=b")).collect();
    let many: Vec<&str> = many.iter().map(String::as_str).collect();
    let f = [
        page(7, 0, 2, 0, &head(2, 0, 0)),
        page(7, 1, 0, 0, &tags("v", &many)),
    ]
    .concat();
    let limits = Limits {
        tags: 5,
        ..Limits::DEFAULT
    };
    assert_eq!(run(&f, &limits).unwrap_err(), Refusal::Over(Bound::Tags));
    let long = format!("x={}", "y".repeat(500));
    let f = [
        page(7, 0, 2, 0, &head(2, 0, 0)),
        page(7, 1, 0, 0, &tags("v", &[&long])),
    ]
    .concat();
    let limits = Limits {
        tag_bytes: 100,
        ..Limits::DEFAULT
    };
    assert_eq!(
        run(&f, &limits).unwrap_err(),
        Refusal::Over(Bound::TagBytes)
    );
    let mut lie = tags("v", &[]);
    let at = lie.len() - 4;
    lie[at..].copy_from_slice(&4000_u32.to_le_bytes());
    let f = [page(7, 0, 2, 0, &head(2, 0, 0)), page(7, 1, 0, 0, &lie)].concat();
    assert_eq!(run(&f, &Limits::DEFAULT).unwrap_err(), Refusal::Damaged);
}

#[test]
fn the_header_bound_and_the_byte_bound_stop_the_reading() {
    let big = tags("v", &["a=b"]);
    let f = [page(7, 0, 2, 0, &head(2, 0, 0)), page(7, 1, 0, 0, &big)].concat();
    let limits = Limits {
        header_bytes: 10,
        ..Limits::DEFAULT
    };
    assert_eq!(
        run(&f, &limits).unwrap_err(),
        Refusal::Over(Bound::HeaderBytes)
    );
    let limits = Limits {
        bytes: 40,
        ..Limits::DEFAULT
    };
    assert_eq!(
        run(&good(), &limits).unwrap_err(),
        Refusal::Over(Bound::Bytes)
    );
}

#[test]
fn a_scan_bound_gives_no_length_but_no_refusal() {
    let limits = Limits {
        scan_bytes: 150,
        ..Limits::DEFAULT
    };
    let r = run(&good(), &limits).expect("the headers are whole");
    assert_eq!(r.duration_micros, None);
}

#[test]
fn the_caller_can_cancel() {
    assert_eq!(
        read(&good()[..], &Limits::DEFAULT, &|| true).unwrap_err(),
        Refusal::Stopped
    );
}

#[test]
fn a_limit_above_the_ceiling_is_cut_down() {
    let huge = Limits {
        bytes: u64::MAX,
        scan_bytes: u64::MAX,
        header_bytes: usize::MAX,
        tags: usize::MAX,
        tag_bytes: usize::MAX,
    };
    assert_eq!(huge.clamped(), Limits::CEILING);
}

#[test]
fn no_cut_and_no_flipped_byte_panics() {
    let bytes = good();
    for cut in 0..bytes.len() {
        let _ = run(&bytes[..cut], &Limits::DEFAULT);
    }
    let mut state = 0x2545_F491_4F6C_DD1D_u64;
    for _ in 0..2000 {
        let mut copy = bytes.clone();
        for _ in 0..3 {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            let at = usize::try_from(state >> 33).unwrap() % copy.len();
            copy[at] ^= u8::try_from((state >> 8) & 0xFF).unwrap() | 1;
        }
        let _ = run(&copy, &Limits::DEFAULT);
    }
}

#[test]
fn an_endless_packet_and_a_stray_serial_stay_within_a_page_of_memory() {
    // after the headers, pages whose lacing is all 255 (a packet that never ends) are skipped, not collected
    let mut f = page(7, 0, 2, 0, &head(2, 0, 0));
    f.extend(page(7, 1, 0, 0, &tags("v", &[])));
    for seq in 2_u32..200 {
        let mut p = b"OggS".to_vec();
        p.extend_from_slice(&[0, 1]);
        p.extend_from_slice(&u64::MAX.to_le_bytes());
        p.extend_from_slice(&7_u32.to_le_bytes());
        p.extend_from_slice(&seq.to_le_bytes());
        p.extend_from_slice(&[0; 4]);
        p.push(255);
        p.extend_from_slice(&[255; 255]);
        p.extend(std::iter::repeat_n(0_u8, 255 * 255));
        f.extend(p);
    }
    let r = run(&f, &Limits::DEFAULT).expect("the headers are whole");
    assert_eq!(r.duration_micros, None, "no page had a granule position");
    // a page of another logical stream, even one that never finishes a packet, is refused at its header
    let mut g = good();
    let mut stray = b"OggS".to_vec();
    stray.extend_from_slice(&[0, 0]);
    stray.extend_from_slice(&u64::MAX.to_le_bytes());
    stray.extend_from_slice(&99_u32.to_le_bytes());
    stray.extend_from_slice(&0_u32.to_le_bytes());
    stray.extend_from_slice(&[0; 4]);
    stray.push(1);
    stray.push(255);
    stray.extend(std::iter::repeat_n(0_u8, 255));
    g.extend(stray);
    assert_eq!(run(&g, &Limits::DEFAULT).unwrap_err(), Refusal::Chained);
}

#[test]
fn a_mapping_table_is_checked_in_full() {
    let table = |channels: u8, family: u8, streams: u8, coupled: u8, map: &[u8]| {
        let mut p = head(channels, 0, family);
        p.push(streams);
        p.push(coupled);
        p.extend_from_slice(map);
        [page(7, 0, 2, 0, &p), page(7, 1, 0, 0, &tags("v", &[]))].concat()
    };
    // 6 channels, family 1: 4 streams, 2 coupled: every mapping byte below 6, or 255
    assert!(run(&table(6, 1, 4, 2, &[0, 4, 1, 2, 3, 5]), &Limits::DEFAULT).is_ok());
    assert!(run(&table(6, 1, 4, 2, &[0, 4, 1, 2, 3, 255]), &Limits::DEFAULT).is_ok());
    assert_eq!(
        run(&table(6, 1, 4, 2, &[0, 4, 1, 2, 3, 6]), &Limits::DEFAULT).unwrap_err(),
        Refusal::Damaged
    );
    assert_eq!(
        run(&table(9, 1, 9, 0, &[0; 9]), &Limits::DEFAULT).unwrap_err(),
        Refusal::Damaged,
        "family 1 has at most 8 channels"
    );
    assert_eq!(
        run(&table(2, 1, 1, 2, &[0, 1]), &Limits::DEFAULT).unwrap_err(),
        Refusal::Damaged,
        "more coupled than streams"
    );
}
