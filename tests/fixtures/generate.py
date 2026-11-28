"""Generate deterministic XynOS audio test fixtures (docs/06-plugin-lab.md, "Test fixture library").

Pure Python standard library, fixed seeds, no network: the same source produces byte-identical WAVs.
Every file is generated, so there is no third-party audio and no licensing question.

Usage: python3 -I generate.py OUT_DIR
"""

import hashlib
import json
import math
import random
import struct
import sys
import wave
from pathlib import Path

RATE = 48_000
BITS = 24
FULL_SCALE = (1 << (BITS - 1)) - 1
SEED = 20261128


def db_to_amp(db: float) -> float:
    return 10.0 ** (db / 20.0)


def write_wav(path: Path, samples: list[float]) -> None:
    """Write mono 24-bit PCM. Samples are clipped to [-1, 1] and rounded to the nearest code."""
    frames = bytearray()
    for s in samples:
        code = int(round(max(-1.0, min(1.0, s)) * FULL_SCALE))
        frames += struct.pack("<i", code)[:3]
    with wave.open(str(path), "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(BITS // 8)
        w.setframerate(RATE)
        w.writeframes(bytes(frames))


def sine(freq: float, seconds: float, level_db: float) -> list[float]:
    a = db_to_amp(level_db)
    n = int(seconds * RATE)
    return [a * math.sin(2 * math.pi * freq * i / RATE) for i in range(n)]


def log_sweep(f0: float, f1: float, seconds: float, level_db: float) -> list[float]:
    """Exponential sine sweep (Farina), suitable for frequency response and distortion analysis."""
    a = db_to_amp(level_db)
    n = int(seconds * RATE)
    k = math.log(f1 / f0)
    return [a * math.sin(2 * math.pi * f0 * seconds / k * (math.exp(k * i / n) - 1)) for i in range(n)]


def impulse(seconds: float, at: float) -> list[float]:
    out = [0.0] * int(seconds * RATE)
    out[int(at * RATE)] = db_to_amp(-1.0)
    return out


def white_noise(seconds: float, level_db: float) -> list[float]:
    rng = random.Random(SEED)
    rms = db_to_amp(level_db)
    # Uniform [-1, 1] has RMS 1/sqrt(3).
    return [rms * math.sqrt(3) * rng.uniform(-1.0, 1.0) for _ in range(int(seconds * RATE))]


def pink_noise(seconds: float, level_db: float) -> list[float]:
    """Paul Kellet's refined pink filter over seeded white noise, normalised to the requested RMS."""
    rng = random.Random(SEED + 1)
    b = [0.0] * 7
    raw = []
    for _ in range(int(seconds * RATE)):
        w = rng.uniform(-1.0, 1.0)
        b[0] = 0.99886 * b[0] + w * 0.0555179
        b[1] = 0.99332 * b[1] + w * 0.0750759
        b[2] = 0.96900 * b[2] + w * 0.1538520
        b[3] = 0.86650 * b[3] + w * 0.3104856
        b[4] = 0.55000 * b[4] + w * 0.5329522
        b[5] = -0.7616 * b[5] - w * 0.0168980
        raw.append(b[0] + b[1] + b[2] + b[3] + b[4] + b[5] + b[6] + w * 0.5362)
        b[6] = w * 0.115926
    current = math.sqrt(sum(x * x for x in raw) / len(raw))
    gain = db_to_amp(level_db) / current
    return [x * gain for x in raw]


def kick(seconds: float = 0.6) -> list[float]:
    """Synthetic 808-style kick: pitch drop 150 -> 45 Hz, exponential amplitude decay."""
    n = int(seconds * RATE)
    out, phase = [], 0.0
    for i in range(n):
        t = i / RATE
        freq = 45 + 105 * math.exp(-t * 30)
        phase += 2 * math.pi * freq / RATE
        out.append(db_to_amp(-3.0) * math.exp(-t * 6) * math.sin(phase))
    return out


def click_track(bpm: float, bars: int) -> list[float]:
    """4/4 click: 1 kHz accent on beat 1, 800 Hz on other beats, 20 ms tone bursts."""
    beat = 60.0 / bpm
    out = [0.0] * int(bars * 4 * beat * RATE)
    burst = int(0.02 * RATE)
    for b in range(bars * 4):
        f = 1000.0 if b % 4 == 0 else 800.0
        start = int(b * beat * RATE)
        for i in range(burst):
            env = 1.0 - i / burst
            out[start + i] = db_to_amp(-6.0) * env * math.sin(2 * math.pi * f * i / RATE)
    return out


FIXTURES = {
    "sine-1k-18dbfs-5s.wav": (lambda: sine(1000, 5, -18), "1 kHz sine at -18 dBFS: level, gain, latency"),
    "sweep-20-20k-10s.wav": (lambda: log_sweep(20, 20000, 10, -6), "log sweep: frequency response, THD"),
    "impulse-2s.wav": (lambda: impulse(2, 0.5), "single -1 dBFS sample at 0.5 s: delay, IR, tails"),
    "white-noise-18dbfs-5s.wav": (lambda: white_noise(5, -18), "seeded white noise, -18 dBFS RMS"),
    "pink-noise-18dbfs-5s.wav": (lambda: pink_noise(5, -18), "seeded pink noise, -18 dBFS RMS"),
    "silence-5s.wav": (lambda: [0.0] * (5 * RATE), "digital silence: denormals, idle CPU, noise floor"),
    "kick-synth.wav": (kick, "synthetic kick one-shot for sampler/step tests (DAW-01)"),
    "click-120bpm-4bars.wav": (lambda: click_track(120, 4), "120 BPM 4/4 click, 4 bars: timing"),
}


def main() -> None:
    out = Path(sys.argv[1])
    out.mkdir(parents=True, exist_ok=True)
    manifest = {
        "generator": "tests/fixtures/generate.py",
        "seed": SEED,
        "sampleRate": RATE,
        "bitDepth": BITS,
        "channels": 1,
        "license": "Generated; no third-party content (CC0-1.0)",
        "files": [],
    }
    for name, (make, purpose) in FIXTURES.items():
        path = out / name
        write_wav(path, make())
        manifest["files"].append(
            {
                "name": name,
                "purpose": purpose,
                "sha256": hashlib.sha256(path.read_bytes()).hexdigest(),
                "bytes": path.stat().st_size,
            }
        )
    (out / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n")


if __name__ == "__main__":
    main()
