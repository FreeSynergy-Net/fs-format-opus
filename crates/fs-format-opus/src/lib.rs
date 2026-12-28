//! `fs-format-opus`: the Ogg Opus audio format (RFC 7845), read from a hostile file into FACTS: channels, pre-skip, the length and
//! the tags. The foreign container reader `ogg` is wrapped, never changed; only `read.rs` names it. The two Opus headers (the
//! identification and the comment packet) are read here, byte by byte, with bounds; the audio packets are never decoded in this
//! slice (no decoder is a dependency yet).
//!
//! Pattern: Adapter + Guard – bytes in, a [`Reading`] out. Every bound is counted WHILE reading, the caller can cancel, and a file
//! that breaks a bound is refused with a typed [`Refusal`], never cut silently.
//!
//! Not here (second slice): the decoded samples (one pure-Rust decoder, chosen by the hostile rows), the writer, the `Format` trait
//! adapter (it lives in the family contract crate).

#![deny(missing_docs)]
#![warn(clippy::pedantic)]

mod headers;
mod limits;
mod read;
mod reading;
mod refusal;

pub use limits::Limits;
pub use read::read;
pub use reading::{Reading, Tag};
pub use refusal::{Bound, Refusal};
