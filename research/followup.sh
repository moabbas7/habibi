#!/bin/sh
# Follow-up after the main queue: Cohere nano + Qwen3-ASR (worker fixed), and clean
# speed re-runs of results measured while other jobs were competing for the CPU.
cd "$(dirname "$0")"
./queue.sh \
  "./get_model.sh cohere-nano" "./get_model.sh qwen3-asr" \
  "uv run python run_matrix.py cohere-nano-int8 qwen3-asr-0.6b-int8" \
  "./get_model.sh --rm sherpa-onnx-cohere-transcribe-2.0-nano-int8; ./get_model.sh --rm sherpa-onnx-qwen3-asr-0.6B-int8-2026-03-25" \
  "./get_model.sh whisper-ar-dialectal" \
  "uv run python bench.py whisper-turbo-ar-dialectal-q5 ar-egy-casa-g25 ar-jor-casa-g25 ar-mor-casa-g25 ar-fleurs" \
  "./get_model.sh --rm ggml-whisper-large-v3-turbo-arabic-dialectal-v2-q5_0.bin" \
  "./get_model.sh parakeet-v2" "uv run python bench.py parakeet-v2-int8 en-libri" \
  "./get_model.sh --rm sherpa-onnx-nemo-parakeet-tdt-0.6b-v2-int8" \
  "uv run python bench.py whisper-turbo-q5 en-libri hi-fleurs" \
  "uv run python bench.py indicconformer-int8 hi-fleurs kn-fleurs hinglish-mucs-g25" \
  "uv run python bench.py apple-sf en-libri"
