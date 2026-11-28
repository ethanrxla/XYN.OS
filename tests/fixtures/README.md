# Audio test fixtures

`nix build .#fixtures` generates every fixture from `generate.py`: mono, 48 kHz, 24-bit PCM WAV,
fixed seeds, Python standard library only. Two builds produce byte-identical files, and
`manifest.json` records each file's purpose and SHA-256. Everything is synthetic, so there is no
third-party audio and no licence question (CC0-1.0).

| File | Use |
|---|---|
| `sine-1k-18dbfs-5s.wav` | level, gain, latency, the VM smoke test |
| `sweep-20-20k-10s.wav` | frequency response, THD (Farina log sweep) |
| `impulse-2s.wav` | delay compensation, impulse responses, tails |
| `white-noise-18dbfs-5s.wav`, `pink-noise-18dbfs-5s.wav` | spectrum, dynamics, meters |
| `silence-5s.wav` | denormals, idle CPU, noise floor |
| `kick-synth.wav` | sampler / step sequencer (DAW-01) |
| `click-120bpm-4bars.wav` | tempo and timing |

## Real recordings

Musical material (drum stems, full beats) is useful for listening tests but is never committed:
it is large, and sample packs and collaborations carry their own licences. Keep it in `local/audio/`
(gitignored) on the build host, or a VirtualBox shared folder for the guest
([runbook](../../docs/runbooks/windows-wsl-virtualbox.md)). Tests that need it must skip cleanly when
the folder is absent.
