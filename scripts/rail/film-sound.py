# SPDX-License-Identifier: Apache-2.0
"""Sound effects for the demo film, synthesised here (no samples) and placed on the recorded beats.

    python3 scripts/rail/film-sound.py OUT_DIR    reads film.mp4 and beats.json, writes film-sound.mp4
"""
import json
import os
import subprocess
import sys
import wave

import numpy as np

out = sys.argv[1]
film = json.load(open(os.path.join(out, "beats.json")))
SR = 48_000
mix = np.zeros(int(film["seconds"] * SR) + SR)
rng = np.random.default_rng(7)


def t(seconds):
    return np.arange(int(seconds * SR)) / SR


def note(freq, seconds, decay):
    x = t(seconds)
    return (np.sin(2 * np.pi * freq * x) + 0.25 * np.sin(4 * np.pi * freq * x)) * np.exp(-x * decay) * np.minimum(1, x / 0.004)


def thud(freq=62):
    x = t(0.9)
    return np.sin(2 * np.pi * (freq * x + 14 * (1 - np.exp(-x * 18)) / 18 * 6)) * np.exp(-x * 5.5) * np.minimum(1, x / 0.003)


def air(seconds=0.5):
    x = t(seconds)
    noise = np.convolve(rng.standard_normal(len(x)), np.ones(24) / 24, "same")
    return noise * np.sin(np.pi * x / seconds) ** 2


def put(at, sound, gain):
    i = int(at * SR)
    end = min(len(mix), i + len(sound))
    mix[i:end] += sound[: end - i] * gain


SOUNDS = {
    "title": [(0, thud(), 0.5)],
    "answer": [(0, note(523.25, 1.2, 4), 0.16), (0.1, note(783.99, 1.4, 4), 0.13)],
    "caption": [(0.18, note(1250, 0.07, 60), 0.09)],
    "click": [(0, note(1900, 0.04, 110), 0.3), (0.07, note(1300, 0.04, 110), 0.2)],
    "burned": [(0, note(440, 1.1, 5), 0.2)],
    "arrived": [(0, note(659.25, 1.8, 3), 0.22), (0.11, note(880, 2.0, 3), 0.2), (0.22, note(1318.5, 2.2, 3), 0.14)],
    "confirmed": [(0, note(587.33, 1.6, 3), 0.2), (0.12, note(880, 2.0, 3), 0.18)],
    "bar": [(0, air(), 0.5)],
    "match": [(0, note(783.99, 1.2, 5), 0.13)],
    "theft": [(0, note(196, 0.9, 4), 0.28), (0.18, note(155.56, 1.1, 4), 0.28)],
    "alarm": [(0, note(740, 0.3, 14), 0.2), (0.22, note(740, 0.3, 14), 0.2)],
    "stopped": [(0, thud(52), 0.7), (0.05, note(392, 1.6, 3), 0.14)],
    "line": [(0, note(1100, 0.07, 60), 0.09)],
    "end": [(0, thud(), 0.45), (0.05, note(523.25, 2.8, 1.8), 0.12), (0.05, note(659.25, 2.8, 1.8), 0.1), (0.05, note(783.99, 2.8, 1.8), 0.1)],
}
for beat in film["beats"]:
    for delay, sound, gain in SOUNDS.get(beat["name"], []):
        if beat["name"] != "caption" or beat.get("text"):
            put(beat["at"] + delay, sound, gain)

mix = np.tanh(mix[: int(film["seconds"] * SR)])
mix[-SR // 2 :] *= np.linspace(1, 0, SR // 2)
mix *= 0.7 / np.abs(mix).max()
path = os.path.join(out, "sound.wav")
with wave.open(path, "wb") as w:
    w.setnchannels(1)
    w.setsampwidth(2)
    w.setframerate(SR)
    w.writeframes((mix * 32767).astype("<i2").tobytes())
subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-i", os.path.join(out, "film.mp4"), "-i", path, "-c:v", "copy", "-c:a", "aac", "-b:a", "160k", "-shortest", "-movflags", "+faststart", os.path.join(out, "film-sound.mp4")], check=True)
print("wrote", os.path.join(out, "film-sound.mp4"))
