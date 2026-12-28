//! `Refusal`: why a file is not read.
//!
//! Pattern: Value Object – plain codes, no sentences (texts are text objects).

/// The bound a file broke.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Bound {
    /// More bytes than [`crate::Limits::bytes`].
    Bytes,
    /// A header packet (identification or comment) larger than [`crate::Limits::header_bytes`].
    HeaderBytes,
    /// More tags than [`crate::Limits::tags`].
    Tags,
    /// A tag or the vendor string longer than [`crate::Limits::tag_bytes`].
    TagBytes,
}

/// Why a file is not read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Refusal {
    /// The file is not an Ogg stream, or its first packet is not an Opus identification header (a Vorbis or FLAC stream in Ogg is
    /// not read here).
    NotOpus,
    /// The file ends before the identification header and the comment header are whole.
    NoHeaders,
    /// A second logical stream (a chained or multiplexed file): not read, never half read.
    Chained,
    /// A bound was broken.
    Over(Bound),
    /// The caller cancelled.
    Stopped,
    /// The metadata is damaged (a page that fails its check, an identification header that is not version 0, a comment header that does not hold what it
    /// says, a text that is not UTF-8).
    Damaged,
    /// The reader failed.
    Unreadable,
}

impl Refusal {
    /// The code word (the name of the variant).
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::NotOpus => "NotOpus",
            Self::NoHeaders => "NoHeaders",
            Self::Chained => "Chained",
            Self::Over(_) => "Over",
            Self::Stopped => "Stopped",
            Self::Damaged => "Damaged",
            Self::Unreadable => "Unreadable",
        }
    }
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.word())
    }
}

impl std::error::Error for Refusal {}
