Effort: high (block B, prompts 11 to 14)

# 11: XynScript lexer and units (L1, part 1)

Branch: `codex/c1-xynscript-lexer`, from 10's branch. New crate `crates/xyn-script`.

Tokenizer for docs/04: identifiers, keywords, strings with escapes, comments, numbers, unit numbers (db, Hz, kHz, ms, s, st, %, bars, beats, samples), ratios (`5:1`), note names (`F#2`), keys (`F#minor`), durations (`1/16`) and punctuation, each with a source span. Reject NaN-like and malformed literals with positioned errors. No parser yet. Hand-written is fine; if you use a crate, check its licence.

Done when: golden tests cover every token kind and error positions.
