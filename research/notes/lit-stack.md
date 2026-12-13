# Literature notes: runtimes, LID, LLMs, Apple, audio capture (subagent research 2026-12-13; verify before citing)
- whisper.cpp 1.9.6 (brew whisper.cpp); turbo q5_0 574 MB; silero VAD ggml-org/whisper-vad.
- sherpa-onnx v2.0.4: C/C++/Swift/Rust crate/C#/Go/JS; prebuilt osx/win/linux libs; VAD, diarization, whisper LID.
- sherpa asr-models URLs (github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/...):
  parakeet v2 int8 sherpa-onnx-nemo-parakeet-tdt-0.6b-v2-int8.tar.bz2 (482 MB, en, CC-BY-4.0)
  parakeet v3 int8 (487 MB, 25 EU langs, no ar/hi)
  nemotron-3.5-asr-streaming-0.6b-{80..1120}ms-int8-2026-06-11 (475 MB, OpenMDW-1.1; en, ar, hi + more; FLEURS hi 6.8-8.1, ar 12-13.2)
  omnilingual-asr-1600-languages-300M-ctc-v2-int8-2026-02-05 (292 MB, Apache-2.0)
  qwen3-asr-0.6B-int8-2026-03-25 (879 MB, Apache-2.0, ar+hi)
  moonshine-base-ar-quantized-2026-02-27 (119 MB)
- NVIDIA NeMo-Speech.cpp (Apache-2.0, ggml): Parakeet/Nemotron/Sortformer GGUF; CLI/server; C API unknown.
- Jais-ASR (IFM, Apache-2.0): MSA + 19 dialects, en/fr code-switch, needs forked llama.cpp. IFM/Jais-ASR-GGUF.
- LID: whisper built-in; speechbrain voxlingua107 (Apache, no official ONNX); mms-lid NC exclude;
  Arabic DID: badrex/mms-300m-arabic-dialect-identifier (CC-BY-4.0; MSA/EGY/GLF/LEV/MGH), NAMAA-Space/nadi26-adi20-whisper-small (Apache-2.0), IbrahimAmin/hubert-arabic-spoken-dialect-classifier (Apache-2.0);
  Indic: altslate/indic-spoken-lid-small (Apache-2.0, ONNX int8 23 MB, 13 Indic + en).
- Diarization: sherpa pyannote-segmentation-3.0 (MIT) + 3D-Speaker eres2net/campplus (Apache) or TitaNet (CC-BY); streaming Sortformer / Nemotron-3-Diarization via NeMo-Speech.cpp.
- LLM GGUF Q4_K_M: Qwen3.5-4B (unsloth/Qwen3.5-4B-GGUF 2.74 GB, Apache), Qwen3.5-2B 1.28 GB, Gemma 4 E2B/E4B (Apache-2.0; 3.11/4.98 GB), Gemma 3 4B (Gemma ToU), Llama 3.2 3B (community lic), Jais-3-3.7B (IFM/Jais-3-3.7B-GGUF 3.16 GB, Apache), ALLaM-7B 4.26 GB; exclude Sarvam-1 (research only), Aya (NC).
- Apple: SpeechTranscriber locales (third-party report): 30 locales, no ar/hi/ta/kn; SFSpeechRecognizer has ar-SA, hi-IN, hi-IN-translit, hi-Latn; FoundationModels 4096 ctx, Apple Intelligence languages (no ar/hi reported). CLI needs app bundle for TCC.
- Capture: Core Audio process taps (macOS 14.2+, "System Audio Recording Only" permission) preferred over ScreenCaptureKit; Rust: cidre, screencapturekit, cpal (mic + WASAPI loopback), pipewire. Meetily: Tauri + cidre taps + whisper-rs + ort.
