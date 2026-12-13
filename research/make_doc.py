"""Regenerate the measured-results sections of docs/research.md from research/results/.

    uv run python make_doc.py

Only text between <!-- BEGIN:name --> and <!-- END:name --> markers is replaced,
so the written analysis around the tables is kept. Sections:
asr-accuracy, asr-speed, lid, notes, not-measured.
"""
import json
import re
import statistics
from pathlib import Path

HERE = Path(__file__).parent
RES = HERE / "results"
DOC = HERE.parent / "docs" / "research.md"

SET_LABEL = {
    "en-libri": "English (LibriSpeech)",
    "hi-fleurs": "Hindi (FLEURS, read)", "hi-indicvoices": "Hindi (IndicVoices, natural)",
    "kn-fleurs": "Kannada (FLEURS)", "kn-indicvoices": "Kannada (IndicVoices)",
    "ta-fleurs": "Tamil (FLEURS)", "ta-indicvoices": "Tamil (IndicVoices)",
    "hinglish-mucs-g25": "Hinglish (MUCS, code-mixed)",
    "ar-fleurs": "MSA (FLEURS, read)",
    "ar-egy-casa-g25": "Egyptian (Casablanca)", "ar-uae-casa-g25": "Gulf, Emirati (Casablanca)",
    "ar-sau-lahg": "Gulf, Saudi (lahgtna)*", "ar-jor-casa-g25": "Levantine, Jordan (Casablanca)",
    "ar-irq-lahg": "Iraqi (lahgtna)*", "ar-mor-casa-g25": "Maghrebi, Morocco (Casablanca)",
    "ar-yem-lahg": "Yemeni (lahgtna)*", "ar-sud-lahg": "Sudanese (lahgtna)*",
}
GROUPS = {
    "English": ["en-libri"],
    "Indian languages": ["hi-fleurs", "hi-indicvoices", "kn-fleurs", "kn-indicvoices", "ta-fleurs", "ta-indicvoices"],
    "Code-mixed Hindi-English": ["hinglish-mucs-g25"],
    "Arabic": ["ar-fleurs", "ar-egy-casa-g25", "ar-uae-casa-g25", "ar-sau-lahg", "ar-jor-casa-g25",
               "ar-irq-lahg", "ar-mor-casa-g25", "ar-yem-lahg", "ar-sud-lahg"],
}
# Planned measurements that have no result file yet -> listed as not measured.
PLANNED = {
    "itflex-native": "Indic-Transcribe-Flex, official (native)",
    "itflex-mixed": "Indic-Transcribe-Flex, official (mixed script)",
    "itflex-romanized": "Indic-Transcribe-Flex, official (romanized)",
    "itflex-port-native": "Indic-Transcribe-Flex, Hub84 community 8-bit port (native)",
    "itflex-port-mixed": "Indic-Transcribe-Flex, Hub84 community 8-bit port (mixed)",
    "itflex-port-romanized": "Indic-Transcribe-Flex, Hub84 community 8-bit port (romanized)",
}
NOTES_PLANNED = ["qwen3-1.7b-q4", "qwen3.5-2b-q4", "qwen3.5-4b-q4", "gemma4-e2b-q4", "jais3-3.7b-q4"]
BIG = "not measured yet, needs a machine with more free memory (run research/big_memory_session.sh)"


def load():
    out = {}
    for f in RES.glob("*__*.json"):
        r = json.loads(f.read_text())
        out[(r["model"], r["set"])] = r
    return out


def cell(r):
    if r is None:
        return "–"
    if "error" in r:
        return "n/a"
    s = f"{r['wer']:.1f}"
    if r.get("skel_wer") is not None and r["set"].startswith("hinglish"):
        s += f" ({r['skel_wer']:.1f})"
    return s


