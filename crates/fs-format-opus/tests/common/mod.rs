//! Shared byte builders for the hostile-file rows (no sample file is committed).

use fs_format_opus::{Limits, Refusal, read};

pub fn crc(bytes: &[u8]) -> u32 {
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
pub fn page(serial: u32, seq: u32, kind: u8, granule: u64, body: &[u8]) -> Vec<u8> {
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

pub fn head(channels: u8, pre_skip: u16, family: u8) -> Vec<u8> {
    let mut p = b"OpusHead".to_vec();
    p.push(1);
    p.push(channels);
    p.extend_from_slice(&pre_skip.to_le_bytes());
    p.extend_from_slice(&44_100_u32.to_le_bytes());
    p.extend_from_slice(&0_i16.to_le_bytes());
    p.push(family);
    p
}

pub fn tags(vendor: &str, fields: &[&str]) -> Vec<u8> {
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

pub fn good() -> Vec<u8> {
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

pub fn run(bytes: &[u8], limits: &Limits) -> Result<fs_format_opus::Reading, Refusal> {
    read(bytes, limits, &|| false)
}
