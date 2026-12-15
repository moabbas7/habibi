"""The launch video's soundtrack, synthesized: 24 s at 120 BPM in A minor (Am, F, C,
G). A pad, an arpeggio, bass and light drums on one beat grid, risers into the reveal
and the outro, soft ticks on the cuts and on the citation click (18.3 s), a little
stereo echo, then levelled to -1 dBFS. Usage: uv run --with numpy python -I music.py out.wav
"""

import numpy as np, wave, sys
SR = 44100; DUR = 24.0; BPM = 120; BEAT = 60 / BPM; BAR = 4 * BEAT
N = int(SR * DUR); t = np.arange(N) / SR
L = np.zeros(N); R = np.zeros(N)
midi = lambda m: 440 * 2 ** ((m - 69) / 12)
# Am, F, C, G (A minor), one chord per bar.
CHORDS = [[57, 60, 64], [53, 57, 60], [48, 52, 55], [55, 59, 62]]
ROOTS = [45, 41, 36, 43]

def add(sig, start, gain=1.0, pan=0.0):
    i = int(start * SR); n = min(len(sig), N - i)
    if n <= 0: return
    L[i:i+n] += sig[:n] * gain * (1 - pan) ** 0.5 * 1.0
    R[i:i+n] += sig[:n] * gain * (1 + pan) ** 0.5 * 1.0

def env(n, a, d):
    x = np.arange(n) / SR
    return np.minimum(1, x / max(a, 1e-4)) * np.exp(-x / d)

def lowpass(x, cut):
    a = np.exp(-2 * np.pi * cut / SR); y = np.zeros_like(x); s = 0.0
    for i in range(len(x)):
        s = (1 - a) * x[i] + a * s; y[i] = s
    return y

rng = np.random.default_rng(7)
# Pad: detuned saw-ish (few harmonics) per bar, soft attack, filtered.
for b in range(12):
    ch = CHORDS[b % 4]; n = int(BAR * SR * 1.15); x = np.arange(n) / SR
    sig = np.zeros(n)
    for m in ch + [ch[0] + 12]:
        for det in (-0.08, 0.08):
            f = midi(m + det)
            for h in range(1, 6): sig += np.sin(2 * np.pi * f * h * x + h) / h ** 1.6
    shape = np.minimum(1, x / 0.35) * np.minimum(1, np.maximum(0, (BAR * 1.15 - x) / 0.4))
    level = 0.035 if b < 10 else 0.045
    add(lowpass(sig * shape, 1400), b * BAR, level, pan=0.0)
# Pluck arpeggio in eighths, 0-20 s (lighter in the hook, fuller from 7 s).
pattern = [0, 1, 2, 3, 2, 1, 2, 3]
for k in range(int(20 / (BEAT / 2))):
    st = k * BEAT / 2; b = int(st // BAR); ch = CHORDS[b % 4] + [CHORDS[b % 4][0] + 12]
    if 4.0 <= st < 6.5: continue
    f = midi(ch[pattern[k % 8]] + 12); n = int(0.5 * SR); x = np.arange(n) / SR
    sig = (np.sin(2 * np.pi * f * x) + 0.3 * np.sin(4 * np.pi * f * x)) * env(n, 0.004, 0.16)
    add(sig, st, 0.07 if st < 7 else 0.085, pan=0.35 if k % 2 else -0.35)
# Bass on every beat, 7-20 s.
for k in range(int(7 / BEAT), int(20 / BEAT)):
    st = k * BEAT; b = int(st // BAR); f = midi(ROOTS[b % 4] - 12 + 12)
    n = int(0.45 * SR); x = np.arange(n) / SR
    sig = np.tanh(1.6 * np.sin(2 * np.pi * f * x)) * env(n, 0.006, 0.22)
    add(sig, st, 0.16)
# Kick on beats 7-20, plus one soft hit for the reveal and the outro.
def kick(gain, st):
    n = int(0.35 * SR); x = np.arange(n) / SR
    ph = 2 * np.pi * np.cumsum(45 + 90 * np.exp(-x / 0.03)) / SR
    add(np.sin(ph) * env(n, 0.001, 0.12), st, gain)
for k in range(int(7 / BEAT), int(20 / BEAT)): kick(0.42, k * BEAT)
kick(0.38, 4.0); kick(0.38, 20.0)
# Hats on offbeats and a soft clap on 2 and 4, 7-20 s.
def noise_hit(st, dur, cut_lo, gain, pan=0.0):
    n = int(dur * SR); nz = rng.standard_normal(n)
    hp = nz - lowpass(nz, cut_lo)
    add(hp * env(n, 0.001, dur / 4), st, gain, pan)
for k in range(int(7 / BEAT), int(20 / BEAT)):
    noise_hit(k * BEAT + BEAT / 2, 0.08, 7000, 0.035, pan=0.25)
    if k % 2 == 1 and k * BEAT >= 11: noise_hit(k * BEAT, 0.22, 1500, 0.05, pan=-0.1)
# Riser into the reveal (3-4 s) and into the outro (19-20 s): swelling filtered noise.
for a, b in ((3.0, 4.0), (19.0, 20.0)):
    n = int((b - a) * SR); x = np.arange(n) / n
    nz = rng.standard_normal(n); sig = (nz - lowpass(nz, 2500)) * x ** 2.5
    add(sig, a, 0.05)
# Soft cut ticks in key (A and E), and the citation click.
for st, m in ((7.0, 81), (11.0, 76), (15.0, 81), (17.5, 76)):
    n = int(0.4 * SR); x = np.arange(n) / SR
    add(np.sin(2 * np.pi * midi(m) * x) * env(n, 0.002, 0.08), st, 0.05)
n = int(0.12 * SR); x = np.arange(n) / SR
add(np.sin(2 * np.pi * midi(88) * x) * env(n, 0.001, 0.02), 18.3, 0.06)
# Final chord ringing out from 20 s.
n = int(4 * SR); x = np.arange(n) / SR; sig = np.zeros(n)
for m in (57, 64, 69, 72, 76):
    sig += np.sin(2 * np.pi * midi(m) * x) * np.exp(-x / 1.6)
add(lowpass(sig, 2500), 20.0, 0.05)
# Space: a few quiet stereo echoes, then glue and level.
def echo(x, d, g): y = np.zeros_like(x); i = int(d * SR); y[i:] = x[:-i] * g; return y
L2 = L + echo(R, 0.187, 0.22) + echo(L, 0.375, 0.12)
R2 = R + echo(L, 0.25, 0.22) + echo(R, 0.5, 0.12)
mix = np.stack([L2, R2], 1)
mix = np.tanh(mix * 1.4) / 1.4
fade = np.ones(N); fo = int(1.6 * SR); fade[-fo:] = np.linspace(1, 0, fo) ** 1.5
fade[:int(0.02 * SR)] = np.linspace(0, 1, int(0.02 * SR))
mix *= fade[:, None]
mix *= 0.89 / np.abs(mix).max()
with wave.open(sys.argv[1], "wb") as w:
    w.setnchannels(2); w.setsampwidth(2); w.setframerate(SR)
    w.writeframes((mix * 32767).astype("<i2").tobytes())
print("ok", mix.shape)
