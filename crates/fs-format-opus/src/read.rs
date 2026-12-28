//! `read`: an Ogg Opus file to its facts. The only file that names the foreign container reader (`ogg`).
//!
//! Pattern: Adapter + Guard – pages are read one by one from a counted reader and handed to the foreign packet reader; the audio
//! packets are dropped as they come, so memory stays at one page (at most 65 307 bytes) plus the header packets.

use std::io::{self, Read};

use ogg::reading::{BasePacketReader, PageParser};

use crate::headers::{Comments, Identification, comments, identification};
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

/// Reads and drops `n` bytes in small steps; an end before `n` is an `UnexpectedEof`.
fn skip<R: Read>(reader: &mut R, mut n: u64) -> io::Result<()> {
    let mut buf = [0_u8; 4096];
    while n > 0 {
        let want = usize::try_from(n).unwrap_or(buf.len()).min(buf.len());
        let got = reader.read(&mut buf[..want])?;
        if got == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        n -= got as u64;
    }
    Ok(())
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

/// The state of one reading.
struct Scan<'a, R> {
    reader: Counted<'a, R>,
    limits: Limits,
    stop: &'a dyn Fn() -> bool,
    packets: BasePacketReader,
    serial: Option<u32>,
    ident: Option<Identification>,
    found: Option<Comments>,
    last_granule: Option<u64>,
    first_page: bool,
}

/// What one step of the scan found.
enum Step {
    More,
    /// The scan is over; `clean` is true at the real end of the file, false at the scan bound.
    End {
        clean: bool,
    },
}

impl<R: Read> Scan<'_, R> {
    /// One page: its header is looked at (the serial of EVERY page, so a second logical stream never grows memory), then the page
    /// goes to the packet reader (headers) or is skipped (after the headers).
    fn step(&mut self) -> Result<Step, Refusal> {
        let headers_done = self.found.is_some();
        // the byte bound holds for the headers; after them only the scan bound
        let bound = if headers_done {
            self.limits.scan_bytes
        } else {
            self.limits.bytes
        };
        if self.reader.taken > bound {
            return if headers_done {
                Ok(Step::End { clean: false })
            } else {
                Err(Refusal::Over(Bound::Bytes))
            };
        }
        let mut head = [0_u8; 27];
        match fill(&mut self.reader, &mut head) {
            Ok(true) => {}
            Ok(false) if self.first_page => return Err(Refusal::NotOpus),
            Ok(false) => return Ok(Step::End { clean: true }),
            Err(e) => return Err(io_refusal(&e, self.stop, self.first_page)),
        }
        if &head[..4] != b"OggS" {
            return Err(if self.first_page {
                Refusal::NotOpus
            } else {
                Refusal::Damaged
            });
        }
        let page_serial = u32::from_le_bytes([head[14], head[15], head[16], head[17]]);
        if *self.serial.get_or_insert(page_serial) != page_serial {
            return Err(Refusal::Chained);
        }
        let granule = u64::from_le_bytes([
            head[6], head[7], head[8], head[9], head[10], head[11], head[12], head[13],
        ]);
        if headers_done {
            self.skip_page(&head, granule)?;
        } else {
            self.header_page(head, granule)?;
        }
        Ok(Step::More)
    }

    /// A page after the headers: only its granule is kept, its body never reaches the packet reader.
    fn skip_page(&mut self, head: &[u8; 27], granule: u64) -> Result<(), Refusal> {
        let mut table = vec![0_u8; usize::from(head[26])];
        fill(&mut self.reader, &mut table).map_err(|e| io_refusal(&e, self.stop, false))?;
        let body: u64 = table.iter().map(|&n| u64::from(n)).sum();
        skip(&mut self.reader, body).map_err(|e| io_refusal(&e, self.stop, false))?;
        if granule != NO_GRANULE {
            self.last_granule = Some(granule);
        }
        Ok(())
    }

    /// A page of the header phase: parsed and checked by the foreign reader, its complete packets are the two headers.
    fn header_page(&mut self, head: [u8; 27], granule: u64) -> Result<(), Refusal> {
        let first = self.first_page;
        let (mut parser, segment_len) = PageParser::new(head).map_err(|_| {
            if first {
                Refusal::NotOpus
            } else {
                Refusal::Damaged
            }
        })?;
        let mut segments = vec![0_u8; segment_len];
        fill(&mut self.reader, &mut segments).map_err(|e| io_refusal(&e, self.stop, false))?;
        let body_len = parser.parse_segments(segments);
        let mut body = vec![0_u8; body_len];
        if body_len > 0 {
            fill(&mut self.reader, &mut body).map_err(|e| io_refusal(&e, self.stop, false))?;
        }
        let page = parser
            .parse_packet_data(body)
            .map_err(|_| Refusal::Damaged)?;
        self.first_page = false;
        self.packets.push_page(page).map_err(|_| Refusal::Damaged)?;
        while let Some(packet) = self.packets.read_packet() {
            if packet.data.len() > self.limits.header_bytes {
                return Err(Refusal::Over(Bound::HeaderBytes));
            }
            if self.ident.is_none() {
                self.ident = Some(identification(&packet.data)?);
            } else {
                self.found = Some(comments(&packet.data, &self.limits)?);
                // a page that ends the comment header and also carries audio keeps its granule position (0 says nothing)
                self.last_granule = (granule != NO_GRANULE && granule > 0).then_some(granule);
                // nothing is fed to the packet reader any more: its cache is dropped with it
                self.packets = BasePacketReader::new();
                return Ok(());
            }
        }
        if self.reader.taken > self.limits.header_bytes as u64 * 2 + 65_307 * 2 {
            return Err(Refusal::Over(Bound::HeaderBytes));
        }
        Ok(())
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
    let mut scan = Scan {
        reader: Counted {
            inner: reader,
            taken: 0,
            stop,
        },
        limits: limits.clamped(),
        stop,
        packets: BasePacketReader::new(),
        serial: None,
        ident: None,
        found: None,
        last_granule: None,
        first_page: true,
    };
    let ended_cleanly = loop {
        match scan.step()? {
            Step::More => {}
            Step::End { clean } => break clean,
        }
    };
    let (Some(ident), Some(found)) = (scan.ident, scan.found) else {
        return Err(Refusal::NoHeaders);
    };
    let duration_micros = if ended_cleanly {
        scan.last_granule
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