def asr_accuracy(res):
    models = sorted({m for m, _ in res})
    out = ["WER % (lower is better), after normalisation (textnorm.py). Hinglish: plain WER, "
           "then the script-independent consonant-skeleton WER in brackets. "
           "n/a = not measured on this set; the reason is in section 8. * = lahgtna sets, in-domain for the "
           "oddadmix dialect fine-tune (`whisper-turbo-ar-dialectal-q5`), so its scores there are optimistic.", ""]
    for g, sets in GROUPS.items():
        sets = [s for s in sets if any((m, s) in res for m in models)]
        ms = [m for m in models if any((m, s) in res and "error" not in res[(m, s)] for s in sets)]
        if not sets or not ms:
            continue
        out += [f"**{g}**", "", "| Model | " + " | ".join(SET_LABEL.get(s, s) for s in sets) + " |",
                "|---" * (len(sets) + 1) + "|"]
        for m in ms:
            out.append(f"| {m} | " + " | ".join(cell(res.get((m, s))) for s in sets) + " |")
        out.append("")
    return "\n".join(out)


def asr_speed(res):
    by = {}
    for (m, s), r in res.items():
        if "error" not in r:
            by.setdefault(m, []).append(r)
    out = ["Per engine, across every set it ran: median real-time factor (processing time ÷ audio "
           "length, includes model load; < 1 is faster than real time), peak memory of the engine "
           "process (RSS / macOS footprint, MB; Apple: plus its system speech service), disk size, "
           "licence and runtime.", "",
           "| Model | Median RTF | RTF range | Peak RSS MB | Peak footprint MB | Disk MB | Licence | Runtime |",
           "|---|---|---|---|---|---|---|---|"]
    for m in sorted(by):
        rs = by[m]
        rtf = [r["rtf"] for r in rs]
        rss = max((r.get("peak_rss_mb") or 0) for r in rs)
        fp = max((r.get("footprint_mb") or 0) for r in rs)
        dm = max((r.get("daemon_peak_mb") or 0) for r in rs)
        mem_fp = f"{fp}" + (f" (+{dm} system service)" if dm else "")
        out.append(f"| {m} | {statistics.median(rtf):.2f} | {min(rtf):.2f}–{max(rtf):.2f} | {rss} | {mem_fp} | "
                   f"{rs[0].get('disk_mb')} | {rs[0]['licence']} | {rs[0]['runtime']} |")
    return "\n".join(out)


def lid():
    files = sorted((RES / "lid").glob("*.json")) if (RES / "lid").exists() else []
    if not files:
        return "_No language-ID results yet._"
    sets = [s for g in GROUPS.values() for s in g]
    out = ["Accuracy on the first 15 clips of each set (hinglish counts hi or en as correct). "
           "Cell = accuracy, then the most common predicted labels.", "",
           "| LID model | Set | Accuracy | Predicted labels | Seconds per clip |", "|---|---|---|---|---|"]
    for f in files:
        r = json.loads(f.read_text())
        for s in sets:
            # LID uses the original short clips (3-7 s, like real VAD segments) where they exist
            v = r["sets"].get(s.replace("-g25", "")) or r["sets"].get(s)
            if v:
                top = ", ".join(f"{k}×{n}" for k, n in list(v["predicted"].items())[:3])
                out.append(f"| {r['model']} | {SET_LABEL.get(s, s)} | {v['accuracy']:.2f} | {top} | {v['sec_per_clip']} |")
    return "\n".join(out)


