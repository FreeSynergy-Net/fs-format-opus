# Changelog

Version = tag.

## Unreleased

- (AI help, Claude Sonnet 5.5) The registry index is the sparse index of the Repository (R5): config, lock and CI patch name it; no code change.

## 0.1.0

- Added (AI-written, Claude Sonnet 5.5): `read(reader, &Limits, stop) -> Result<Reading, Refusal>`: the identification header (channels, pre-skip, input rate, gain, mapping family with its table checked), the comment header (vendor, tags with upper-case names; a tag that is no `NAME=value` pair with a legal name is counted in `left_out_tags`) and the length (granule position of the last page minus the pre-skip, at 48 kHz; `None` when the scan ended at a bound).
- Bounds counted while reading, all cut to `Limits::CEILING`: bytes for the headers, bytes scanned for the length, the header packet, tags, tag bytes; the caller's `stop` is asked on every read. A second logical stream is refused (`Chained`), never half read.
- After the two headers a page is only skipped: its serial (every page, from the first) and its granule come from the 27-byte page header, its body is read and dropped in 4 KiB steps and never reaches the packet reader, so a packet that never ends or a stray serial costs no memory; another serial is `Chained`.
- A text that is not UTF-8 (vendor or tag) is damage, as in `fs-format-flac` (there the foreign reader decides): one rule in both packages.
- Memory is a row: `tests/memory.rs` counts the peak allocation of a read over 398 pages of an endless packet (25 MB) with a global counting allocator and wants less than 1 MiB.
- An empty file is `NotOpus`; a granule position of 0 (the header pages) is no length.
- Container: `ogg` 0.9.2 (BSD-3-Clause, pure Rust), low level page parser fed from our counted reader; audio packets are dropped as they come.
- Decoder: none yet (one per package, chosen by the hostile rows of the second slice).
