"""Run every registered model on every fetched test set it supports, one engine at a time.

    uv run python run_matrix.py [model ...]        (FORCE=1 to redo finished runs)

Holds the single-heavy-job lock for the whole matrix and stops on any safety
limit (guard.py). Short-clip sets are benchmarked through their ~25 s grouped
version (make_grouped.py) when one exists.
"""
import os
import sys

import guard
from bench import DATA, RES, bench
from models import MODELS

DEFAULT = ["whisper-turbo-q5", "whisper-turbo-ar-dialectal-q5", "parakeet-v2-int8", "cohere-nano-int8",
           "nemotron-stream-560ms-int8", "omnilingual-300m-int8", "qwen3-asr-0.6b-int8",
           "indicconformer-int8", "hinglish-swift-int8", "apple-sf", "apple-sf-hinglish-translit"]


def main(models):
    guard.preflight("run_matrix " + " ".join(models))
    sets = sorted(p.name for p in DATA.iterdir() if (p / "manifest.jsonl").exists()
                  and (p / "manifest.jsonl").stat().st_size and not (DATA / f"{p.name}-g25").exists())
    for m in models:
        if m not in MODELS:
            print("unknown model", m)
            continue
        for s in sets:
            if (RES / f"{m}__{s}.json").exists() and not os.environ.get("FORCE"):
                continue
            guard.check()
            print(f"=== {m} on {s}", flush=True)
            bench(m, s)
    os.system(f"{sys.executable} summarize.py > /dev/null")


if __name__ == "__main__":
    main(sys.argv[1:] or DEFAULT)
