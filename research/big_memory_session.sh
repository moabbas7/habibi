#!/bin/sh
# Big-memory session: the measurements skipped on an 8 GB Mac with Chrome/VS Code open.
# Close Chrome, VS Code and other large apps first, then run from the repo root:
#
#     research/big_memory_session.sh
#
# Runs one job at a time (queue.sh), with the per-job memory cap raised to 5.5 GB.
# The disk (>= 5 GB free) and critical-memory-pressure guards stay on; a job the
# guard stops twice ends the session. Downloads ~11 GB in total, but deletes each
# model after measuring it, so at most ~6 GB is on disk at once.
#
#   1. Indic-Transcribe-Flex, official code (option A): direct-to-GPU fp16 loading,
#      native / mixed / romanized modes on Hindi, Kannada, Tamil and Hinglish.
#   2. Hub84 community 8-bit ONNX port of Indic-Transcribe-Flex, same tests, labelled
#      as a community quantised port (not the official model).
#   3. Cohere Transcribe 2.0 nano and Qwen3-ASR 0.6B (sherpa-onnx), which peaked at 1.55-1.9 GB.
#      Cohere returned empty transcripts in the runs that fit: check results/raw/ after the run.
#   4. Notes LLMs skipped for memory: Qwen3-1.7B (hit the 1.5 GB cap), Qwen3.5-4B, Gemma 4 E2B, Jais-3-3.7B (Q4_K_M).
#   5. Regenerates the results sections of docs/research.md (make_doc.py).
#
# Needs: the Hugging Face login already used for this research, and the
# Indic-Transcribe-Flex licence accepted on its Hugging Face page (done).
set -u
cd "$(dirname "$0")"
export HABIBI_MAX_JOB_MB=5500

echo "Big-memory session. Free memory now:"
memory_pressure | tail -1
uv run python guard.py

./queue.sh \
  "./get_model.sh itf-env" \
  "uv run python run_matrix.py itflex-native itflex-mixed itflex-romanized" \
  "./get_model.sh itflex-hub84-onnx" \
  "uv run python run_matrix.py itflex-port-native itflex-port-mixed itflex-port-romanized" \
  "./get_model.sh --rm itflex-hub84-onnx; ./get_model.sh --rm itf-env" \
  "./get_model.sh cohere-nano" "./get_model.sh qwen3-asr" \
  "FORCE=1 uv run python run_matrix.py cohere-nano-int8 qwen3-asr-0.6b-int8" \
  "./get_model.sh --rm sherpa-onnx-cohere-transcribe-2.0-nano-int8; ./get_model.sh --rm sherpa-onnx-qwen3-asr-0.6B-int8-2026-03-25" \
  "./get_model.sh qwen3-1.7b-q4" notes-qwen3-1.7b-q4 "./get_model.sh --rm qwen3-1.7b-q4" \
  "./get_model.sh qwen3.5-4b-q4" notes-qwen3.5-4b-q4 "./get_model.sh --rm qwen3.5-4b-q4" \
  "./get_model.sh gemma4-e2b-q4" notes-gemma4-e2b-q4 "./get_model.sh --rm gemma4-e2b-q4" \
  "./get_model.sh jais3-3.7b-q4" notes-jais3-3.7b-q4 "./get_model.sh --rm jais3-3.7b-q4" \
  "uv run python summarize.py" \
  "uv run python make_doc.py"
rc=$?
echo "Session finished with exit code $rc (0 = all jobs done). Log: research/results/queue.log"
echo "Review the diff of docs/research.md, then commit it yourself."
exit $rc
