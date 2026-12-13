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
#        quantised port (not the official model). Uses the light itf-onnx-env (no PyTorch,
#        no official weights).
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
. ./session_common.sh

echo "Big-memory session. Free memory now:"
memory_pressure | tail -1
uv run python guard.py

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
  "./get_model.sh --rm itflex-hub84-onnx; ./get_model.sh --rm itf-onnx-env" \
  "./get_model.sh --rm itflex-hub84-onnx; ./get_model.sh --rm itf-onnx-env" \
  "./get_model.sh itf-onnx-env" "./get_model.sh itflex-hub84-onnx" \
  "FORCE=1 uv run python run_matrix.py itflex-port-native itflex-port-mixed itflex-port-romanized"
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

finish_session
