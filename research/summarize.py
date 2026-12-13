"""Collect results/*.json into results/summary.csv and results/summary.md.

    uv run python summarize.py
"""
import csv
import json
from pathlib import Path

RES = Path(__file__).parent / "results"
COLS = ["set", "model", "wer", "cer", "skel_wer", "skel_cer", "rtf", "rtf_warm", "peak_rss_mb", "footprint_mb",
        "daemon_peak_mb", "disk_mb", "licence", "runtime", "clips", "audio_s", "error"]


def main():
    rows = []
    for f in sorted(RES.glob("*__*.json")):
        r = json.loads(f.read_text())
        rows.append({c: r.get(c, "") for c in COLS})
    rows.sort(key=lambda r: (r["set"], r["wer"] if isinstance(r["wer"], (int, float)) else 999))
    with open(RES / "summary.csv", "w", newline="") as f:
        w = csv.DictWriter(f, COLS)
        w.writeheader()
        w.writerows(rows)
    out = []
    for s in sorted({r["set"] for r in rows}):
        out.append(f"\n### {s}\n")
        skel = s.startswith("hinglish")
        out.append(("| Model | WER % | CER % | skeleton WER/CER % |" if skel else "| Model | WER % | CER % |") + " RTF | Peak mem MB (RSS / footprint / daemon) | Disk MB | Licence | Runtime |")
        out.append("|---" * (9 if skel else 8) + "|")
        for r in rows:
            if r["set"] != s:
                continue
            if r["error"]:
                out.append(f"| {r['model']} |" + " — |" * (6 if skel else 5) + f" {r['licence']} | {r['runtime']} — **not run: {r['error']}** |")
                continue
            mem = " / ".join(str(r[k]) if r[k] not in ("", None) else "–"
                             for k in ("peak_rss_mb", "footprint_mb", "daemon_peak_mb"))
            sk = f" {r['skel_wer']} / {r['skel_cer']} |" if skel else ""
            out.append(f"| {r['model']} | {r['wer']} | {r['cer']} |{sk} {r['rtf']} | {mem} | "
                       f"{r['disk_mb']} | {r['licence']} | {r['runtime']} |")
    (RES / "summary.md").write_text("\n".join(out) + "\n")
    print("\n".join(out))


if __name__ == "__main__":
    main()