def notes():
    nd = RES / "notes"
    out = ["Three meeting transcripts written for this test (Hinglish; Egyptian Arabic with English; "
           "Tamil with English), each with planted decisions and to-dos. Each model wrote notes in "
           "English and in the meeting's own language. *Owner recall* = share of planted to-dos whose "
           "owner appears under Action items (automatic, rough), over the runs that produced a complete answer; "
           "quality is graded by hand in the text. A run with an empty answer, or one that stopped at the "
           "token limit, is not scored (Status column).", "",
           "| Model | Licence | Disk MB | Peak RSS / footprint MB | Gen tok/s (median) | Owner recall EN / native (mean) | Status |",
           "|---|---|---|---|---|---|---|"]
    for m in NOTES_PLANNED + ["apple-fm"]:
        f = nd / f"{m}__summary.json"
        if not f.exists():
            status = ("not measured yet, needs macOS 26 SDK (Command Line Tools 26.x); planned as a later check"
                      if m == "apple-fm" else BIG)
            out.append(f"| {m} | | | | | | {status} |")
            continue
        r = json.loads(f.read_text())
        if "error" in r:
            out.append(f"| {m} | {r.get('licence', '')} | | | | | {r['error']} |")
            continue
        runs = r["runs"]
        ok = [x for x in runs if "error" not in x and x.get("todo_owner_recall") is not None]
        bad = [x for x in runs if x not in ok]
        tok = statistics.median([x["gen_tok_s"] for x in runs if x.get("gen_tok_s")] or [0])

        def mean(lang):
            v = [x["todo_owner_recall"] for x in ok if x["out_lang"] == lang]
            return f"{statistics.mean(v):.2f}" if v else "–"
        reasons = sorted({x.get("error", "failed").replace("not measured: ", "") for x in bad})
        if not ok:
            status = f"not measured: {' / '.join(reasons)} on all {len(runs)} runs"
        elif bad:
            status = f"measured; {len(bad)} of {len(runs)} runs not scored ({' / '.join(reasons)})"
        else:
            status = "measured"
        out.append(f"| {m} | {r['licence']} | {r.get('disk_mb')} | {r.get('peak_rss_mb')} / {r.get('footprint_mb')} | "
                   f"{tok:.1f} | {mean('en')} / {mean('native')} | {status} |")
    return "\n".join(out)


def canon(err):
    e = err.split("Fatal error: ")[-1]
    if "more free memory" in e:
        return "needs more than 1.5 GB at once (stopped by the per-job cap)"
    if "empty output" in e:
        return "not measured: empty output (the engine ran but returned no text on any clip, so no score)"
    if "no SFSpeechRecognizer" in e:
        return "Apple has no recognizer for this language"
    if "on-device recognition not available" in e:
        return "Apple's recognizer for this language is not available offline on this Mac (would send audio to Apple)"
    return e


def not_measured(res):
    out = []
    for m, label in PLANNED.items():
        if not any(k[0] == m and "error" not in v for k, v in res.items()):
            why = sorted({canon(v["error"]) for k, v in res.items() if k[0] == m}) or [BIG]
            out.append(f"- **{label}** (`{m}`): {'; '.join(why)}.")
    errs = {}
    for (m, s), r in res.items():
        if "error" in r and m not in PLANNED:
            e = canon(r["error"])
            errs.setdefault((m, e), []).append(SET_LABEL.get(s, s))
    order = [s for g in GROUPS.values() for s in g]
    for (m, e), sets in sorted(errs.items()):
        sets.sort(key=lambda x: next((i for i, k in enumerate(order) if SET_LABEL.get(k) == x), 99))
        out.append(f"- `{m}`: {e}. Sets: {'; '.join(sets)}.")
    out.append("- Apple SpeechAnalyzer / SpeechTranscriber / DictationTranscriber and Apple Foundation "
               "Models: not measured yet, planned as a later check (needs the macOS 26 SDK from "
               "Command Line Tools 26.x, which was not installed).")
    return "\n".join(out)


def main():
    doc = DOC.read_text()
    res = load()
    parts = {"asr-accuracy": asr_accuracy(res), "asr-speed": asr_speed(res), "lid": lid(),
             "notes": notes(), "not-measured": not_measured(res)}
    for name, body in parts.items():
        pat = re.compile(rf"(<!-- BEGIN:{name} -->)(.*?)(<!-- END:{name} -->)", re.S)
        if not pat.search(doc):
            raise SystemExit(f"marker {name} missing in {DOC}")
        doc = pat.sub(lambda m: f"{m.group(1)}\n{body}\n{m.group(3)}", doc)
    DOC.write_text(doc)
    print("updated", DOC)


if __name__ == "__main__":
    main()
