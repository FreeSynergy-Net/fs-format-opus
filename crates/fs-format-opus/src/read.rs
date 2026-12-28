//! `read`: an Ogg Opus file to its facts. The only file that names the foreign container reader (`ogg`).
//!
//! Pattern: Adapter + Guard – pages are read one by one from a counted reader and handed to the foreign packet reader; the audio
//! packets are dropped as they come, so memory stays at one page (at most 65 307 bytes) plus the header packets.

use std::io::{self, Read};

use ogg::reading::{BasePacketReader, PageParser};

use crate::headers::{Identification, comments, identification};
use crate::{Bound, Limits, Reading, Refusal};

/// The granule position of a page that has none yet (all ones in the standard).
const NO_GRANULE: u64 = u64::MAX;

/// Fills `buf`; `Ok(false)` at a clean end before the first byte, an error when the end comes in the middle.
fn fill<R: Read>(reader: &mut R, buf: &mut [u8]) -> io::Result<bool> {
    let mut at = 0;
    while at < buf.len() {
        let n = reader.read(&mut buf[at..])?;
        if n == 0 {
            return if at == 0 {
                Ok(false)
            } else {
                Err(io::ErrorKind::UnexpectedEof.into())
            };
        }
        at += n;
    }
    Ok(true)
}

/// A reader that counts what it hands out, ends at the byte bound and asks `stop` on every read.
struct Counted<'a, R> {
    inner: R,
    taken: u64,
    stop: &'a dyn Fn() -> bool,
}

impl<R: Read> Read for Counted<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if (self.stop)() {
            return Err(io::Error::other("stopped"));
        }
        let n = self.inner.read(buf)?;
        self.taken += n as u64;
        Ok(n)
    }
}

/// Reads the facts of an Ogg Opus file from `reader`: the identification header, the comment header and the length (the granule
/// position of the last page). Audio packets are not decoded. Bounds from `limits` (cut to [`Limits::CEILING`]); `stop` is asked on
/// every read and a `true` ends the reading with [`Refusal::Stopped`].
///
/// # Errors
/// A [`Refusal`]: not Opus, no headers, a chained stream, a bound broken, cancelled, damaged headers or a failing reader.
pub fn read<R: Read>(
    reader: R,
    limits: &Limits,
    stop: &dyn Fn() -> bool,
) -> Result<Reading, Refusal> {
    let limits = limits.clamped();
    let mut reader = Counted {
        inner: reader,
        taken: 0,
        stop,
    };
    let mut packets = BasePacketReader::new();
    let mut serial = None;
    let mut ident: Option<Identification> = None;
    let mut found = None;
    let mut last_granule = None;
    let mut ended_cleanly = false;
    let mut first_page = true;
    loop {
        let headers_done = found.is_some();
        // the byte bound holds for the headers; after them only the scan bound
        let bound = if headers_done {
            limits.scan_bytes
        } else {
            limits.bytes
        };
        if reader.taken > bound {
            if headers_done {
                break;
            }
            return Err(Refusal::Over(Bound::Bytes));
        }
        let mut head = [0_u8; 27];
        match fill(&mut reader, &mut head) {
            Ok(true) => {}
            Ok(false) => {
                ended_cleanly = true;
                break;
            }
            Err(e) => return Err(io_refusal(&e, stop, first_page)),
        }
        if first_page && &head[..4] != b"OggS" {
            return Err(Refusal::NotOpus);
        }
        let (mut parser, segment_len) = PageParser::new(head).map_err(|_| {
            if first_page {
                Refusal::NotOpus
            } else {
                Refusal::Damaged
            }
        })?;
        let mut segments = vec![0_u8; segment_len];
        fill(&mut reader, &mut segments).map_err(|e| io_refusal(&e, stop, false))?;
        let body_len = parser.parse_segments(segments);
        let mut body = vec![0_u8; body_len];
        if body_len > 0 {
            fill(&mut reader, &mut body).map_err(|e| io_refusal(&e, stop, false))?;
        }
        let page = parser
            .parse_packet_data(body)
            .map_err(|_| Refusal::Damaged)?;
        first_page = false;
        packets.push_page(page).map_err(|_| Refusal::Damaged)?;
        while let Some(packet) = packets.read_packet() {
            match serial {
                None => serial = Some(packet.stream_serial()),
                Some(s) if s != packet.stream_serial() => return Err(Refusal::Chained),
                Some(_) => {}
            }
            if packet.absgp_page() != NO_GRANULE {
                last_granule = Some(packet.absgp_page());
            }
            if found.is_some() {
                continue; // an audio packet: not kept, not decoded
            }
            if packet.data.len() > limits.header_bytes {
                return Err(Refusal::Over(Bound::HeaderBytes));
            }
            match &ident {
                None => ident = Some(identification(&packet.data)?),
                Some(_) => found = Some(comments(&packet.data, &limits)?),
            }
        }
        if found.is_none() && reader.taken > limits.header_bytes as u64 * 2 + 65_307 * 2 {
            return Err(Refusal::Over(Bound::HeaderBytes));
        }
    }
    let (Some(ident), Some(found)) = (ident, found) else {
        return Err(Refusal::NoHeaders);
    };
    let duration_micros = if ended_cleanly {
        last_granule
            .and_then(|g| g.checked_sub(u64::from(ident.pre_skip)))
            .map(|samples| samples.saturating_mul(1_000_000) / 48_000)
    } else {
        None
    };
    Ok(Reading {
        channels: ident.channels,
        pre_skip: ident.pre_skip,
        input_sample_rate: ident.input_sample_rate,
        output_gain_q8: ident.output_gain_q8,
        mapping_family: ident.mapping_family,
        duration_micros,
        vendor: found.vendor,
        tags: found.tags,
        left_out_tags: found.left_out,
    })
}

/// A reader failure as a refusal: the caller's cancel wins; an end in the middle of the first page means it is no Ogg stream.
fn io_refusal(error: &io::Error, stop: &dyn Fn() -> bool, first_page: bool) -> Refusal {
    if stop() {
        return Refusal::Stopped;
    }
    match error.kind() {
        io::ErrorKind::UnexpectedEof if first_page => Refusal::NotOpus,
        io::ErrorKind::UnexpectedEof => Refusal::NoHeaders,
        _ => Refusal::Unreadable,
    }
}
