#!/bin/sh
# Download (or delete) one model into research/models/ (gitignored).
#   ./get_model.sh <name>          download
#   ./get_model.sh --rm <name>     delete again after measuring
# Checks the safety limits (guard.py) before downloading. Each download is tried up to
# 4 times (10 s apart), resuming partial files, and verified against the server's size
# (and sha256 for Hugging Face LFS files). Exit 69 = download still failing after that.
cd "$(dirname "$0")"
SH=https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models
HF=https://huggingface.co
DL_FAILED=69                       # a download still failing after all its attempts
TRIES=4                            # first attempt + up to 3 retries
RETRY_WAIT=${RETRY_WAIT:-10}       # seconds between attempts

size() { wc -c < "$1" | tr -d ' '; }

expect() {  # url -> EXP_SIZE, EXP_SHA (sha256) from the response headers, where the server gives them
  EXP_SIZE= EXP_SHA=
  _h=$(curl -fsIL --max-time 60 "$1" | tr -d '\r') || return 1
  # Hugging Face LFS files: x-linked-size / x-linked-etag (the sha256) on the redirect
  EXP_SHA=$(printf '%s\n' "$_h" | grep -i '^x-linked-etag:' | head -1 | sed 's/^[^:]*: *//; s/"//g')
  EXP_SIZE=$(printf '%s\n' "$_h" | grep -i '^x-linked-size:' | head -1 | sed 's/^[^:]*: *//')
  case $EXP_SHA in *[!0-9a-f]*) EXP_SHA= ;; esac
  [ ${#EXP_SHA} -eq 64 ] || EXP_SHA=
  # otherwise the content-length of the final response (after redirects)
  [ -n "$EXP_SIZE" ] || EXP_SIZE=$(printf '%s\n' "$_h" | awk 'toupper($0) ~ /^HTTP\// {cl=""} tolower($1) == "content-length:" {cl=$2} END {print cl}')
  case $EXP_SIZE in *[!0-9]*) EXP_SIZE= ;; esac
  return 0
}

fetch_once() {  # url dest: resume a partial file, then verify it
  expect "$1" || echo "(could not read the expected size of $1)"
  _have=0; [ -f "$2" ] && _have=$(size "$2")
  if [ -n "$EXP_SIZE" ] && [ "$_have" -gt "$EXP_SIZE" ]; then rm -f "$2"; _have=0; fi
  if [ -z "$EXP_SIZE" ] || [ "$_have" -ne "$EXP_SIZE" ]; then
    curl -fsSL -C - -o "$2" "$1" || return 1
  fi
  [ -s "$2" ] || { rm -f "$2"; return 1; }
  _got=$(size "$2")
  if [ -n "$EXP_SIZE" ] && [ "$_got" -ne "$EXP_SIZE" ]; then
    echo "size mismatch for $2: $_got bytes, expected $EXP_SIZE"
    [ "$_got" -gt "$EXP_SIZE" ] && rm -f "$2"
    return 1
  fi
  _ok=
  if [ -n "$EXP_SHA" ]; then
    if [ "$(shasum -a 256 "$2" | cut -d' ' -f1)" != "$EXP_SHA" ]; then
      echo "checksum mismatch for $2: deleting it, the next attempt starts again"
      rm -f "$2"; return 1
    fi
    _ok=", sha256 ok"
  fi
  [ -n "$EXP_SIZE" ] && _ok=", size ok$_ok"
  echo "verified $2 ($_got bytes$_ok)"
}

fetch() {  # url dest: up to $TRIES attempts; exits the caller's job with $DL_FAILED if all fail
  _n=1
  until fetch_once "$1" "$2"; do
    if [ $_n -ge $TRIES ]; then
      echo "download failed after $TRIES attempts: $1" >&2
      return $DL_FAILED
    fi
    echo "download attempt $_n of $TRIES failed, retrying in ${RETRY_WAIT}s"
    _n=$((_n+1)); sleep "$RETRY_WAIT"
  done
}

fetch_tar() {  # sherpa-onnx release name: download the archive (resumable), unpack, delete it
  fetch "$SH/$1.tar.bz2" "models/$1.tar.bz2" || return $?
  tar xjf "models/$1.tar.bz2" -C models || { rm -f "models/$1.tar.bz2"; return 1; }
  rm -f "models/$1.tar.bz2"
}

retry() {  # command...: for downloads done by other tools, same attempts and wait
  _n=1
  until "$@"; do
    if [ $_n -ge $TRIES ]; then
      echo "download failed after $TRIES attempts: $*" >&2
      return $DL_FAILED
    fi
    echo "download attempt $_n of $TRIES failed, retrying in ${RETRY_WAIT}s"
    _n=$((_n+1)); sleep "$RETRY_WAIT"
  done
}

[ "${GET_MODEL_LIB:-}" = 1 ] && return 0 2>/dev/null  # tests: load the helpers only
if [ "$1" = "--rm" ]; then
  case $2 in
    qwen3.5-4b-q4) rm -f models/llm/Qwen3.5-4B-Q4_K_M.gguf ;;
    gemma4-e2b-q4) rm -f models/llm/gemma-4-E2B-it-Q4_K_M.gguf ;;
    jais3-3.7b-q4) rm -f models/llm/Jais-3-3.7B-Q4_K_M.gguf ;;
    qwen3.5-2b-q4) rm -f models/llm/Qwen3.5-2B-Q4_K_M.gguf ;;
    qwen3-1.7b-q4) rm -f models/llm/Qwen3-1.7B-Q4_K_M.gguf ;;
    itf-env) rm -rf itf-env ~/.cache/huggingface/hub/models--bodhan-ai--indic-transcribe-flex ;;
    itf-onnx-env) rm -rf itf-onnx-env ~/.cache/huggingface/hub/models--bodhan-ai--indic-transcribe-flex ;;
    itflex-hub84-onnx) rm -rf models/itflex-hub84-onnx ~/.cache/huggingface/hub/models--Hub84--indic-transcribe-flex-onnx ;;
    *) rm -rf "models/$2"; rm -f "models/$2.tar.bz2" ;;
  esac
  exit 0
