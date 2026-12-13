# What the research installed outside this folder

Kept up to date while the research runs; copied into docs/research.md at the end.
Everything inside research/ that is gitignored (data/, models/, .venv/, itf-env/,
results/raw/, apple/bin/) can be removed with `rm -rf` on those folders.

| What | Where | How to remove |
|---|---|---|
| Homebrew `whisper.cpp` 1.9.6 (+ deps `ggml`, `libomp`) | /opt/homebrew | `brew uninstall whisper.cpp llama.cpp ggml libomp` (first check nothing else needs ggml/libomp: `brew uses --installed ggml libomp`) |
| Homebrew `llama.cpp` 1.1.1 | /opt/homebrew | as above |
| Hugging Face login token (user ran `hf auth login`) | ~/.cache/huggingface/token, ~/.cache/huggingface/stored_tokens | `research/.venv/bin/hf auth logout` |
| Indic-Transcribe-Flex weights (4.7 GB) and code, downloaded by workers/itf_run.py | ~/.cache/huggingface/hub/models--bodhan-ai--indic-transcribe-flex | `rm -rf ~/.cache/huggingface/hub/models--bodhan-ai--indic-transcribe-flex` |
| Hugging Face hub cache entries from the research (metadata/README, LibriSpeech and MUCS streaming) | ~/.cache/huggingface/hub/datasets--openslr--librispeech_asr, datasets--dianavdavidson--MUCS-Hinglish, models--parismitaglobalsolutions--indicconformer-sherpa-onnx | `rm -rf ~/.cache/huggingface/hub/{datasets--openslr--librispeech_asr,datasets--dianavdavidson--MUCS-Hinglish,models--parismitaglobalsolutions--indicconformer-sherpa-onnx}` |
| uv package cache (downloads for research/.venv and itf-env) | ~/.cache/uv | `uv cache clean` (also clears cache other uv projects use) |
| Speech-recognition permission for the Apple test tool | System Settings → Privacy & Security → Speech Recognition | toggle off / `tccutil reset SpeechRecognition` |

Not installed (decided against): Command Line Tools 26.6 (Apple SpeechAnalyzer / Foundation Models tests deferred).
Pre-existing and untouched: ~/.cache/huggingface/hub/models--docling-project--* (not from this research).
