#!/usr/bin/env python3
"""Original interface cues: three damped resonances and a click-free envelope.

No sample library, remote source, or generative model. Rebuild with --write.
Default invocation checks that the checked-in PCM is the designed waveform.
"""
import argparse
import io
import math
from pathlib import Path
import struct
import wave

RATE = 48_000
ASSETS = Path(__file__).resolve().parents[1] / "src/main/assets"
VOICES = {
    "nav": (0.046, ((565, .73, .012), (1100, .22, .006), (1840, .05, .003))),
    "action": (0.063, ((625, .73, .016), (985, .22, .008), (1610, .05, .004))),
}


def design(duration, resonances):
    """Rounded, muted pluck; no hard discontinuities or long tail."""
    samples = []
    count = round(duration * RATE)
    for i in range(count):
        t = i / RATE
        attack = min(1., t / .0025)
        tail = min(1., ((count - 1) / RATE - t) / .011)
        envelope = math.sin(math.pi / 2 * attack) ** 2 * math.sin(math.pi / 2 * tail) ** 2
        timber = sum(gain * math.exp(-t / decay) * math.sin(math.tau * freq * t)
                     for freq, gain, decay in resonances)
        samples.append(round(3100 * envelope * timber))
    assert samples[0] == samples[-1] == 0
    assert 900 < max(map(abs, samples)) < 3000
    assert abs(sum(samples) / len(samples)) < 15  # no DC pop
    f = io.BytesIO()
    with wave.open(f, "wb") as recording:
        recording.setparams((1, 2, RATE, 0, "NONE", "not compressed"))
        recording.writeframes(struct.pack(f"<{count}h", *samples))
    return f.getvalue()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write", action="store_true", help="rebuild the packaged PCM")
    args = parser.parse_args()
    for voice, spec in VOICES.items():
        path = ASSETS / f"ui_click_{voice}.wav"
        fresh = design(*spec)
        if args.write:
            path.write_bytes(fresh)
        assert fresh == path.read_bytes(), f"{path} differs from designed PCM"
    assert design(*VOICES["nav"]) != design(*VOICES["action"])
    print("Both optional interface cues match their original, bounded PCM design.")


if __name__ == "__main__":
    main()
