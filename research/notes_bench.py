"""Meeting-notes test: small local LLMs (llama.cpp) and Apple Foundation Models.

    uv run python notes_bench.py <llm> [<llm> ...]

For each transcript in notes_data/ (Hinglish, Egyptian Arabic+English,
Tamil+English; written for this test, with an answer key of planted decisions
and to-dos) the model writes notes twice: in English, and in the meeting's own
language. Records prompt/generation speed and the engine's peak memory, saves
outputs to results/notes/ and auto-checks to-do recall (owner named).
The outputs are also read and graded by hand in docs/research.md.

    uv run python notes_bench.py --recheck                  apply the output check to saved runs
    uv run python notes_bench.py --out DIR --only arabic_egy_en <llm>   test run, nothing committed is touched

Output check (permanent): only the final answer (`content`) is saved and scored. A run
whose answer is empty is recorded as "not measured: empty output"; a run that stopped at
the token limit (finish_reason "length") as "not measured: cut off". Neither gets a score.
Thinking models' reasoning (`reasoning_content`) is kept apart in results/raw/notes/.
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
RAW = HERE / "results" / "raw" / "notes"
OUT = HERE / "results" / "notes"
GG = HERE / "models" / "llm"

NO_THINK = {"enable_thinking": False}
LLMS = {
    # name: (gguf file in models/llm, licence, extra llama-server args, chat-template kwargs)
    # Qwen and Gemma templates switch thinking off with enable_thinking=false (Gemma 4's default);
    # --reasoning-budget 0 also tells llama-server to end any thinking block at once.
    "qwen3.5-4b-q4": ("Qwen3.5-4B-Q4_K_M.gguf", "Apache-2.0", ["--reasoning-budget", "0"], NO_THINK),
    "gemma4-e2b-q4": ("gemma-4-E2B-it-Q4_K_M.gguf", "Apache-2.0", ["--reasoning-budget", "0"], NO_THINK),
    "gemma4-e4b-q4": ("gemma-4-E4B-it-Q4_K_M.gguf", "Apache-2.0", ["--reasoning-budget", "0"], NO_THINK),
    # Jais-3 ALWAYS thinks: its template opens <ifm|think> on every reply (reasoning_effort high /
    # medium / low, default high; the card asks for 32k output tokens). There is no off switch, so
    # it gets the shortest effort ("low" = <ifm|think_faster>) and room to finish (see LIMITS).
    "jais3-3.7b-q4": ("Jais-3-3.7B-Q4_K_M.gguf", "Apache-2.0", [], {"reasoning_effort": "low"}),
    "qwen3.5-2b-q4": ("Qwen3.5-2B-Q4_K_M.gguf", "Apache-2.0", ["--reasoning-budget", "0"], NO_THINK),
    "qwen3-1.7b-q4": ("Qwen3-1.7B-Q4_K_M.gguf", "Apache-2.0", ["--reasoning-budget", "0"], NO_THINK),
}
# (context size, max new tokens incl. any reasoning). Notes need ~300-900 tokens; prompts are < 1.5k.
LIMITS = {"jais3-3.7b-q4": (16384, 12288)}
DEFAULT_LIMITS = (4096, 2048)
OLD_MAX_TOKENS = 900   # limit used before finish_reason was recorded (runs up to 13 Dec 2026)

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


def clean(text):
    """Drop thinking that leaked into the answer: closed <think> blocks and a stray leading </think>."""
    text = re.sub(r"<think>.*?</think>", "", text or "", flags=re.S)
    if "</think>" in text and "<think>" not in text:
        text = text.split("</think>", 1)[1]
    return text.strip()


def check(text, finish_reason=None, gen_tokens=None, max_tokens=None):
    """None if the answer can be scored, else the reason it is not measured."""
    if not text.strip():
        return "not measured: empty output"
    if finish_reason == "length" or (finish_reason is None and max_tokens and gen_tokens and gen_tokens >= max_tokens):
        return "not measured: cut off"
    return None


def chat(port, prompt, max_tokens, template_kwargs):
    body = json.dumps({"messages": [{"role": "system", "content": SYSTEM},
                                    {"role": "user", "content": prompt}],
                       "temperature": 0.2, "max_tokens": max_tokens,
                       "chat_template_kwargs": template_kwargs}).encode()
    req = urllib.request.Request(f"http://127.0.0.1:{port}/v1/chat/completions", body,
                                 {"Content-Type": "application/json"})
    t = time.perf_counter()
    r = json.loads(urllib.request.urlopen(req, timeout=900).read())
    wall = time.perf_counter() - t
    tm = r.get("timings", {})
    ch = r["choices"][0]
    msg = ch["message"]
    return msg.get("content") or "", msg.get("reasoning_content") or "", ch.get("finish_reason"), wall, tm


def run_llama(name, out=None, only=None):
    out = out or OUT
    gguf, lic, extra, tkw = LLMS[name]
    ctx, max_tokens = LIMITS.get(name, DEFAULT_LIMITS)
    port = 8089
    cmd = ["/usr/bin/time", "-l", "llama-server", "-m", str(GG / gguf), "--port", str(port),
           "-c", str(ctx), "-ngl", "99", "--no-webui", "--jinja", *extra]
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
            if only and t not in only:
                continue
            for english in (True, False):
                if breach:
                    break
                try:
                    text, reasoning, finish, wall, tm = chat(port, prompt_for(t, english), max_tokens, tkw)
                except Exception:
                    if breach:
                        break
                    raise
                text = clean(text)
                tag = f"{name}__{t}__{'en' if english else 'native'}"
                (out / f"{tag}.md").write_text(text)
                if reasoning:
                    RAW.mkdir(parents=True, exist_ok=True)
                    (RAW / f"{tag}.reasoning.txt").write_text(reasoning)
                err = check(text, finish)
                run = {"llm": name, "transcript": t, "out_lang": "en" if english else "native",
                       "wall_s": round(wall, 1),
                       "prompt_tokens": tm.get("prompt_n"),
                       "prompt_tok_s": round(tm.get("prompt_per_second", 0), 1),
                       "gen_tok_s": round(tm.get("predicted_per_second", 0), 1),
                       "gen_tokens": tm.get("predicted_n"), "max_tokens": max_tokens,
                       "finish_reason": finish, "reasoning_chars": len(reasoning)}
                run.update({"error": err} if err else {"todo_owner_recall": score(t, text)})
                results.append(run)
                print(json.dumps(results[-1], ensure_ascii=False))
    finally:
        srv.send_signal(signal.SIGINT)
        err = srv.communicate(timeout=60)[1]
    if capped:
        summary = {"llm": name, "gguf": gguf, "licence": lic,
                   "error": f"not measured yet, needs a machine with more free memory "
                            f"(needs more than {guard.MAX_JOB_MB:.0f} MB, stopped at {capped[0]:.0f} MB)"}
        (out / f"{name}__summary.json").write_text(json.dumps(summary, indent=1))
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
               "ctx": ctx, "template_kwargs": tkw, "runs": results}
    (out / f"{name}__summary.json").write_text(json.dumps(summary, ensure_ascii=False, indent=1))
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


def recheck():
    """Apply the output check to saved runs (empty answer, or stopped at the token limit)."""
    for f in sorted(OUT.glob("*__summary.json")):
        s = json.loads(f.read_text())
        changed = False
        for r in s.get("runs", []):
            if "error" in r or r.get("ok") is False:
                continue
            md = OUT / f"{r['llm']}__{r['transcript']}__{r['out_lang']}.md"
            err = check(md.read_text() if md.exists() else "", r.get("finish_reason"), r.get("gen_tokens"),
                        r.get("max_tokens", OLD_MAX_TOKENS))
            if err:
                r.pop("todo_owner_recall", None)
                r["error"] = err
                changed = True
                print(f"{md.stem}: {err}")
        if changed:
            f.write_text(json.dumps(s, ensure_ascii=False, indent=1))


if __name__ == "__main__":
    args = sys.argv[1:]
    if args == ["--recheck"]:
        recheck()
        raise SystemExit
    out, only = OUT, None
    while args and args[0].startswith("--"):
        flag, val, *args = args
        if flag == "--out":
            out = Path(val)
        elif flag == "--only":
            only = val.split(",")
        else:
            raise SystemExit(f"unknown option {flag}")
    out.mkdir(parents=True, exist_ok=True)
    guard.preflight("notes_bench " + " ".join(sys.argv[1:]))
    for n in args:
        run_apple() if n == "apple-fm" else run_llama(n, out, only)
