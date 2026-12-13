"""Meeting-notes test: small local LLMs (llama.cpp) and Apple Foundation Models.

    uv run python notes_bench.py <llm> [<llm> ...]

For each transcript in notes_data/ (Hinglish, Egyptian Arabic+English,
Tamil+English; written for this test, with an answer key of planted decisions
and to-dos) the model writes notes twice: in English, and in the meeting's own
language. Records prompt/generation speed and the engine's peak memory, saves
outputs to results/notes/ and auto-checks to-do recall (owner named).
The outputs are also read and graded by hand in docs/research.md.
"""
import json
import re
import signal
import subprocess
import sys
import time
import urllib.request
from pathlib import Path

import guard

HERE = Path(__file__).parent
ND = HERE / "notes_data"
OUT = HERE / "results" / "notes"
GG = HERE / "models" / "llm"

LLMS = {
    # name: (gguf file in models/llm, licence, extra llama-server args)
    "qwen3.5-4b-q4": ("Qwen3.5-4B-Q4_K_M.gguf", "Apache-2.0", ["--reasoning-budget", "0"]),
    "gemma4-e2b-q4": ("gemma-4-E2B-it-Q4_K_M.gguf", "Apache-2.0", []),
    "gemma4-e4b-q4": ("gemma-4-E4B-it-Q4_K_M.gguf", "Apache-2.0", []),
    "jais3-3.7b-q4": ("Jais-3-3.7B-Q4_K_M.gguf", "Apache-2.0", []),
    "qwen3.5-2b-q4": ("Qwen3.5-2B-Q4_K_M.gguf", "Apache-2.0", ["--reasoning-budget", "0"]),
    "qwen3-1.7b-q4": ("Qwen3-1.7B-Q4_K_M.gguf", "Apache-2.0", ["--reasoning-budget", "0"]),
}

TRANSCRIPTS = {
    "hinglish": ("Hinglish (romanized Hindi-English mix, as the speakers used)", "hinglish"),
    "arabic_egy_en": ("Egyptian Arabic, in Arabic script, keeping English technical words as spoken", "arabic"),
    "tamil_en": ("Tamil in Tamil script, keeping English words as spoken", "tamil"),
}

SYSTEM = "You are a careful assistant that writes accurate meeting notes. Never invent facts."
TASK = """Write meeting notes for the transcript below, in {lang}.
Use exactly these Markdown sections:
## Summary
(3-5 sentences)
## Decisions
(bullet list)
## Action items
(bullet list, each as: owner - task - due date)

Transcript:
{text}"""


def prompt_for(name, english):
    lang = "English" if english else TRANSCRIPTS[name][0]
    return TASK.format(lang=lang, text=(ND / f"{name}.txt").read_text())


def score(name, notes):
    """Fraction of planted to-dos whose owner is named in the Action items section (rough; graded by hand too)."""
    key = json.loads((ND / f"{name}.key.json").read_text())
    sec = notes.split("## Action items", 1)[-1] if "## Action items" in notes else notes
    sec_l = sec.lower()
    hits = 0
    for owner, _task, due in key["todos"]:
        owners = [o.strip().lower() for o in owner.split("/")]
        ok_owner = any(o in sec_l for o in owners)
        hits += ok_owner
    return round(hits / len(key["todos"]), 2)


def chat(port, prompt):
    body = json.dumps({"messages": [{"role": "system", "content": SYSTEM},
                                    {"role": "user", "content": prompt}],
                       "temperature": 0.2, "max_tokens": 900}).encode()
    req = urllib.request.Request(f"http://127.0.0.1:{port}/v1/chat/completions", body,
                                 {"Content-Type": "application/json"})
    t = time.perf_counter()
    r = json.loads(urllib.request.urlopen(req, timeout=900).read())
    wall = time.perf_counter() - t
    tm = r.get("timings", {})
    return r["choices"][0]["message"]["content"], wall, tm


