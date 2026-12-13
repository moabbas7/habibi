"""Benchmark one ASR model on one test set.

    uv run python bench.py <model> <set> [<set> ...]

Each run happens in a child process wrapped by /usr/bin/time -l, so the
peak memory reported is the whole engine process (model load included).
Writes results/<model>__<set>.json (metrics) and results/raw/... (hypotheses).

Metrics
  RTF       wall-clock processing time / audio duration (lower is better; <1 = faster than real time)
  RTF_warm  same, excluding one-off model load time
  peak_rss  maximum resident set size of the engine process (MB)
  footprint macOS "peak memory footprint" (includes GPU/Metal allocations on unified memory)
  WER/CER   after textnorm.normalize(), corpus-level (jiwer)
"""
import json
import re
import shutil
import subprocess
import sys
import threading
import time
from pathlib import Path

import jiwer

import guard

from models import MODELS
from textnorm import normalize, skeleton

HERE = Path(__file__).parent
DATA = HERE / "data"
RES = HERE / "results"
RAW = RES / "raw"


def load_manifest(name):
    with open(DATA / name / "manifest.jsonl") as f:
        return [json.loads(l) for l in f]


class DaemonPeak(threading.Thread):
    """Polls system processes matching a pattern (e.g. Apple's speech daemons,
    which do the real work for SFSpeechRecognizer/SpeechAnalyzer) and keeps
    their peak combined RSS, so Apple engines are not under-reported."""
    def __init__(self, pattern):
        super().__init__(daemon=True)
        self.rx, self.peak, self.names, self.stop = re.compile(pattern, re.I), 0, set(), False

    def run(self):
        while not self.stop:
            out = subprocess.run(["ps", "-axo", "rss=,comm="], capture_output=True, text=True).stdout
            tot = 0
            for line in out.splitlines():
                rss, _, comm = line.strip().partition(" ")
                if self.rx.search(comm) and "apple-asr" not in comm and "apple-notes" not in comm:
                    tot += int(rss)
                    self.names.add(comm.rsplit("/", 1)[-1])
            self.peak = max(self.peak, tot)
            time.sleep(0.5)


def run_timed(cmd, daemon_pattern=None, **kw):
    mon = DaemonPeak(daemon_pattern) if daemon_pattern else None
    if mon:
        mon.start()
    t0 = time.perf_counter()
    p = guard.run(["/usr/bin/time", "-l", *cmd], **kw)   # stops cleanly on disk/memory limits
    wall = time.perf_counter() - t0
    if mon:
        mon.stop = True
        p.daemon_mb = mon.peak / 1024
        p.daemon_names = sorted(mon.names)
    err = p.stderr
    rss = re.search(r"(\d+)\s+maximum resident set size", err)
    fp = re.search(r"(\d+)\s+peak memory footprint", err)
    return p, wall, (int(rss.group(1)) / 2**20 if rss else None), (int(fp.group(1)) / 2**20 if fp else None)


def score(rows, hyps, lang):
    refs, outs = [], []
    for r in rows:
        ref = normalize(r["text"], lang)
        if not ref:
            continue
        refs.append(r["text"])
        outs.append(hyps.get(r["id"], {}).get("text", ""))
    nr = [normalize(x, lang) for x in refs]
    nh = [normalize(x, lang) for x in outs]
    m = {"wer": round(100 * jiwer.wer(nr, nh), 1), "cer": round(100 * jiwer.cer(nr, nh), 1)}
    if lang in ("hi", "hi-en"):   # script-agnostic score too (romanized / mixed-script output)
        sr, sh = [skeleton(x) or "-" for x in refs], [skeleton(x) for x in outs]
        m["skel_wer"] = round(100 * jiwer.wer(sr, sh), 1)
        m["skel_cer"] = round(100 * jiwer.cer(sr, sh), 1)
    return m


def rescore():
    """Recompute accuracy metrics for every finished run from saved hypotheses."""
    for f in sorted(RES.glob("*__*.json")):
        res = json.loads(f.read_text())
        hf = RAW / f"{res['model']}__{res['set']}.jsonl"
        if "error" in res or not hf.exists():
            continue
        hyps = {json.loads(l)["id"]: json.loads(l) for l in open(hf)}
        res.update(score(load_manifest(res["set"]), hyps, res["lang"]))
        f.write_text(json.dumps(res, ensure_ascii=False, indent=1))


def bench(model_name, set_name):
    spec = MODELS[model_name]
    rows = load_manifest(set_name)
    if spec.get("lang_filter") and not any(rows[0]["lang"].startswith(l) for l in spec["lang_filter"]):
        print(f"skip {model_name} on {set_name}: language not supported by model")
        return
    RAW.mkdir(parents=True, exist_ok=True)
    hyp_file = RAW / f"{model_name}__{set_name}.jsonl"
    manifest = DATA / set_name / "manifest.jsonl"
    lang = rows[0]["lang"]

    cmd, post = spec["build"](manifest, hyp_file, lang)
    try:
        p, wall, rss, fp = run_timed(cmd, spec.get("daemon_pattern"))
    except guard.MemoryCapExceeded as e:
        res = {"model": model_name, "set": set_name, "lang": lang,
               "error": f"not measured yet, needs a machine with more free memory ({e})",
               "runtime": spec["runtime"], "licence": spec["licence"]}
        (RES / f"{model_name}__{set_name}.json").write_text(json.dumps(res, ensure_ascii=False, indent=1))
        print("SKIPPED", json.dumps(res, ensure_ascii=False))
        return res
    if p.returncode != 0:
        msg = (p.stderr.strip().splitlines() or ["?"])
        msg = next((l for l in msg if "error" in l.lower() or "fatal" in l.lower()), msg[-1])
        res = {"model": model_name, "set": set_name, "lang": lang, "error": msg[-300:],
               "runtime": spec["runtime"], "licence": spec["licence"]}
        (RES / f"{model_name}__{set_name}.json").write_text(json.dumps(res, ensure_ascii=False, indent=1))
        print("FAILED", json.dumps(res, ensure_ascii=False))
        return res
    load_s = post(p, rows, hyp_file) if post else None

    hyps = {}
    with open(hyp_file) as f:
        for l in f:
            r = json.loads(l)
            hyps[r["id"]] = r
    if load_s is None:
        load_s = next(iter(hyps.values())).get("load_s", 0.0)
    metrics = score(rows, hyps, lang)
    audio = sum(r["duration"] for r in rows)
    res = {
        "model": model_name, "set": set_name, "lang": lang, "clips": len(rows),
        "audio_s": round(audio, 1), "wall_s": round(wall, 2), "load_s": round(load_s, 2),
        "rtf": round(wall / audio, 3), "rtf_warm": round((wall - load_s) / audio, 3),
        "peak_rss_mb": round(rss) if rss else None,
        "footprint_mb": round(fp) if fp else None,
        **metrics,
        "daemon_peak_mb": round(p.daemon_mb) if hasattr(p, "daemon_mb") else None,
        "daemons": getattr(p, "daemon_names", None),
        "disk_mb": spec.get("disk_mb"), "runtime": spec["runtime"], "licence": spec["licence"],
        "note": spec.get("note", ""),
    }
    out = RES / f"{model_name}__{set_name}.json"
    out.write_text(json.dumps(res, ensure_ascii=False, indent=1))
    print(json.dumps(res, ensure_ascii=False))
    return res


if __name__ == "__main__":
    if sys.argv[1:] == ["--rescore"]:
        rescore()
        raise SystemExit
    m, *sets = sys.argv[1:]
    guard.preflight(f"bench {m}")
    for s in sets:
        bench(m, s)
