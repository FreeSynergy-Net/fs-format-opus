# Changelog

Version = tag.

## 0.1.0

- Added (AI-written, Claude Sonnet 5.5): `read(reader, &Limits, stop) -> Result<Reading, Refusal>`: the identification header (channels, pre-skip, input rate, gain, mapping family with its table checked), the comment header (vendor, tags with upper-case names; a tag that is no `NAME=value` pair with a legal name is counted in `left_out_tags`) and the length (granule position of the last page minus the pre-skip, at 48 kHz; `None` when the scan ended at a bound).
- Bounds counted while reading, all cut to `Limits::CEILING`: bytes for the headers, bytes scanned for the length, the header packet, tags, tag bytes; the caller's `stop` is asked on every read. A second logical stream is refused (`Chained`), never half read.
- Container: `ogg` 0.9.2 (BSD-3-Clause, pure Rust), low level page parser fed from our counted reader; audio packets are dropped as they come.
- Decoder: none yet (one per package, chosen by the hostile rows of the second slice).
