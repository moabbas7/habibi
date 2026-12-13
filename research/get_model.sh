#!/bin/sh
# Download (or delete) one model into research/models/ (gitignored).
#   ./get_model.sh <name>          download
#   ./get_model.sh --rm <name>     delete again after measuring
# Checks the safety limits (guard.py) before downloading.
cd "$(dirname "$0")"
SH=https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models
HF=https://huggingface.co
if [ "$1" = "--rm" ]; then
  case $2 in
    qwen3.5-4b-q4) rm -f models/llm/Qwen3.5-4B-Q4_K_M.gguf ;;
    gemma4-e2b-q4) rm -f models/llm/gemma-4-E2B-it-Q4_K_M.gguf ;;
    jais3-3.7b-q4) rm -f models/llm/Jais-3-3.7B-Q4_K_M.gguf ;;
    qwen3.5-2b-q4) rm -f models/llm/Qwen3.5-2B-Q4_K_M.gguf ;;
    qwen3-1.7b-q4) rm -f models/llm/Qwen3-1.7B-Q4_K_M.gguf ;;
    itf-env) rm -rf itf-env ~/.cache/huggingface/hub/models--bodhan-ai--indic-transcribe-flex ;;
    *) rm -rf "models/$2" ;;
  esac
  exit 0
fi
uv run python -c "import guard; guard.check()" || exit 75
mkdir -p models/llm
case $1 in
  parakeet-v2) curl -sSL "$SH/sherpa-onnx-nemo-parakeet-tdt-0.6b-v2-int8.tar.bz2" | tar xjf - -C models ;;
  qwen3-asr) curl -sSL "$SH/sherpa-onnx-qwen3-asr-0.6B-int8-2026-03-25.tar.bz2" | tar xjf - -C models ;;
  cohere-nano) curl -sSL "$SH/sherpa-onnx-cohere-transcribe-2.0-nano-int8.tar.bz2" | tar xjf - -C models ;;
  nemotron) curl -sSL "$SH/sherpa-onnx-nemotron-3.5-asr-streaming-0.6b-560ms-int8-2026-06-11.tar.bz2" | tar xjf - -C models ;;
  omnilingual) curl -sSL "$SH/sherpa-onnx-omnilingual-asr-1600-languages-300M-ctc-v2-int8-2026-02-05.tar.bz2" | tar xjf - -C models ;;
  whisper-turbo) curl -sSL -o models/ggml-large-v3-turbo-q5_0.bin "$HF/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-turbo-q5_0.bin" ;;
  whisper-base) curl -sSL -o models/ggml-base-q5_1.bin "$HF/ggerganov/whisper.cpp/resolve/main/ggml-base-q5_1.bin" ;;
  whisper-ar-dialectal) curl -sSL -o models/ggml-whisper-large-v3-turbo-arabic-dialectal-v2-q5_0.bin "$HF/JoaoZaokk/whisper-large-v3-turbo-arabic-dialectal-v2-ggml/resolve/main/ggml-whisper-large-v3-turbo-arabic-dialectal-v2-q5_0.bin" ;;
  indicconformer)
    mkdir -p models/indicconformer-sherpa
    for f in tokens.txt hi/model.int8.onnx kn/model.int8.onnx ta/model.int8.onnx \
             hi-hinglish-swift/encoder.int8.onnx hi-hinglish-swift/encoder.weights \
             hi-hinglish-swift/decoder.int8.onnx hi-hinglish-swift/decoder.weights hi-hinglish-swift/tokens.txt; do
      mkdir -p "models/indicconformer-sherpa/$(dirname $f)"
      curl -sSL -o "models/indicconformer-sherpa/$f" "$HF/parismitaglobalsolutions/indicconformer-sherpa-onnx/resolve/main/$f"
    done ;;
  qwen3.5-4b-q4) curl -sSL -o models/llm/Qwen3.5-4B-Q4_K_M.gguf "$HF/unsloth/Qwen3.5-4B-GGUF/resolve/main/Qwen3.5-4B-Q4_K_M.gguf" ;;
  gemma4-e2b-q4) curl -sSL -o models/llm/gemma-4-E2B-it-Q4_K_M.gguf "$HF/unsloth/gemma-4-E2B-it-GGUF/resolve/main/gemma-4-E2B-it-Q4_K_M.gguf" ;;
  qwen3.5-2b-q4) curl -sSL -o models/llm/Qwen3.5-2B-Q4_K_M.gguf "$HF/unsloth/Qwen3.5-2B-GGUF/resolve/main/Qwen3.5-2B-Q4_K_M.gguf" ;;
  qwen3-1.7b-q4) curl -sSL -o models/llm/Qwen3-1.7B-Q4_K_M.gguf "$HF/unsloth/Qwen3-1.7B-GGUF/resolve/main/Qwen3-1.7B-Q4_K_M.gguf" ;;
  jais3-3.7b-q4) curl -sSL -o models/llm/Jais-3-3.7B-Q4_K_M.gguf "$HF/IFM/Jais-3-3.7B-GGUF/resolve/main/Jais-3-3.7B-Q4_K_M.gguf" ;;
  itf-env)  # throwaway venv for Indic-Transcribe-Flex's official PyTorch code + weights (to HF cache)
    uv venv -q --python 3.12 itf-env && \
    VIRTUAL_ENV=itf-env uv pip install -q torch torchaudio "transformers>=4.44" sentencepiece soundfile huggingface_hub onnxruntime numpy accelerate && \
    itf-env/bin/python -c "from huggingface_hub import snapshot_download; snapshot_download('bodhan-ai/indic-transcribe-flex', allow_patterns=['*.py','*.json','*.model','*.safetensors'], ignore_patterns=['nemo/*'])" ;;
  itflex-hub84-onnx)  # community 8-bit ONNX port (see notes/itflex-ports-check.md)
    uv run python -c "from huggingface_hub import snapshot_download; snapshot_download('Hub84/indic-transcribe-flex-onnx', local_dir='models/itflex-hub84-onnx')" ;;
  *) echo "unknown model $1"; exit 2 ;;
esac