def run_llama(name):
    gguf, lic, extra = LLMS[name]
    port = 8089
    cmd = ["/usr/bin/time", "-l", "llama-server", "-m", str(GG / gguf), "--port", str(port),
           "-c", "4096", "-ngl", "99", "--no-webui", "--jinja", *extra]
    t0 = time.perf_counter()
    srv = subprocess.Popen(cmd, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True,
                           errors="replace", start_new_session=True)
    while True:
        try:
            urllib.request.urlopen(f"http://127.0.0.1:{port}/health", timeout=2)
            break
        except Exception:
            if srv.poll() is not None:
                raise SystemExit(srv.stderr.read()[-2000:])
            time.sleep(0.5)
    load_s = time.perf_counter() - t0
    results = []
    breach = []

    capped = []

    def watch():   # stop the server if disk/memory limits or the per-job memory cap are hit
        while srv.poll() is None:
            mb = guard.group_rss_mb(srv.pid)
            if mb > guard.MAX_JOB_MB:
                capped.append(mb)
                breach.append("cap")
                srv.send_signal(signal.SIGINT)
                return
            r = guard.problem()
            if r:
                breach.append(r)
                srv.send_signal(signal.SIGINT)
                return
            time.sleep(1)
    import threading
    threading.Thread(target=watch, daemon=True).start()
    try:
        for t in TRANSCRIPTS:
            for english in (True, False):
                if breach:
                    break
                try:
                    text, wall, tm = chat(port, prompt_for(t, english))
                except Exception:
                    if breach:
                        break
                    raise
                text = re.sub(r"<think>.*?</think>", "", text, flags=re.S).strip()
                tag = f"{name}__{t}__{'en' if english else 'native'}"
                (OUT / f"{tag}.md").write_text(text)
                results.append({"llm": name, "transcript": t, "out_lang": "en" if english else "native",
                                "wall_s": round(wall, 1),
                                "prompt_tok_s": round(tm.get("prompt_per_second", 0), 1),
                                "gen_tok_s": round(tm.get("predicted_per_second", 0), 1),
                                "gen_tokens": tm.get("predicted_n"),
                                "todo_owner_recall": score(t, text)})
                print(json.dumps(results[-1], ensure_ascii=False))
    finally:
        srv.send_signal(signal.SIGINT)
        err = srv.communicate(timeout=60)[1]
    if capped:
        summary = {"llm": name, "gguf": gguf, "licence": lic,
                   "error": f"not measured yet, needs a machine with more free memory "
                            f"(needs more than {guard.MAX_JOB_MB:.0f} MB, stopped at {capped[0]:.0f} MB)"}
        (OUT / f"{name}__summary.json").write_text(json.dumps(summary, indent=1))
        print("SKIPPED", summary)
        return
    if breach:
        guard.stop(breach[0])
    rss = re.search(r"(\d+)\s+maximum resident set size", err)
    fp = re.search(r"(\d+)\s+peak memory footprint", err)
    summary = {"llm": name, "gguf": gguf, "licence": lic, "load_s": round(load_s, 1),
               "disk_mb": round((GG / gguf).stat().st_size / 2**20),
               "peak_rss_mb": round(int(rss.group(1)) / 2**20) if rss else None,
               "footprint_mb": round(int(fp.group(1)) / 2**20) if fp else None,
               "runs": results}
    (OUT / f"{name}__summary.json").write_text(json.dumps(summary, ensure_ascii=False, indent=1))
    print(json.dumps({k: v for k, v in summary.items() if k != "runs"}))


def run_apple():
    """Apple Foundation Models through research/apple/bin/apple-notes (macOS 26 SDK needed)."""
    exe = HERE / "apple" / "bin" / "apple-notes.app" / "Contents" / "MacOS" / "apple-notes"
    results = []
    peak_rss = peak_fp = 0
    for t in TRANSCRIPTS:
        for english in (True, False):
            pf = OUT / "_prompt.txt"
            pf.write_text(SYSTEM + "\n\n" + prompt_for(t, english))
            t0 = time.perf_counter()
            p = subprocess.run(["/usr/bin/time", "-l", str(exe), str(pf)], capture_output=True, text=True)
            wall = time.perf_counter() - t0
            rss = re.search(r"(\d+)\s+maximum resident set size", p.stderr)
            fp = re.search(r"(\d+)\s+peak memory footprint", p.stderr)
            peak_rss = max(peak_rss, int(rss.group(1)) if rss else 0)
            peak_fp = max(peak_fp, int(fp.group(1)) if fp else 0)
            text = p.stdout.strip() if p.returncode == 0 else f"ERROR: {p.stderr.strip().splitlines()[0] if p.stderr.strip() else p.returncode}"
            tag = f"apple-fm__{t}__{'en' if english else 'native'}"
            (OUT / f"{tag}.md").write_text(text)
            results.append({"llm": "apple-fm", "transcript": t, "out_lang": "en" if english else "native",
                            "wall_s": round(wall, 1), "ok": p.returncode == 0,
                            "todo_owner_recall": score(t, text) if p.returncode == 0 else None})
            print(json.dumps(results[-1], ensure_ascii=False))
    (OUT / "_prompt.txt").unlink(missing_ok=True)
    summary = {"llm": "apple-fm", "licence": "macOS system API (Apple Intelligence)", "disk_mb": 0,
               "peak_rss_mb": round(peak_rss / 2**20), "footprint_mb": round(peak_fp / 2**20),
               "note": "inference runs in a system process; client RSS under-reports memory",
               "runs": results}
    (OUT / "apple-fm__summary.json").write_text(json.dumps(summary, ensure_ascii=False, indent=1))


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    guard.preflight("notes_bench " + " ".join(sys.argv[1:]))
    for n in sys.argv[1:]:
        run_apple() if n == "apple-fm" else run_llama(n)
