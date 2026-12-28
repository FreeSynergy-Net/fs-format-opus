//! `Limits`: the bounds of one reading.
//!
//! Pattern: Value Object – plain numbers; a host may lower them and never raise them above [`Limits::CEILING`].

/// The bounds of one reading of an Ogg Opus file. They are counted while reading.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// The most bytes taken from the reader for the HEADERS. When the audio pages after them are not over by then, the length
    /// is unknown (`None`), the file is not refused.
    pub bytes: u64,
    /// The most bytes of the whole file that are scanned for the length (the granule position of the last page).
    pub scan_bytes: u64,
    /// The largest header packet (identification or comment), in bytes.
    pub header_bytes: usize,
    /// The most tags in the comment header.
    pub tags: usize,
    /// The longest tag (name and value together) and the longest vendor string, in bytes.
    pub tag_bytes: usize,
}

impl Limits {
    /// The bounds nothing may raise.
    pub const CEILING: Self = Self {
        bytes: 16 * 1024 * 1024,
        scan_bytes: 4 * 1024 * 1024 * 1024,
        header_bytes: 4 * 1024 * 1024,
        tags: 4096,
        tag_bytes: 64 * 1024,
    };

    /// The bounds used when the host says nothing.
    pub const DEFAULT: Self = Self {
        bytes: 1024 * 1024,
        scan_bytes: 512 * 1024 * 1024,
        header_bytes: 256 * 1024,
        tags: 512,
        tag_bytes: 8 * 1024,
    };

    /// These bounds, each cut down to the ceiling.
    #[must_use]
    pub fn clamped(self) -> Self {
        let c = Self::CEILING;
        Self {
            bytes: self.bytes.min(c.bytes),
            scan_bytes: self.scan_bytes.min(c.scan_bytes),
            header_bytes: self.header_bytes.min(c.header_bytes),
            tags: self.tags.min(c.tags),
            tag_bytes: self.tag_bytes.min(c.tag_bytes),
        }
    }
}

impl Default for Limits {
    fn default() -> Self {
        Self::DEFAULT
    }
}
