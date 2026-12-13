"""Spoken language identification test: what language does each LID model
think each test clip is in? Needed to route audio to the right ASR model.

    uv run python lid_bench.py whisper-turbo-lid [whisper-base-lid ...]

Writes results/lid/<model>.json with per-set accuracy and confusion counts.
Expected label per set = the set's lang ("hi-en" accepts hi or en).
"""
import json
import re
import subprocess
import sys
import time
from collections import Counter
from pathlib import Path

import guard

HERE = Path(__file__).parent
DATA = HERE / "data"
OUT = HERE / "results" / "lid"
M = HERE / "models"

LID = {
    "whisper-turbo-lid": ("whispercpp", "ggml-large-v3-turbo-q5_0.bin"),
    "whisper-base-lid": ("whispercpp", "ggml-base-q5_1.bin"),
}


def whisper_lid(model_file, wavs):
    # -dl: detect language and exit, one decoder pass on the first 30 s
    out = {}
    t = time.perf_counter()
    for w in wavs:
        p = guard.run(["whisper-cli", "-m", str(M / model_file), "-dl", "-l", "auto", "-t", "4", "-f", w])
        m = re.search(r"auto-detected language: (\w+) \(p = ([\d.]+)\)", p.stderr + p.stdout)
        out[w] = (m.group(1), float(m.group(2))) if m else ("?", 0.0)
    return out, time.perf_counter() - t


def main(models):
    guard.preflight("lid_bench " + " ".join(models))
    OUT.mkdir(parents=True, exist_ok=True)
    for name in models:
        kind, f = LID[name]
        res = {"model": name, "sets": {}}
        for s in sorted(p.name for p in DATA.iterdir() if (p / "manifest.jsonl").exists()):
            rows = [json.loads(l) for l in open(DATA / s / "manifest.jsonl")][:15]
            if not rows:
                continue
            want = rows[0]["lang"]
            ok_labels = {"hi", "en"} if want == "hi-en" else {want}
            pred, sec = whisper_lid(f, [r["audio"] for r in rows])
            labels = [pred[r["audio"]][0] for r in rows]
            acc = sum(l in ok_labels for l in labels) / len(labels)
            res["sets"][s] = {"expected": want, "accuracy": round(acc, 2),
                              "predicted": dict(Counter(labels).most_common()),
                              "sec_per_clip": round(sec / len(rows), 2)}
            print(name, s, res["sets"][s])
        (OUT / f"{name}.json").write_text(json.dumps(res, indent=1))


if __name__ == "__main__":
    main(sys.argv[1:])
