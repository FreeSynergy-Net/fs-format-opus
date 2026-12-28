# Open work – fs-format-opus

- [ ] 28.12. First push for CI (the repo exists since 28.12.); the tests of this head were NOT run locally (`cargo check -p --tests` only): CI decides, fix what it finds. The 2000 flipped-byte row must be green in the first run.
- [ ] 28.12. The security review of a hostile-input reader (class security) before the first tag; real files (a small corpus made with our own encoder) and a fuzz seed set.
- [ ] 28.12. Memory: the foreign page parser gets a segment table (at most 255 bytes) and a body (at most 65 025 bytes) per page, both allocated by us after the counted read of the header; the packet reader keeps at most one page's packets: prove with a counting allocator row that a hostile lacing table cannot allocate more.
- [ ] 28.12. Second slice: the decoded samples as a bounded iterator for the module `sounds` (ONE pure-Rust decoder: `opus-decoder` or `opus-rs`, picked by the hostile rows and named in the CHANGELOG; a young crate is always called inside our counted bounds; the libopus oracle is a native dev-dependency kept out of the wasm32 and release graph, with a lock gate row).
- [ ] 28.12. The writer (an encoder chosen by a quality and speed row; pure Rust first; the input must already be 48 kHz or the package refuses).
- [ ] 28.12. The format sheet `formats.toml` (media type `audio/ogg; codecs=opus`, endings `opus` `ogg` `oga`, magic `OggS` then `OpusHead`, standard RFC 7845, `loses` words) and `metainfo.xml`; the `Format` trait adapter when the trait lives in `fs-format`.
- [ ] 28.12. Chained and multiplexed files are refused (`Chained`); a later card may read the first stream and say what it left out.
- [ ] 28.12. Wasm: `cargo check --target wasm32-unknown-unknown` and the line in the wasm crate list of the release tool.
- [ ] 28.12. The counted reader exists in this package and in `fs-format-flac`: the second package that needs it moves it to the family crate `fs-format` (registry from two).
