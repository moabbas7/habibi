"""Join consecutive short clips of a set into ~25 s segments: data/<set>-g25/.

Whisper-family models always process a 30 s window, so on 3-4 s clips
(Casablanca, lahgtna) their real-time factor looks far worse than in an app,
where voice-activity detection hands the model 10-30 s segments. Grouped sets
give a fairer speed comparison; WER is computed the same way on joined text.

    uv run python make_grouped.py <set> [<set> ...]
"""
import json
import sys
from pathlib import Path

import numpy as np
import soundfile as sf

DATA = Path(__file__).parent / "data"
TARGET = 25.0
GAP = np.zeros(int(0.3 * 16000), dtype=np.int16)


def group(name):
    rows = [json.loads(l) for l in open(DATA / name / "manifest.jsonl")]
    out = DATA / f"{name}-g25"
    out.mkdir(exist_ok=True)
    groups, cur = [], []
    for r in rows:
        if cur and sum(c["duration"] for c in cur) + r["duration"] > TARGET:
            groups.append(cur)
            cur = []
        cur.append(r)
    if cur:
        groups.append(cur)
    res = []
    for i, g in enumerate(groups):
        parts = []
        for r in g:
            a, sr = sf.read(r["audio"], dtype="int16")
            parts += [a, GAP]
        wav = out / f"{name}-g25_{i:03d}.wav"
        sf.write(wav, np.concatenate(parts[:-1]), 16000, subtype="PCM_16")
        res.append({"id": wav.stem, "audio": str(wav.resolve()), "text": " ".join(r["text"] for r in g),
                    "lang": g[0]["lang"], "dialect": g[0]["dialect"],
                    "duration": round(sf.info(str(wav)).duration, 3)})
    with open(out / "manifest.jsonl", "w") as f:
        for r in res:
            f.write(json.dumps(r, ensure_ascii=False) + "\n")
    print(f"{name}-g25: {len(res)} segments from {len(rows)} clips")


if __name__ == "__main__":
    for n in sys.argv[1:]:
        group(n)
