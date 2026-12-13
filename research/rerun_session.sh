#!/bin/sh
# Rerun session: re-measures ONLY the three big-memory jobs whose first run failed in the harness
# (13 Dec 2026), after the fixes:
#   1. Hub84 community 8-bit ONNX port of Indic-Transcribe-Flex (native / mixed / romanized, on
#      Hindi, Kannada, Tamil and Hinglish). First run: empty transcripts on every clip, because the
#      worker misread the decoder's logits shape (fixed in workers/itf_onnx_run.py; checked on one
#      Hindi and one Hinglish clip).
#   2. Jais-3-3.7B notes. First run: no answer saved, because Jais always thinks and spent the whole
#      900-token limit inside its reasoning block. Now: reasoning_effort "low", a 12k-token limit
#      and 16k context, reasoning kept apart.
#   3. Gemma 4 E2B notes. First run: 2 answers cut off and 1 empty at the 900-token limit. Now:
#      thinking off, a 2048-token limit, and any cut-off or empty answer is recorded, not scored.
#
# Close Chrome, VS Code and other large apps first, then run from the repo root:
#
#     research/rerun_session.sh
#
# Same rules as big_memory_session.sh (shared code in session_common.sh): one job at a time,
# per-job memory cap 5.5 GB, disk and memory-pressure guards on, a job the guard stops twice is
# recorded as "not measured: ran out of memory on this Mac", failed downloads are retried, jobs
# already measured are skipped, and each model is deleted after it is measured. Downloads ~7.7 GB
# in total, at most ~3.2 GB at once. Ends by regenerating the tables in docs/research.md.
set -u
cd "$(dirname "$0")"
export HABIBI_MAX_JOB_MB=5500
. ./session_common.sh

echo "Rerun session (Hub84 port, Jais-3, Gemma 4 E2B). Free memory now:"
memory_pressure | tail -1
uv run python guard.py

job "Indic-Transcribe-Flex Hub84 port" "asr itflex-port-native itflex-port-mixed itflex-port-romanized" \
  "./get_model.sh --rm itflex-hub84-onnx; ./get_model.sh --rm itf-onnx-env" \
  "./get_model.sh --rm itflex-hub84-onnx; ./get_model.sh --rm itf-onnx-env" \
  "./get_model.sh itf-onnx-env" "./get_model.sh itflex-hub84-onnx" \
  "FORCE=1 uv run python run_matrix.py itflex-port-native itflex-port-mixed itflex-port-romanized"
job "Jais-3-3.7B" "notes jais3-3.7b-q4" \
  "./get_model.sh --rm jais3-3.7b-q4" "./get_model.sh --rm jais3-3.7b-q4" \
  "./get_model.sh jais3-3.7b-q4" notes-jais3-3.7b-q4
job "Gemma 4 E2B" "notes gemma4-e2b-q4" \
  "./get_model.sh --rm gemma4-e2b-q4" "./get_model.sh --rm gemma4-e2b-q4" \
  "./get_model.sh gemma4-e2b-q4" notes-gemma4-e2b-q4

finish_session
