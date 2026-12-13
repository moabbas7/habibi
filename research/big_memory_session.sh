#!/bin/sh
# Big-memory session: the measurements skipped on an 8 GB Mac with Chrome/VS Code open.
# Close Chrome, VS Code and other large apps first, then run from the repo root:
#
#     research/big_memory_session.sh
#
# Runs one job at a time (each job is its own queue.sh run), with the per-job memory
# cap raised to 5.5 GB. The disk (>= 5 GB free) and critical-memory-pressure guards
# stay on. A job the guard stops twice is recorded in the results as "not measured:
# ran out of memory on this Mac", its downloaded files are deleted, and the session
# goes on with the next job. A download that still fails after get_model.sh's retries
# (exit 69) is handled the same way, recorded as "not measured: download failed". A job
# whose results already exist from a successful run is skipped ("skipped: already
# measured"), so the session can be re-run. Any other failure ends the session. Downloads ~11 GB in
# total, but deletes each model after measuring it, so at most ~6 GB is on disk at once.
#
# Jobs, lightest first:
#   1-4. Notes LLMs skipped for memory: Qwen3.5-4B, Gemma 4 E2B, Jais-3-3.7B and
#        Qwen3-1.7B (Q4_K_M; Qwen3-1.7B hit the 1.5 GB cap).
#   5.   Hub84 community 8-bit ONNX port of Indic-Transcribe-Flex, native / mixed /
#        romanized modes on Hindi, Kannada, Tamil and Hinglish, labelled as a community
#        quantised port (not the official model). Uses itf-env, which is kept for job 8.
#   6-7. Cohere Transcribe 2.0 nano and Qwen3-ASR 0.6B (sherpa-onnx), which peaked at 1.55-1.9 GB.
#        Cohere returned empty transcripts in the runs that fit: check results/raw/ after the run.
#   8.   Indic-Transcribe-Flex, official code (option A): direct-to-GPU fp16 loading, same tests.
# Then regenerates the results sections of docs/research.md (make_doc.py) and prints
# which jobs completed and which didn't.
#
# Needs: the Hugging Face login already used for this research, and the
# Indic-Transcribe-Flex licence accepted on its Hugging Face page (done).
set -u
cd "$(dirname "$0")"
export HABIBI_MAX_JOB_MB=5500
LOG=results/queue.log
OOM="not measured: ran out of memory on this Mac"
DLFAIL="not measured: download failed"
SKIP="skipped: already measured"

echo "Big-memory session. Free memory now:"
memory_pressure | tail -1
uv run python guard.py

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
    return f.exists() and "error" not in json.loads(f.read_text())


mode, MSG, kind, names = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4:]
check = mode == "check"
files = []
if kind == "notes":
    if not check:
        OUT.mkdir(parents=True, exist_ok=True)
    for n in names:
        f = OUT / f"{n}__summary.json"
        files.append(f)
        if not check and not measured(f):
            gguf, lic, _ = LLMS[n]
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

job "Qwen3.5-4B" "notes qwen3.5-4b-q4" \
  "./get_model.sh --rm qwen3.5-4b-q4" "./get_model.sh --rm qwen3.5-4b-q4" \
  "./get_model.sh qwen3.5-4b-q4" notes-qwen3.5-4b-q4
job "Gemma 4 E2B" "notes gemma4-e2b-q4" \
  "./get_model.sh --rm gemma4-e2b-q4" "./get_model.sh --rm gemma4-e2b-q4" \
  "./get_model.sh gemma4-e2b-q4" notes-gemma4-e2b-q4
job "Jais-3-3.7B" "notes jais3-3.7b-q4" \
  "./get_model.sh --rm jais3-3.7b-q4" "./get_model.sh --rm jais3-3.7b-q4" \
  "./get_model.sh jais3-3.7b-q4" notes-jais3-3.7b-q4
job "Qwen3-1.7B" "notes qwen3-1.7b-q4" \
  "./get_model.sh --rm qwen3-1.7b-q4" "./get_model.sh --rm qwen3-1.7b-q4" \
  "./get_model.sh qwen3-1.7b-q4" notes-qwen3-1.7b-q4
job "Indic-Transcribe-Flex Hub84 port" "asr itflex-port-native itflex-port-mixed itflex-port-romanized" \
  "./get_model.sh --rm itflex-hub84-onnx" \
  "./get_model.sh --rm itflex-hub84-onnx; ./get_model.sh --rm itf-env" \
  "[ -x itf-env/bin/python ] || ./get_model.sh itf-env" "./get_model.sh itflex-hub84-onnx" \
  "uv run python run_matrix.py itflex-port-native itflex-port-mixed itflex-port-romanized"
job "Cohere Transcribe nano" "asr cohere-nano-int8" \
  "./get_model.sh --rm sherpa-onnx-cohere-transcribe-2.0-nano-int8" \
  "./get_model.sh --rm sherpa-onnx-cohere-transcribe-2.0-nano-int8" \
  "./get_model.sh cohere-nano" "FORCE=1 uv run python run_matrix.py cohere-nano-int8"
job "Qwen3-ASR" "asr qwen3-asr-0.6b-int8" \
  "./get_model.sh --rm sherpa-onnx-qwen3-asr-0.6B-int8-2026-03-25" \
  "./get_model.sh --rm sherpa-onnx-qwen3-asr-0.6B-int8-2026-03-25" \
  "./get_model.sh qwen3-asr" "FORCE=1 uv run python run_matrix.py qwen3-asr-0.6b-int8"
job "Indic-Transcribe-Flex (official)" "asr itflex-native itflex-mixed itflex-romanized" \
  "./get_model.sh --rm itf-env" "./get_model.sh --rm itf-env" \
  "[ -x itf-env/bin/python ] || ./get_model.sh itf-env" \
  "uv run python run_matrix.py itflex-native itflex-mixed itflex-romanized"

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
