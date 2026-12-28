//! `Reading`: the facts of an Ogg Opus file.
//!
//! Pattern: Value Object – plain data made by the reader.

/// One tag of the comment header: the name in upper case ASCII, the value as written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tag {
    /// The field name, folded to upper case (names are case-insensitive).
    pub name: String,
    /// The value.
    pub value: String,
}

/// The facts of an Ogg Opus file (RFC 7845).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reading {
    /// Output channels, 1 to 255.
    pub channels: u8,
    /// Samples (at 48 kHz) to skip at the start.
    pub pre_skip: u16,
    /// The sample rate of the original input (a fact for the person; Opus always plays at 48 kHz).
    pub input_sample_rate: u32,
    /// The output gain in Q7.8 dB steps.
    pub output_gain_q8: i16,
    /// The channel mapping family (0: mono or stereo).
    pub mapping_family: u8,
    /// The length in microseconds: the granule position of the last page minus the pre-skip, at 48 kHz. `None` when the scan ended
    /// at a bound before the last page.
    pub duration_micros: Option<u64>,
    /// The vendor string of the encoder.
    pub vendor: String,
    /// The tags, in file order.
    pub tags: Vec<Tag>,
    /// Tags that were left out because they are not a `NAME=value` pair with a legal name (said, never dropped silently).
    pub left_out_tags: usize,
}