fi
uv run python -c "import guard; guard.check()" || exit 75
mkdir -p models/llm
case $1 in
  parakeet-v2) fetch_tar sherpa-onnx-nemo-parakeet-tdt-0.6b-v2-int8 || exit $? ;;
  qwen3-asr) fetch_tar sherpa-onnx-qwen3-asr-0.6B-int8-2026-03-25 || exit $? ;;
  cohere-nano) fetch_tar sherpa-onnx-cohere-transcribe-2.0-nano-int8 || exit $? ;;
  nemotron) fetch_tar sherpa-onnx-nemotron-3.5-asr-streaming-0.6b-560ms-int8-2026-06-11 || exit $? ;;
  omnilingual) fetch_tar sherpa-onnx-omnilingual-asr-1600-languages-300M-ctc-v2-int8-2026-02-05 || exit $? ;;
  whisper-turbo) fetch "$HF/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-turbo-q5_0.bin" models/ggml-large-v3-turbo-q5_0.bin || exit $? ;;
  whisper-base) fetch "$HF/ggerganov/whisper.cpp/resolve/main/ggml-base-q5_1.bin" models/ggml-base-q5_1.bin || exit $? ;;
  whisper-ar-dialectal) fetch "$HF/JoaoZaokk/whisper-large-v3-turbo-arabic-dialectal-v2-ggml/resolve/main/ggml-whisper-large-v3-turbo-arabic-dialectal-v2-q5_0.bin" models/ggml-whisper-large-v3-turbo-arabic-dialectal-v2-q5_0.bin || exit $? ;;
  indicconformer)
    mkdir -p models/indicconformer-sherpa
    for f in tokens.txt hi/model.int8.onnx kn/model.int8.onnx ta/model.int8.onnx \
             hi-hinglish-swift/encoder.int8.onnx hi-hinglish-swift/encoder.weights \
             hi-hinglish-swift/decoder.int8.onnx hi-hinglish-swift/decoder.weights hi-hinglish-swift/tokens.txt; do
      mkdir -p "models/indicconformer-sherpa/$(dirname $f)"
      fetch "$HF/parismitaglobalsolutions/indicconformer-sherpa-onnx/resolve/main/$f" "models/indicconformer-sherpa/$f" || exit $?
    done ;;
  qwen3.5-4b-q4) fetch "$HF/unsloth/Qwen3.5-4B-GGUF/resolve/main/Qwen3.5-4B-Q4_K_M.gguf" models/llm/Qwen3.5-4B-Q4_K_M.gguf || exit $? ;;
  gemma4-e2b-q4) fetch "$HF/unsloth/gemma-4-E2B-it-GGUF/resolve/main/gemma-4-E2B-it-Q4_K_M.gguf" models/llm/gemma-4-E2B-it-Q4_K_M.gguf || exit $? ;;
  qwen3.5-2b-q4) fetch "$HF/unsloth/Qwen3.5-2B-GGUF/resolve/main/Qwen3.5-2B-Q4_K_M.gguf" models/llm/Qwen3.5-2B-Q4_K_M.gguf || exit $? ;;
  qwen3-1.7b-q4) fetch "$HF/unsloth/Qwen3-1.7B-GGUF/resolve/main/Qwen3-1.7B-Q4_K_M.gguf" models/llm/Qwen3-1.7B-Q4_K_M.gguf || exit $? ;;
  jais3-3.7b-q4) fetch "$HF/IFM/Jais-3-3.7B-GGUF/resolve/main/Jais-3-3.7B-Q4_K_M.gguf" models/llm/Jais-3-3.7B-Q4_K_M.gguf || exit $? ;;
  itf-env)  # throwaway venv for Indic-Transcribe-Flex's official PyTorch code + weights (to HF cache)
    { [ -x itf-env/bin/python ] || retry uv venv -q --python 3.12 itf-env; } && \
    retry env VIRTUAL_ENV=itf-env uv pip install -q torch torchaudio "transformers>=4.44" sentencepiece soundfile huggingface_hub onnxruntime numpy accelerate && \
    retry itf-env/bin/python -c "from huggingface_hub import snapshot_download; snapshot_download('bodhan-ai/indic-transcribe-flex', allow_patterns=['*.py','*.json','*.model','*.safetensors'], ignore_patterns=['nemo/*'])" || exit $? ;;
  itf-onnx-env)  # light venv for the Hub84 ONNX port: ONNX Runtime + the OFFICIAL tokenizer/code files only
    { [ -x itf-onnx-env/bin/python ] || retry uv venv -q --python 3.12 itf-onnx-env; } && \
    retry env VIRTUAL_ENV=itf-onnx-env uv pip install -q onnxruntime numpy soundfile sentencepiece "transformers>=4.44" huggingface_hub && \
    retry itf-onnx-env/bin/python -c "from huggingface_hub import snapshot_download; snapshot_download('bodhan-ai/indic-transcribe-flex', allow_patterns=['*.py','*.json','*.model'], ignore_patterns=['nemo/*'])" || exit $? ;;
  itflex-hub84-onnx)  # community 8-bit ONNX port (see notes/itflex-ports-check.md)
    retry uv run python -c "from huggingface_hub import snapshot_download; snapshot_download('Hub84/indic-transcribe-flex-onnx', local_dir='models/itflex-hub84-onnx')" || exit $? ;;
  *) echo "unknown model $1"; exit 2 ;;
esac
