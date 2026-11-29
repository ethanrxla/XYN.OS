# Control input regression corpus

- `request-over-depth.json` is a valid request envelope that the default JSON parser accepted with 65 nested containers. The native preflight now rejects it before constructing the argument tree.
- `journal-torn-tail.txt` reproduces the partial-line recovery case. It ends mid-record without a newline.

The workspace robustness tests use these files directly.
