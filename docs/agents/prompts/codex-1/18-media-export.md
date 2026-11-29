Effort: medium (block B, prompts 15b, 18 and 19)

# 18: Sample-rate conversion and WAV export (docs/03-daw.md export)

Branch: `codex/c1-media-export`, from 17's branch. Same crate, `xyn-media`.

- Sample-rate conversion off the audio thread with a well-known crate such as `rubato` (check the licence), used to bring an imported file to the project rate. Chunked, bounded memory, and it never changes the original file.
- A WAV writer for 16-bit and 24-bit integer and 32-bit float, with TPDF dither when reducing to 16 or 24 bit (on by default, can be turned off), an optional tail length in samples, and an atomic write (temp file, then rename).
- Count clipped samples while writing and report them. Never normalise automatically (docs/03-daw.md).
- Codex 3's `xyn-recall` has its own WAV export; leave it alone.

Done when: tests cover round trips through the 17 decoder for each format, a 44.1 to 48 kHz conversion of a generated sine with its frequency and level checked, dither statistics for 16-bit output, the clip count, the tail length, and no partial file left behind after a simulated write failure.
