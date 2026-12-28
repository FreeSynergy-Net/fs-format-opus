//! The two Opus headers (RFC 7845 sections 5.1 and 5.2), read from the bytes of a packet. No allocation is sized from a declared
//! count: every text is cut from the packet, which is already bounded.
//!
//! Pattern: Value Object readers – a header is checked once, at the edge.

use crate::{Bound, Limits, Refusal, Tag};

/// The identification header.
pub(crate) struct Identification {
    pub channels: u8,
    pub pre_skip: u16,
    pub input_sample_rate: u32,
    pub output_gain_q8: i16,
    pub mapping_family: u8,
}

/// The comment header.
pub(crate) struct Comments {
    pub vendor: String,
    pub tags: Vec<Tag>,
    pub left_out: usize,
}

/// A cursor over the bytes of one packet that never reads past its end.
struct Bytes<'a>(&'a [u8]);

impl<'a> Bytes<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        if n > self.0.len() {
            return None;
        }
        let (head, rest) = self.0.split_at(n);
        self.0 = rest;
        Some(head)
    }

    fn u32_le(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
}

/// The identification header: `OpusHead`, version 0 (the high four bits are the major version), channels at least 1, and for a
/// mapping family other than 0 the stream counts and one mapping byte per channel.
pub(crate) fn identification(packet: &[u8]) -> Result<Identification, Refusal> {
    if !packet.starts_with(b"OpusHead") {
        return Err(Refusal::NotOpus);
    }
    let mut b = Bytes(&packet[8..]);
    let fixed = b.take(11).ok_or(Refusal::Damaged)?;
    let (version, channels) = (fixed[0], fixed[1]);
    if version >> 4 != 0 || channels == 0 {
        return Err(Refusal::Damaged);
    }
    let pre_skip = u16::from_le_bytes([fixed[2], fixed[3]]);
    let input_sample_rate = u32::from_le_bytes([fixed[4], fixed[5], fixed[6], fixed[7]]);
    let output_gain_q8 = i16::from_le_bytes([fixed[8], fixed[9]]);
    let mapping_family = fixed[10];
    if mapping_family != 0 {
        // stream count, coupled count, then one byte per channel (RFC 7845 5.1.1)
        let table = b.take(2 + usize::from(channels)).ok_or(Refusal::Damaged)?;
        let (streams, coupled) = (table[0], table[1]);
        if streams == 0 || coupled > streams || (mapping_family == 1 && channels > 8) {
            return Err(Refusal::Damaged);
        }
        let used = u16::from(streams) + u16::from(coupled);
        if table[2..].iter().any(|&m| m != 255 && u16::from(m) >= used) {
            return Err(Refusal::Damaged);
        }
    } else if channels > 2 {
        return Err(Refusal::Damaged);
    }
    Ok(Identification {
        channels,
        pre_skip,
        input_sample_rate,
        output_gain_q8,
        mapping_family,
    })
}

/// The name of a tag: printable ASCII 0x20 to 0x7D without `=`, at least one byte.
fn legal_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|b| (0x20..=0x7D).contains(&b) && b != b'=')
}

/// The comment header: `OpusTags`, the vendor, the tags. A count that does not fit the packet is refused when the bytes run out.
pub(crate) fn comments(packet: &[u8], limits: &Limits) -> Result<Comments, Refusal> {
    if !packet.starts_with(b"OpusTags") {
        return Err(Refusal::Damaged);
    }
    let mut b = Bytes(&packet[8..]);
    let vendor_len = b.u32_le().ok_or(Refusal::Damaged)? as usize;
    if vendor_len > limits.tag_bytes {
        return Err(Refusal::Over(Bound::TagBytes));
    }
    let vendor = std::str::from_utf8(b.take(vendor_len).ok_or(Refusal::Damaged)?)
        .map_err(|_| Refusal::Damaged)?
        .to_owned();
    let count = b.u32_le().ok_or(Refusal::Damaged)? as usize;
    if count > limits.tags {
        return Err(Refusal::Over(Bound::Tags));
    }
    let mut tags = Vec::new();
    let mut left_out = 0;
    for _ in 0..count {
        let len = b.u32_le().ok_or(Refusal::Damaged)? as usize;
        if len > limits.tag_bytes {
            return Err(Refusal::Over(Bound::TagBytes));
        }
        let field = std::str::from_utf8(b.take(len).ok_or(Refusal::Damaged)?)
            .map_err(|_| Refusal::Damaged)?;
        match field.split_once('=') {
            Some((name, value)) if legal_name(name) => tags.push(Tag {
                name: name.to_ascii_uppercase(),
                value: value.to_owned(),
            }),
            _ => left_out += 1,
        }
    }
    Ok(Comments {
        vendor,
        tags,
        left_out,
    })
}
