# fs-format-opus

The Ogg Opus audio format (RFC 7845) as a FreeSynergy format package: the FACTS of a hostile file (channels, pre-skip, the original
sample rate, the output gain, the length from the last page, the vendor and the tags), read with bounds that are counted while
reading. The foreign container reader `ogg` is wrapped unchanged, in one file (`read.rs`); the two Opus headers are read byte by
byte (`headers.rs`). The audio packets are never decoded in this slice.

```rust
use fs_format_opus::{Limits, read};

let file = std::fs::File::open("song.opus")?;
let reading = read(file, &Limits::DEFAULT, &|| false)?;
println!("{} channels", reading.channels);
```

Not here: the decoded samples (second slice: ONE pure-Rust decoder, chosen by the hostile rows), the writer, resampling (the input
of an encoder must already be 48 kHz), playback. The `Format` trait adapter is a thin layer over `read` once the trait lives in the
family contract crate `fs-format`.

Written with the help of an AI assistant (Claude); reviewed by the maintainers.

Licence: MIT OR Apache-2.0.
