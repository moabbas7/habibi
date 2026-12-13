#!/bin/sh
# Shared by big_memory_session.sh and rerun_session.sh (sourced, not run). Each job runs through
# queue.sh (one heavy job at a time; disk and memory-pressure guards; one retry). A job the guard
# stops twice is recorded as "not measured: ran out of memory on this Mac"; a download that still
# fails after retries as "not measured: download failed"; both delete their downloads and the
# session goes on. A job whose results all exist from a successful run is skipped. Any other
# failure ends the session. finish_session regenerates the tables and prints a summary.
LOG=results/queue.log
OOM="not measured: ran out of memory on this Mac"
DLFAIL="not measured: download failed"
SKIP="skipped: already measured"

completed="" skipped="" oom="" dlfail="" failed="" notrun="" stop_rc=0

add() {  # list-variable, label
  eval "$1=\"\${$1:+\${$1}, }\$2\""
}

# results_py check - asr|notes model...   -> exit 0 if every result exists from a successful run
# results_py mark MSG asr|notes model...   -> write MSG as the result, never over a real measurement
results_py() {
  uv run python - "$@" <<'EOF'
import json, sys
from bench import DATA, RES, load_manifest
from models import MODELS
from notes_bench import LLMS, OUT


def measured(f):
    """A real measurement: no error, and (notes) every run produced a complete answer."""
    if not f.exists():
        return False
    r = json.loads(f.read_text())
    return "error" not in r and all("error" not in x for x in r.get("runs", []))


mode, MSG, kind, names = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4:]
check = mode == "check"
files = []
if kind == "notes":
    if not check:
        OUT.mkdir(parents=True, exist_ok=True)
    for n in names:
        f = OUT / f"{n}__summary.json"
        files.append(f)
        if not check and f.exists() and json.loads(f.read_text()).get("runs"):
            print("kept earlier partial result", f.name)   # never overwrite runs that were measured
        elif not check and not measured(f):
            gguf, lic = LLMS[n][:2]
            f.write_text(json.dumps({"llm": n, "gguf": gguf, "licence": lic, "error": MSG}, indent=1))
            print("marked", f.name)
else:
    sets = sorted(p.name for p in DATA.iterdir() if (p / "manifest.jsonl").exists()
                  and (p / "manifest.jsonl").stat().st_size and not (DATA / f"{p.name}-g25").exists())
    for m in names:
        spec = MODELS[m]
        for s in sets:
            lang = load_manifest(s)[0]["lang"]
            if spec.get("lang_filter") and not any(lang.startswith(l) for l in spec["lang_filter"]):
                continue
            f = RES / f"{m}__{s}.json"
            files.append(f)
            if not check and not measured(f):
                f.write_text(json.dumps({"model": m, "set": s, "lang": lang, "error": MSG,
                                         "runtime": spec["runtime"], "licence": spec["licence"]},
                                        ensure_ascii=False, indent=1))
                print("marked", f.name)
if check:
    sys.exit(0 if files and all(measured(f) for f in files) else 1)
EOF
}

# job "label" "asr|notes model..." "delete after success" "delete after out-of-memory" step...
job() {
  label=$1 mark=$2 clean_ok=$3 clean_oom=$4; shift 4
  # shellcheck disable=SC2086  # $mark is "kind model...", split on purpose
  if results_py check - $mark 2>/dev/null; then
    echo "=== $label: $SKIP"
    add skipped "$label"
    return
  fi
  if [ $stop_rc -ne 0 ]; then add notrun "$label"; return; fi
  echo "=== $label"
  ./queue.sh "$@"
  rc=$?
  if [ $rc -eq 0 ]; then
    ./queue.sh "$clean_ok"
    add completed "$label"
  elif [ $rc -eq 75 ] && tail -1 "$LOG" | grep -q "STOP: guard tripped twice"; then
    echo "$label: $OOM. Recording it and deleting its downloads." | tee -a "$LOG"
    # shellcheck disable=SC2086  # $mark is "kind model...", split on purpose
    results_py mark "$OOM" $mark >> "$LOG" 2>&1
    ./queue.sh "$clean_oom"
    add oom "$label"
  elif [ $rc -eq 69 ] && tail -1 "$LOG" | grep -q "STOP: ./get_model.sh .* failed (exit 69)"; then
    echo "$label: $DLFAIL. Recording it and deleting its downloads." | tee -a "$LOG"
    # shellcheck disable=SC2086
    results_py mark "$DLFAIL" $mark >> "$LOG" 2>&1
    ./queue.sh "$clean_oom"
    add dlfail "$label"
  else
    add failed "$label (exit $rc)"
    stop_rc=$rc
  fi
}

finish_session() {
  rc=$stop_rc
  if [ $rc -eq 0 ]; then
    ./queue.sh "uv run python summarize.py" "uv run python make_doc.py"
    rc=$?
    [ $rc -ne 0 ] && add failed "results summary / docs/research.md update (exit $rc)"
  fi
  [ $rc -eq 0 ] && [ -n "$oom$dlfail" ] && rc=75

  echo
  echo "Summary:"
  echo "  completed: ${completed:-none}"
  [ -n "$skipped" ] && echo "  $SKIP: $skipped"
  echo "  $OOM: ${oom:-none}"
  [ -n "$dlfail" ] && echo "  $DLFAIL: $dlfail"
  [ -n "$failed" ] && echo "  failed (session stopped): $failed"
  [ -n "$notrun" ] && echo "  not run: $notrun"
  echo
  echo "Session finished with exit code $rc (0 = all jobs done). Log: research/results/queue.log"
  echo "Review the diff of docs/research.md, then commit it yourself."
  exit $rc

}
