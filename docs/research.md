# Habibi Phase 0: offline speech and notes research

*Measured 13 December 2026 on the test Mac. Research only: no app code.*

Habibi needs to transcribe Arabic dialects, Indian languages, code-mixed speech and English
**offline**, and then write meeting notes locally. This document reports which open models and
runtimes can do that today, measured on a deliberately low-end Mac. It also covers what is not
good enough yet, and a recommended stack for version 1.

## 1. Summary

**Recommended v1 stack (details in section 10)**

| Layer | Choice | Why |
|---|---|---|
| App shell | **Tauri 2 (Rust core + web UI)** | One codebase for macOS now and Windows/Linux later. Rust bindings exist for every engine below. The web UI handles right-to-left text and mixed scripts. Lighter on memory than Electron. |
| Speech runtime | **sherpa-onnx** (main) + **whisper.cpp** (Whisper models) | Both are C/C++ libraries with official or mature Rust bindings, prebuilt for macOS, Windows and Linux. Users never need Python. |
| Indian pack | **AI4Bharat IndicConformer**, one int8 model per language (MIT, ~190 MB each, all 22 scheduled languages) | Best accuracy measured on Hindi, Kannada and Tamil, by a wide margin. About 10–40× faster than real time, ~0.6 GB of memory. |
| Arabic pack | **Whisper large-v3-turbo, Arabic-dialectal v2 fine-tune** (Apache-2.0, 547 MB q5) on whisper.cpp | Best on every dialect measured. Stock Whisper turbo is slightly better on formal Arabic (MSA). |
| English | **NVIDIA Parakeet TDT 0.6B v2** (CC-BY-4.0) on sherpa-onnx; Whisper turbo as fallback | Lowest error rate measured (1.6% WER) and fast. |
| Live captions | **NVIDIA Nemotron 3.5 ASR streaming 0.6B** (OpenMDW-1.1) | True streaming for English, Arabic and Hindi in one model. Use it for live text, then run a final pass with the per-language model. |
| Language routing | User picks the language pack; **Whisper base** (60 MB) language ID only to tell Arabic / English / Hindi apart | Automatic language ID is unreliable for Kannada and Tamil (section 6). |
| Meeting notes | **Qwen3.5-2B** Q4 via llama.cpp (Apache-2.0) as the low-memory default; optional bring-your-own cloud key | The only notes model that fit the 1.5 GB-per-job limit. Good enough for English notes from Hinglish and Tamil-English meetings, **not** reliable for Arabic (section 7). 4B models are still to be tested. |

**The main gaps (section 9):**
- Moroccan, Egyptian and Emirati Arabic still have 50–62% word error rate on the hard Casablanca test set.
- Natural Kannada and Tamil speech is at 37–43% WER, although character error rate is only ~10–11%.
- Hinglish is at ~38% on a script-independent score.
- No measured model gives romanized or mixed-script output. The one that claims to, Indic-Transcribe-Flex, is not measured yet.
- Arabizi output and Arabic-French code-switching have no tested solution.
- Local notes from Arabic meetings with a 2B model are unusable.
- Apple's built-in speech recognition offers no on-device Arabic or Indian languages on this Mac.

## 2. Test machine and method

| | |
|---|---|
| Machine | Apple **M1** (4 performance + 4 efficiency cores), **8 GB** RAM, macOS 26.3.1, ~16–24 GB free disk |
| Conditions | Chrome and VS Code stayed open (the user needed them). Memory was the binding constraint: early runs pushed macOS into heavy swap and two jobs were killed, after which every job ran under safety limits (below). |
| Safety limits | Every job checks that free disk stays ≥ 5 GB and macOS memory pressure isn't critical, before starting and every second while running. One heavy job runs at a time. **Each engine is capped at 1.5 GB**, and anything bigger is recorded as "not measured yet, needs a machine with more free memory". |
| Harness | `research/` (see `research/README.md`). Each engine runs in its own process under `/usr/bin/time -l`. |
| Accuracy | Corpus-level **WER** and **CER** (jiwer) after normalisation (`research/textnorm.py`): punctuation and case removed. For Arabic, diacritics and tatweel are stripped and alef/ya/ta-marbuta variants unified. For Indic, NFC and zero-width joiners. For Hindi and Hinglish there is also a **consonant-skeleton WER**, which maps Devanagari and Latin onto a shared consonant string. It lets "meeting" and "मीटिंग" match, so systems that write English words in different scripts can be compared. It is a coarse heuristic. |
| Speed | **RTF** = processing time ÷ audio length, model loading included. Below 1 is faster than real time; 0.1 means 10× faster. |
| Memory | Peak **RSS** and macOS **peak footprint** (which includes GPU/Metal memory) of the engine process. For Apple's recognizer, the system speech service (`localspeechrecognition`) is sampled too, because it does the work. |
| Clip length | Casablanca and MUCS clips are 3–7 s long, and Whisper always processes a 30 s window, which makes it look 3× slower than in a real app. These sets are therefore joined into ~25 s segments, as voice-activity detection would deliver them (`make_grouped.py`). The short originals are kept for language ID. |

**Test data.** Small samples only, downloaded into a gitignored folder and never committed:

| Set | Source (licence) | Clips / audio |
|---|---|---|
| English | LibriSpeech test-clean (CC-BY-4.0) | 30 / 3.6 min |
| Hindi, Kannada, Tamil (read) | Google FLEURS test (CC-BY-4.0) | 25 each / ~5 min each |
| Hindi, Kannada, Tamil (natural) | AI4Bharat IndicVoices valid (CC-BY-4.0, gated) | 25 each / ~2.5 min each |
| Hinglish | MUCS 2021 Hindi-English test, via `dianavdavidson/MUCS-Hinglish` (CC-BY-4.0); mixed-script references | 30 / 3.3 min |
| MSA | FLEURS ar_eg test (read formal Arabic, Egyptian speakers) | 25 / 4.5 min |
| Egyptian, Emirati (Gulf), Jordanian (Levantine), Moroccan | UBC-NLP Casablanca test (CC-BY-NC-ND: evaluation only, not redistributed) | 25 each / 1.5–2 min each |
| Saudi (Gulf), Iraqi, Yemeni, Sudanese | `oddadmix/lahgtna-v3-small` test (licence unstated, evaluation only) | 20 each / 5–6 min each |

**How much to trust the numbers.**
- **Sample size:** each set is small, 1.5–6 minutes. Differences of a few WER points between models aren't meaningful; differences of 10+ points are.
- **In-domain caveat:** the lahgtna sets come from the same corpus the Arabic-dialectal Whisper was trained on. Its scores there are optimistic, which is why they are starred in the tables.
- **Speed variance:** speed varied 2–4× from run to run with the user's other apps running. Treat RTF as a range, not a precise figure.

## 3. Candidate models: what exists and what can be shipped

Gathered from model cards, repos and release pages on 13 December 2026. Only models whose licence
allows free download and use in an open-source app are candidates. Excluded models and the
reasons are in section 12.

**Indian languages**

| Model | Licence | Size / format | Notes |
|---|---|---|---|
| AI4Bharat IndicConformer (per-language hybrid CTC/RNNT 120M; multilingual 600M) | MIT | Per language: .nemo 523 MB, or **community sherpa-onnx int8 ~188 MB** (`parismitaglobalsolutions/indicconformer-sherpa-onnx`). The 600M is split ONNX + TorchScript and needs custom glue code. | All 22 scheduled languages, native script only. **Measured.** |
| Bodhan AI / AI4Bharat **Indic-Transcribe-Flex** (and -Core), Sep 2026 | **Indic Open Model License v1.0** (custom; section 12) | 1.2B, 4.7 GB fp32; community ONNX, GGUF and Core ML ports | 27 languages incl. code-mixed speech; Flex has **native / mixed / romanized output modes**. Best published numbers (Voice of India WER 11.3, Core 8.7, vs IndicConformer 17.8). **Not measured yet** (section 8). |
| IndicWhisper / Vistaar (Whisper-medium fine-tunes) | MIT | ~1.5 GB each (zips) | 12 languages; older; Vistaar average 24.6 WER. Not measured. |
| vasista22 Whisper fine-tunes (hi/ta/kn/te…) | Apache-2.0 | small to large-v2; community ggml q5 | Per language. Not measured. |
| Oriserve Whisper-Hindi2Hinglish (Swift / Apex / Prime) | Apache-2.0 | 0.15–6 GB | Romanized Hinglish output. **Swift measured.** |
| ARTPARK-IISc SraVaani-1.0 | MIT | 430M TorchScript | 65 languages (no Urdu or Kashmiri); PyTorch only. Not measured. |
| Meta Omnilingual ASR CTC-300M | Apache-2.0 | sherpa-onnx int8 292 MB | 1600+ languages. **Measured.** |
| NVIDIA Nemotron 3.5 ASR streaming 0.6B | OpenMDW-1.1 | sherpa-onnx int8 475 MB | Hindi only among Indian languages. **Measured.** |
| Sarvam Saarika/Saaras | API only | – | No open weights. |

**Arabic**

| Model | Licence | Size / format | Notes |
|---|---|---|---|
| `oddadmix/whisper-large-v3-turbo-arabic-dialectal-v2` | Apache-2.0 (training-data licence unstated) | ggml q5_0 547 MB (`JoaoZaokk/…-ggml`) | 13 dialects. **Measured.** |
| OpenAI Whisper large-v3-turbo | MIT | ggml q5_0 547 MB | Baseline. **Measured.** |
| Cohere Transcribe 2.0 nano / 2.0 | Apache-2.0 | nano: sherpa-onnx int8 492 MB; 2.0: 2B GGUF | Open Universal Arabic ASR leaderboard: nano 22.3, 2.0 20.0 (best open, redistributable). **nano attempted; not measured** (section 8). |
| IFM Jais-ASR | Apache-2.0 | Q4 GGUF 3.2 GB + projector; MLX 4.5 GB | MSA + 19 dialects, Arabic-English/French code-switching, dialect ID. Needs forked llama.cpp. Not measured (too big for the 1.5 GB cap). |
| NVIDIA Nemotron 3.5 streaming | OpenMDW-1.1 | 475 MB | **Measured.** |
| NVIDIA FastConformer Arabic (`stt_ar_fastconformer_hybrid_large_pcd_v1.0`) | CC-BY-4.0 | 115M .nemo; community ONNX | Mostly MSA. Not measured. |
| Meta Omnilingual ASR | Apache-2.0 | 292 MB | **Measured.** |
| Qwen3-ASR 0.6B | Apache-2.0 | sherpa-onnx int8 879 MB | **Attempted; one set only** (memory). |
| **MBZUAI ArTST (all versions)** | **Changed from MIT to CC-BY-NC-4.0 on 2025-09-10** | – | **Excluded**, see section 12. |

**English, language ID, diarization**

| Model | Licence | Notes |
|---|---|---|
| NVIDIA Parakeet TDT 0.6B v2 | CC-BY-4.0 | English only; sherpa-onnx int8 460 MB. **Measured.** (v3 covers 25 European languages, not Arabic or Indian ones.) |
| Whisper large-v3-turbo / base (whisper.cpp) | MIT | **Measured** (ASR and language ID). |
| Apple SFSpeechRecognizer (on-device) | macOS API | **Measured** (English only; section 5). |
| SpeechBrain VoxLingua107 language ID | Apache-2.0 | No official ONNX. Not measured. |
| Arabic dialect ID: `badrex/mms-300m-arabic-dialect-identifier` (CC-BY-4.0), `NAMAA-Space/nadi26-adi20-*` (Apache-2.0) | open | PyTorch only; need ONNX export. Not measured. |
| Indian language ID: `altslate/indic-spoken-lid-small` | Apache-2.0 | ONNX int8, 23 MB, 13 languages + English. Not measured. |
| Diarization: sherpa-onnx pyannote segmentation-3.0 (MIT) + 3D-Speaker embeddings (Apache-2.0) | open | Runs in sherpa-onnx without Python. Not measured in this phase. |

## 4. Speech recognition results

<!-- BEGIN:asr-accuracy -->
WER % (lower is better), after normalisation (textnorm.py). Hinglish: plain WER, then the script-independent consonant-skeleton WER in brackets. n/a = not measured on this set; the reason is in section 8. * = lahgtna sets, in-domain for the oddadmix dialect fine-tune (`whisper-turbo-ar-dialectal-q5`), so its scores there are optimistic.

**English**

| Model | English (LibriSpeech) |
|---|---|
| apple-sf | 8.7 |
| nemotron-stream-560ms-int8 | 4.3 |
| omnilingual-300m-int8 | 5.3 |
| parakeet-v2-int8 | 1.6 |
| whisper-turbo-q5 | 2.0 |

**Indian languages**

| Model | Hindi (FLEURS, read) | Hindi (IndicVoices, natural) | Kannada (FLEURS) | Kannada (IndicVoices) | Tamil (FLEURS) | Tamil (IndicVoices) |
|---|---|---|---|---|---|---|
| indicconformer-int8 | 11.4 | 18.9 | 18.6 | 42.9 | 26.4 | 37.3 |
| nemotron-stream-560ms-int8 | 14.3 | 30.2 | – | – | – | – |
| omnilingual-300m-int8 | 24.1 | 40.7 | 35.8 | 86.5 | 49.0 | 89.3 |
| whisper-turbo-q5 | 31.8 | 41.2 | 65.5 | 94.7 | 70.6 | 90.7 |

**Code-mixed Hindi-English**

| Model | Hinglish (MUCS, code-mixed) |
|---|---|
| hinglish-swift-int8 | 96.8 (38.9) |
| indicconformer-int8 | 58.4 (44.1) |
| nemotron-stream-560ms-int8 | 54.7 (38.1) |
| omnilingual-300m-int8 | 63.5 (50.3) |
| whisper-turbo-q5 | 55.0 (41.9) |

**Arabic**

| Model | MSA (FLEURS, read) | Egyptian (Casablanca) | Gulf, Emirati (Casablanca) | Gulf, Saudi (lahgtna)* | Levantine, Jordan (Casablanca) | Iraqi (lahgtna)* | Maghrebi, Morocco (Casablanca) | Yemeni (lahgtna)* | Sudanese (lahgtna)* |
|---|---|---|---|---|---|---|---|---|---|
| nemotron-stream-560ms-int8 | 14.7 | 60.5 | 64.9 | 26.4 | 52.5 | 42.1 | 86.4 | 34.6 | 39.0 |
| omnilingual-300m-int8 | 25.7 | 79.6 | 81.9 | 68.2 | 68.9 | 87.2 | 98.0 | 57.9 | 63.8 |
| qwen3-asr-0.6b-int8 | n/a | 68.8 | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| whisper-turbo-ar-dialectal-q5 | 15.4 | 50.3 | 51.8 | 9.6 | 35.0 | 18.4 | 62.3 | 23.6 | 23.8 |
| whisper-turbo-q5 | 11.3 | 53.9 | 65.6 | 21.7 | 40.4 | 37.8 | 83.4 | 30.6 | 32.7 |

<!-- END:asr-accuracy -->

**What the numbers say**

- **English is solved.**
  - Parakeet v2 (1.6%) and Whisper turbo (2.0%) are both excellent.
  - Nemotron streaming (4.3%) is good for live captions.
  - Apple's on-device recognizer (8.7%) is clearly behind.
- **Indian languages: IndicConformer wins everywhere it can run.**
  - It is 2–3× more accurate than Whisper turbo on Hindi, and 3–4× on Kannada and Tamil.
  - Whisper turbo is unusable for Kannada and Tamil: 65–95% WER, and on natural speech it often loops or switches language.
  - Omnilingual is a distant second.
  - On natural IndicVoices speech, Kannada (42.9% WER) and Tamil (37.3%) look poor, but CER is only ~10–11%. Much of the WER comes from agglutinative words, where one wrong suffix makes the whole word wrong. Transcripts are readable but need correction.
- **Hinglish is hard for everything measured** (38–50% on the skeleton score).
  - Nemotron (38.1) and Oriserve's romanized Hinglish-Swift (38.9) are best.
  - IndicConformer sometimes drops English-heavy sentences entirely.
  - Plain WER for Hinglish-Swift is 97% only because it writes everything in Latin script; its skeleton score shows the content is about as good as the best.
  - None of these meet the "real support for code-mixed speech" goal yet.
- **Arabic: the dialect fine-tune helps a lot, but Casablanca stays hard.**
  - The Arabic-dialectal Whisper turbo beats stock Whisper on every dialect: Emirati 51.8 vs 65.6, Moroccan 62.3 vs 83.4, Iraqi 18.4 vs 37.8.
  - Its lahgtna scores (Saudi 9.6, Iraqi 18.4, Yemeni 23.6, Sudanese 23.8) are inflated, because lahgtna is its training corpus.
  - On the independent Casablanca set it is still at 35–62% WER. That is in line with the published leaderboard: even the best open models score 40–48 on Casablanca.
  - On formal MSA, stock Whisper is better (11.3 vs 15.4), so the Arabic pack should keep both and pick by setting.
  - Nemotron streaming is usable for live Arabic captions on MSA (14.7) but weak on dialects. Omnilingual is not usable for Arabic.

<!-- BEGIN:asr-speed -->
Per engine, across every set it ran: median real-time factor (processing time ÷ audio length, includes model load; < 1 is faster than real time), peak memory of the engine process (RSS / macOS footprint, MB; Apple: plus its system speech service), disk size, licence and runtime.

| Model | Median RTF | RTF range | Peak RSS MB | Peak footprint MB | Disk MB | Licence | Runtime |
|---|---|---|---|---|---|---|---|
| apple-sf | 0.25 | 0.25–0.25 | 22 | 12 (+324 system service) | 0 | macOS system API | Apple SFSpeechRecognizer (on-device) |
| hinglish-swift-int8 | 0.10 | 0.10–0.10 | 856 | 831 | 150 | Apache-2.0 (Oriserve) | sherpa-onnx (CPU) |
| indicconformer-int8 | 0.05 | 0.03–0.12 | 665 | 669 | 188 | MIT (AI4Bharat); community ONNX export | sherpa-onnx (CPU) |
| nemotron-stream-560ms-int8 | 0.14 | 0.14–0.15 | 1204 | 1180 | 475 | OpenMDW-1.1 | sherpa-onnx streaming (CPU) |
| omnilingual-300m-int8 | 0.12 | 0.09–0.14 | 1389 | 1368 | 292 | Apache-2.0 | sherpa-onnx (CPU) |
| parakeet-v2-int8 | 0.13 | 0.13–0.13 | 1469 | 1552 | 661 | CC-BY-4.0 | sherpa-onnx (CPU) |
| qwen3-asr-0.6b-int8 | 0.94 | 0.94–0.94 | 1216 | 2558 | 879 | Apache-2.0 | sherpa-onnx (CPU) |
| whisper-turbo-ar-dialectal-q5 | 0.34 | 0.19–2.88 | 854 | 813 | 547 | Apache-2.0 (training data licence unstated) | whisper.cpp (Metal) |
| whisper-turbo-q5 | 0.25 | 0.18–1.04 | 850 | 813 | 574 | MIT | whisper.cpp (Metal) |
<!-- END:asr-speed -->

**Speed and memory notes.**
- **IndicConformer** is the lightest and fastest engine: 0.5–0.7 GB, typically 10–40× faster than real time, on CPU only.
- **Whisper turbo (whisper.cpp, Metal)** needs ~0.8 GB and ran at 0.2–0.9× real time; the high end came from runs competing with the user's apps.
  - On 25 s segments it is comfortably fast enough for a post-meeting pass.
  - It is not a streaming model.
- **Nemotron** streams in 560 ms chunks at ~0.14 RTF, but needs ~1.2 GB.
- **Parakeet** is fast (0.13–0.25 RTF) but peaked at 1.47 GB RSS / 1.55 GB footprint, right at the cap.
- **Apple's recognizer** uses almost no memory in-process; its system service peaked at ~0.3 GB.

**Short clips:** run directly on 3–5 s Casablanca clips, the dialect Whisper took 2.9× real time. The same audio grouped into 25 s segments ran at 0.2–0.5×. **The app must feed Whisper VAD-segmented chunks of 10–30 s, never single short utterances.**

## 5. Apple's built-in speech recognition (macOS-only option)

| Engine | What was found on this Mac | Result |
|---|---|---|
| **SFSpeechRecognizer**, on-device mode | 63 locales listed, incl. **ar-SA, hi-IN, hi-IN-translit** (romanized Hindi) and hi-Latn. **No Kannada, Tamil or other Indian languages; no Arabic dialect locales.** On-device support was true only for English locales (en-US/GB/AE/SA/ID/PH). Arabic and Hindi would use Apple's servers unless the dictation language assets are downloaded in System Settings, which was not done. | English: **8.7% WER, RTF 0.13–0.25, ~0.3 GB** (system service). Arabic, Hindi, Hinglish: not available offline on this Mac. Kannada, Tamil: not supported. |
| **SpeechAnalyzer / SpeechTranscriber / DictationTranscriber** (macOS 26) | **Not measured yet, planned as a later check.** It needs the macOS 26 SDK (Command Line Tools 26.x), which was not installed. The Swift test code is written (`research/apple/Sources/Analyzer.swift`). Third-party reports list 30 SpeechTranscriber locales with **no Arabic or Indian languages**; this is unverified here. | – |
| **Foundation Models** (on-device LLM) for notes | **Not measured yet, planned as a later check** (same SDK requirement). Reported limits: 4,096-token context, Apple Intelligence languages only (no Arabic or Hindi reported). The test tool is written (`research/apple/Sources/AppleNotes.swift`). | – |

**Trade-off.** Apple's engines are free, need no download and use little memory. But they are **macOS-only** (Windows and Linux would need another engine anyway), and on this Mac they offer **no on-device Arabic or Indian languages**, which is exactly Habibi's difference. They could be an optional English engine on Macs, not the foundation.

## 6. Language identification (routing audio to the right model)

<!-- BEGIN:lid -->
Accuracy on the first 15 clips of each set (hinglish counts hi or en as correct). Cell = accuracy, then the most common predicted labels.

| LID model | Set | Accuracy | Predicted labels | Seconds per clip |
|---|---|---|---|---|
| whisper-base-lid | English (LibriSpeech) | 1.00 | en×15 | 0.29 |
| whisper-base-lid | Hindi (FLEURS, read) | 0.93 | hi×14, ur×1 | 0.3 |
| whisper-base-lid | Hindi (IndicVoices, natural) | 0.93 | hi×14, bn×1 | 0.3 |
| whisper-base-lid | Kannada (FLEURS) | 0.80 | kn×12, mr×1, te×1 | 0.3 |
| whisper-base-lid | Kannada (IndicVoices) | 0.33 | kn×5, en×2, mr×2 | 0.29 |
| whisper-base-lid | Tamil (FLEURS) | 0.67 | ta×10, ml×5 | 0.3 |
| whisper-base-lid | Tamil (IndicVoices) | 0.60 | ta×9, ml×3, en×1 | 0.3 |
| whisper-base-lid | Hinglish (MUCS, code-mixed) | 0.93 | hi×13, ar×1, en×1 | 0.3 |
| whisper-base-lid | MSA (FLEURS, read) | 1.00 | ar×15 | 0.3 |
| whisper-base-lid | Egyptian (Casablanca) | 0.80 | ar×12, pt×1, en×1 | 0.31 |
| whisper-base-lid | Gulf, Emirati (Casablanca) | 0.87 | ar×13, pt×1, te×1 | 0.29 |
| whisper-base-lid | Gulf, Saudi (lahgtna)* | 1.00 | ar×15 | 0.3 |
| whisper-base-lid | Levantine, Jordan (Casablanca) | 0.93 | ar×14, en×1 | 0.29 |
| whisper-base-lid | Iraqi (lahgtna)* | 1.00 | ar×15 | 0.3 |
| whisper-base-lid | Maghrebi, Morocco (Casablanca) | 0.60 | ar×9, pt×3, zh×1 | 0.29 |
| whisper-base-lid | Yemeni (lahgtna)* | 1.00 | ar×15 | 0.3 |
| whisper-base-lid | Sudanese (lahgtna)* | 0.93 | ar×14, fa×1 | 0.3 |
| whisper-turbo-lid | English (LibriSpeech) | 1.00 | en×15 | 4.5 |
| whisper-turbo-lid | Hindi (FLEURS, read) | 0.87 | hi×13, ur×2 | 6.35 |
| whisper-turbo-lid | Hindi (IndicVoices, natural) | 0.40 | hi×6, ur×4, en×2 | 5.88 |
| whisper-turbo-lid | Kannada (FLEURS) | 0.00 | ta×14, gu×1 | 5.46 |
| whisper-turbo-lid | Kannada (IndicVoices) | 0.00 | ta×6, en×4, hi×2 | 6.33 |
| whisper-turbo-lid | Tamil (FLEURS) | 1.00 | ta×15 | 6.6 |
| whisper-turbo-lid | Tamil (IndicVoices) | 0.47 | en×8, ta×7 | 8.45 |
| whisper-turbo-lid | Hinglish (MUCS, code-mixed) | 0.73 | hi×11, ur×3, ar×1 | 5.99 |
| whisper-turbo-lid | MSA (FLEURS, read) | 1.00 | ar×15 | 4.37 |
| whisper-turbo-lid | Egyptian (Casablanca) | 0.67 | ar×10, pt×1, en×1 | 6.25 |
| whisper-turbo-lid | Gulf, Emirati (Casablanca) | 0.87 | ar×13, en×1, pt×1 | 4.08 |
| whisper-turbo-lid | Gulf, Saudi (lahgtna)* | 1.00 | ar×15 | 4.09 |
| whisper-turbo-lid | Levantine, Jordan (Casablanca) | 0.93 | ar×14, en×1 | 4.19 |
| whisper-turbo-lid | Iraqi (lahgtna)* | 1.00 | ar×15 | 4.27 |
| whisper-turbo-lid | Maghrebi, Morocco (Casablanca) | 0.73 | ar×11, de×1, nl×1 | 4.1 |
| whisper-turbo-lid | Yemeni (lahgtna)* | 1.00 | ar×15 | 4.85 |
| whisper-turbo-lid | Sudanese (lahgtna)* | 1.00 | ar×15 | 4.09 |
<!-- END:lid -->

- **Arabic vs English vs Hindi:** Whisper **base** (60 MB, ~0.3 s per clip) is good: 87–100% on most Arabic dialects and English, ~93% on Hindi and Hinglish. Moroccan (60%) and short Egyptian clips (80%) get confused with Portuguese and other languages.
- **Kannada and Tamil:** unreliable. Base gets 33–80% on Kannada and 60–67% on Tamil, which it confuses with Malayalam. **Turbo is worse**: it labelled every Kannada clip as Tamil (0%), and it is ~15× slower here because each clip reloads the model.
- **Arabic dialect ID** (picking Egyptian vs Gulf, etc.): **not measured.** The open candidates are PyTorch-only and need an ONNX export first.
- **Conclusion for v1:** let the user choose the language pack and language (with a remembered default). Use automatic ID only to switch between Arabic, English and Hindi within a pack.

## 7. Local meeting-notes model

<!-- BEGIN:notes -->
Three meeting transcripts written for this test (Hinglish; Egyptian Arabic with English; Tamil with English), each with planted decisions and to-dos. Each model wrote notes in English and in the meeting's own language. *Owner recall* = share of planted to-dos whose owner appears under Action items (automatic, rough); quality is graded by hand in the text.

| Model | Licence | Disk MB | Peak RSS / footprint MB | Gen tok/s (median) | Owner recall EN / native (mean) | Status |
|---|---|---|---|---|---|---|
| qwen3-1.7b-q4 | Apache-2.0 | | | | | not measured yet, needs a machine with more free memory (needs more than 1536 MB, stopped at 1602 MB) |
| qwen3.5-2b-q4 | Apache-2.0 | 1222 | 1481 / 783 | 17.4 | 0.92 / 0.67 | measured |
| qwen3.5-4b-q4 | | | | | | not measured yet, needs a machine with more free memory (run research/big_memory_session.sh) |
| gemma4-e2b-q4 | | | | | | not measured yet, needs a machine with more free memory (run research/big_memory_session.sh) |
| jais3-3.7b-q4 | | | | | | not measured yet, needs a machine with more free memory (run research/big_memory_session.sh) |
| apple-fm | | | | | | not measured yet, needs macOS 26 SDK (Command Line Tools 26.x); planned as a later check |
<!-- END:notes -->

**Hand grading of Qwen3.5-2B** (the only model measured; outputs in `research/results/notes/`):

| Transcript | Notes in English | Notes in the meeting's language |
|---|---|---|
| Hinglish | **Good.** Every owner and due date is right. Two errors: it says the influencer plan was "finalized" (it was deferred) and gives the banner task to the "design team" instead of Ananya. | **Good**, natural romanized Hinglish. The banner and release tasks were put under decisions rather than action items. |
| Egyptian Arabic + English | **Poor.** Wrong launch date (15 Nov instead of 12 Nov). The timeline task is given to the wrong person. It invents "confirmed the budget for the new office" and misses the salary cap. | **Unusable.** It invented an attendee ("عبدالله") as the owner of every to-do and gave a wrong date ("end of November"). |
| Tamil + English | **Fair.** Decisions are correct; it misses Meena's task, and Karthik's task is wrong. | **Fair to poor.** The summary is garbled (mistranslated terms; a Persian word leaked in). Action items are mostly right. |

- **Speed:** ~17 tokens/s generation and ~170 tokens/s prompt processing on Metal. Notes for a ~300-word meeting took ~20 s.
- **Memory:** 1.48 GB peak RSS with a 4K context.
- **Verdict:** a 2B model is acceptable for English notes from Hinglish and Tamil-English meetings, and **not acceptable for Arabic**. Notes in the meeting's own language are noticeably worse than English notes.
- **Still to test:** Qwen3-1.7B hit the cap (1.6 GB). The 4B-class models (Qwen3.5-4B, Gemma 4 E2B, Arabic-focused Jais-3-3.7B) need ~2.5–3.5 GB and are queued for the big-memory session. Until they are verified, Arabic notes should rely on the optional bring-your-own cloud key.

## 8. Not measured yet

<!-- BEGIN:not-measured -->
- **Indic-Transcribe-Flex, official (native)** (`itflex-native`): not measured yet, needs a machine with more free memory (run research/big_memory_session.sh).
- **Indic-Transcribe-Flex, official (mixed script)** (`itflex-mixed`): not measured yet, needs a machine with more free memory (run research/big_memory_session.sh).
- **Indic-Transcribe-Flex, official (romanized)** (`itflex-romanized`): not measured yet, needs a machine with more free memory (run research/big_memory_session.sh).
- **Indic-Transcribe-Flex, Hub84 community 8-bit port (native)** (`itflex-port-native`): not measured yet, needs a machine with more free memory (run research/big_memory_session.sh).
- **Indic-Transcribe-Flex, Hub84 community 8-bit port (mixed)** (`itflex-port-mixed`): not measured yet, needs a machine with more free memory (run research/big_memory_session.sh).
- **Indic-Transcribe-Flex, Hub84 community 8-bit port (romanized)** (`itflex-port-romanized`): not measured yet, needs a machine with more free memory (run research/big_memory_session.sh).
- `apple-sf`: Apple has no recognizer for this language. Sets: Kannada (FLEURS); Kannada (IndicVoices); Tamil (FLEURS); Tamil (IndicVoices).
- `apple-sf`: Apple's recognizer for this language is not available offline on this Mac (would send audio to Apple). Sets: Hindi (FLEURS, read); Hindi (IndicVoices, natural); Hinglish (MUCS, code-mixed); MSA (FLEURS, read); Egyptian (Casablanca); Gulf, Emirati (Casablanca); Gulf, Saudi (lahgtna)*; Levantine, Jordan (Casablanca); Iraqi (lahgtna)*; Maghrebi, Morocco (Casablanca); Yemeni (lahgtna)*; Sudanese (lahgtna)*.
- `apple-sf-hinglish-translit`: Apple's recognizer for this language is not available offline on this Mac (would send audio to Apple). Sets: Hinglish (MUCS, code-mixed).
- `cohere-nano-int8`: empty transcripts from the harness (sherpa-onnx Cohere integration unverified), with peak memory near the 1.5 GB cap. Sets: English (LibriSpeech); Hindi (FLEURS, read); Hindi (IndicVoices, natural); Hinglish (MUCS, code-mixed); Levantine, Jordan (Casablanca); Iraqi (lahgtna)*; Yemeni (lahgtna)*.
- `cohere-nano-int8`: needs more than 1.5 GB at once (stopped by the per-job cap). Sets: MSA (FLEURS, read); Egyptian (Casablanca); Gulf, Emirati (Casablanca); Gulf, Saudi (lahgtna)*; Maghrebi, Morocco (Casablanca); Sudanese (lahgtna)*.
- `qwen3-asr-0.6b-int8`: needs more than 1.5 GB at once (stopped by the per-job cap). Sets: English (LibriSpeech); Hindi (FLEURS, read); Hindi (IndicVoices, natural); Hinglish (MUCS, code-mixed); MSA (FLEURS, read); Gulf, Emirati (Casablanca); Gulf, Saudi (lahgtna)*; Levantine, Jordan (Casablanca); Iraqi (lahgtna)*; Maghrebi, Morocco (Casablanca); Yemeni (lahgtna)*; Sudanese (lahgtna)*.
- Apple SpeechAnalyzer / SpeechTranscriber / DictationTranscriber and Apple Foundation Models: not measured yet, planned as a later check (needs the macOS 26 SDK from Command Line Tools 26.x, which was not installed).
<!-- END:not-measured -->

**Indic-Transcribe-Flex.** The licence was accepted and access works, but this model is **not measured yet**:
- **Official code:** loading the official code needed ~5 GB at once and tripped the memory-pressure guard twice.
- **Option A (later check):** the official code with weights loaded straight onto the GPU in fp16, ~2.5 GB peak. It is wired into the big-memory session.
- **Community ONNX ports** (checked, not run; full notes in `research/notes/itflex-ports-check.md`):
  - `adidsh/indic-transcribe-flex-int8-onnx`:
    - its licence file is byte-identical to the original
    - **its tokenizer files differ from the original**
    - its claimed "upstream commit" is actually the ID of the original's config file
    - it ships no inference code
  - `Hub84/indic-transcribe-flex-onnx`:
    - its tokenizer files and licence text match the original
    - its model card **wrongly labels the licence Apache-2.0**
    - its notice **wrongly says the fp32 weights are unchanged**: they are 8-bit quantised
  - Both carry ~1.5 GB of weights, so they are expected to exceed the 1.5 GB cap. The Hub84 port is in the big-memory session, labelled as a community quantised port.

**Big-memory session.** Everything above that is marked "needs a machine with more free memory" runs with one command, `research/big_memory_session.sh`, after quitting Chrome and VS Code. The command is documented in `research/README.md`. It refreshes the tables in this document automatically.

Also not measured in this phase:
- 19 of the 22 scheduled Indian languages (only Hindi, Kannada and Tamil were tested)
- Arabic-English and Arabic-French code-switching (no open test set was fetched)
- Arabizi output
- Levantine beyond Jordan (Syrian, Lebanese, Palestinian)
- Algerian, Tunisian and Libyan Arabic
- speaker diarization accuracy
- WhatsApp voice-note audio (Opus, 16 kHz, phone microphone)
- long-meeting behaviour (drift, memory over an hour)

## 9. What is honestly not good enough yet

1. **Maghrebi, Egyptian and Gulf (Emirati) Arabic on independent data.** The best measured result is 62% WER on Moroccan, and ~50% on Egyptian and Emirati (Casablanca). Transcripts of these meetings would need heavy correction. The best published open models (Cohere Transcribe 2.0, Jais-ASR) are only ~5–10 points better on Casablanca and are bigger.
2. **Code-mixed speech.** Hinglish is at ~38% even on a script-independent score. Arabic-English and Arabic-French code-switching is untested, and only Jais-ASR claims to keep English and French words in Latin script.
3. **Output script choice.** No measured model can switch between native, romanized and mixed script. Romanized Hinglish exists (Oriserve), but is Hindi-only and no more accurate. Indic-Transcribe-Flex is the only model that claims all three modes and is unmeasured. **Arabizi has no ASR model at all**: it would have to be a transliteration step after transcription, with a simple rule table or a small ByT5 model.
4. **Natural Kannada and Tamil speech.** 37–43% WER (CER ~10%): readable, but not "notes-ready" without correction.
5. **Automatic language and dialect ID.** It confuses Kannada and Tamil with neighbouring languages, and Arabic dialect ID is unmeasured. The user has to choose.
6. **Local notes for Arabic meetings.** The 2B model invents people and dates. The 4B models are not yet verified on this hardware class.
7. **8 GB Macs with a browser open** have about 1.5 GB to spare. That fits one speech model *or* the notes model at a time, not both, and rules out the strongest models (1.2B+ ASR, 4B LLMs). The app must load models one at a time, transcribe first and summarise after.
8. **Coverage.** 19 Indian languages, several Arabic dialects, diarization and WhatsApp audio are untested (section 8).

## 10. Recommended stack for version 1

**Runtime: sherpa-onnx + whisper.cpp + llama.cpp, all from Rust.**

| Runtime | Version | Role | Why |
|---|---|---|---|
| **sherpa-onnx** | 2.0.4, Apache-2.0 | IndicConformer (NeMo CTC), Nemotron streaming, Parakeet, Omnilingual, Silero VAD, speaker diarization, Whisper language ID | Prebuilt for macOS, Windows and Linux. Official Rust crate, plus C, Swift and C# APIs. No Python. Every measured non-Whisper model ran on it unchanged, on CPU. |
| **whisper.cpp** | 1.9.6, MIT | Whisper models, incl. the Arabic dialect fine-tune | Metal on macOS, CPU/Vulkan/CUDA elsewhere. Whisper fine-tunes convert to ggml with its own script, and many conversions are already published. Rust: `whisper-rs`. |
| **llama.cpp** | MIT | Notes LLM | Same reasons. Rust: `llama-cpp-2`. |

ONNX Runtime alone would mean writing decoding, feature extraction and VAD ourselves, which sherpa-onnx already does. CTranslate2/faster-whisper needs Python. MLX, Core ML and WhisperKit are Mac-only.

**Conversions:**
- **IndicConformer** needed a NeMo→ONNX export. A working community export exists, and sherpa-onnx's own `scripts/nemo` exporters can reproduce it.
- **Whisper fine-tunes** need `convert-h5-to-ggml.py`, already done for the Arabic model.
- **Indic-Transcribe-Flex** (Canary architecture) has no sherpa-onnx support. Its community ONNX ports need the checks above, or an export of our own.

**App framework: Tauri 2 (Rust core, web UI). Recommended over Swift-native and Electron.**

- **System audio on macOS:** Core Audio **process taps** (`AudioHardwareCreateProcessTap`, macOS 14.2+), through the `cidre` crate. They need only the "System Audio Recording" permission rather than Screen Recording. Meetily (MIT, Tauri) ships exactly this. ScreenCaptureKit is the fallback. Microphone input via `cpal`.
- **Later platforms:** Windows uses WASAPI loopback via `cpal` (per-process loopback on Windows 10 2004+). Linux uses PipeWire / PulseAudio monitor sources. The Rust core stays the same.
- **Engines:** all three runtimes have Rust bindings, so the transcription core is one shared Rust crate across platforms.
- **UI:** Arabic right-to-left layout, mixed-direction text (Arabic with English terms), and fonts for Indian scripts incl. Ol Chiki and Meetei Mayek are easiest in a web view (`dir="auto"`, CSS logical properties).
- **Why not Swift-native:** it would give the best macOS integration, but the core would have to be rewritten for Windows and Linux. Apple's speech APIs don't cover Habibi's languages offline anyway.
- **Why not Electron:** an extra ~150–300 MB of RAM on machines where every 100 MB matters.

**Models for v1** (sizes are the download per pack):

| Pack | Live captions (streaming) | Final transcript (after each segment / meeting) | Download |
|---|---|---|---|
| Core (always) | – | Silero VAD, Whisper base for language ID, pyannote segmentation + 3D-Speaker embeddings (diarization) | ~100 MB |
| English | Nemotron 3.5 streaming | Parakeet TDT 0.6B v2 (or Whisper turbo) | ~0.5–1 GB |
| Indian | Nemotron 3.5 for Hindi/Hinglish; IndicConformer in short chunks for other languages | IndicConformer for the chosen language (22 available, ~190 MB each). Hinglish: Nemotron or Whisper turbo, until Indic-Transcribe-Flex is measured. | 0.2–1 GB |
| Arabic | Nemotron 3.5 streaming (MSA-leaning) | Whisper turbo Arabic-dialectal v2; stock Whisper turbo for MSA; optional Arabizi transliteration step | 0.5–1.1 GB |
| Notes | – | Qwen3.5-2B Q4 (1.2 GB) default; a 4B option once verified; bring-your-own cloud key optional | 1.2 GB+ |

**Order of work on an 8 GB machine:** capture → VAD → live captions, using one streaming model only. Once the meeting ends: unload the streaming model, run the final-pass model, unload it, then run diarization and the notes LLM. Never keep two big models resident.

**Licence obligations to build into the app's About screen:**
- CC-BY-4.0 attribution for Parakeet, NVIDIA embeddings, IndicVoices-derived weights and FLEURS-based evaluations.
- The OpenMDW-1.1 notice for Nemotron.
- If Indic-Transcribe is ever shipped, the exact line "Built with Indic-Transcribe-Flex from Bodhan AI / AI4Bharat", shown as prominently as any other model credit.

## 11. Later checks

1. **Big-memory session** (`research/big_memory_session.sh`):
   - Indic-Transcribe-Flex, official (option A) and Hub84 port
   - Cohere Transcribe nano and Qwen3-ASR
   - Qwen3-1.7B, Qwen3.5-4B, Gemma 4 E2B and Jais-3-3.7B for notes
2. **Apple SpeechAnalyzer and Foundation Models** after installing Command Line Tools 26.x (`softwareupdate`). Test code is ready in `research/apple/`. Also add Arabic and Hindi dictation in System Settings to measure SFSpeechRecognizer offline in those languages.
3. **Coverage gaps:**
   - more Indian languages (the IndicVoices configs exist for all 22)
   - Arabic code-switching (ArzEn and Mixat test sets)
   - Algerian and Tunisian Arabic (Casablanca Algeria; TunSwitch)
   - WhatsApp voice notes
   - diarization accuracy
   - hour-long meetings
4. **Arabic dialect ID:** export `badrex/mms-300m-arabic-dialect-identifier` or the NADI-2026 models to ONNX and measure.
5. **Larger test samples** (100+ clips per set) before any final model choice per dialect.

## 12. Licences

**Models measured or recommended**

| Model | Licence | OK for an open-source app? |
|---|---|---|
| AI4Bharat IndicConformer (and the community sherpa-onnx export) | MIT (export tagged Apache-2.0) | Yes |
| OpenAI Whisper large-v3-turbo, base | MIT | Yes |
| Whisper turbo Arabic-dialectal v2 (oddadmix) and its ggml conversion | Apache-2.0; training-data licence unstated | Yes; flag the data question |
| NVIDIA Parakeet TDT 0.6B v2 | CC-BY-4.0 | Yes, with attribution |
| NVIDIA Nemotron 3.5 ASR streaming | OpenMDW-1.1 | Yes, ship licence + notices |
| Meta Omnilingual ASR | Apache-2.0 | Yes |
| Oriserve Whisper-Hindi2Hinglish | Apache-2.0 | Yes |
| Cohere Transcribe 2.0 nano, Qwen3-ASR | Apache-2.0 | Yes |
| Qwen3.5-2B / 4B, Qwen3-1.7B, Gemma 4, Jais-3 | Apache-2.0 | Yes |
| pyannote segmentation-3.0 / 3D-Speaker | MIT / Apache-2.0 | Yes |
| sherpa-onnx / whisper.cpp / llama.cpp | Apache-2.0 / MIT / MIT | Yes |
| Bodhan AI Indic-Transcribe-Flex / Core | Indic Open Model License v1.0 | Yes as an optional download, with conditions (below) |

**Excluded (licence does not allow free use in an open-source app):**
- **MBZUAI ArTST, all versions:** changed from MIT to CC-BY-NC-4.0 on 2025-09-10. Older MIT-tagged revisions exist, but relying on them is a legal call.
- AI71 Sirocco-ASR (top of the Arabic leaderboard, but NC)
- Meta SeamlessM4T and MMS-1b-all (NC)
- MMS-LID (NC)
- Moonshine Arabic (non-commercial community licence)
- Audar-ASR Turbo (no redistribution)
- Nawah Arabic ASR (no licence)
- the Emirati and Yemeni Whisper fine-tunes under CC-BY-NC-SA
- AI4Bharat indic-seamless (NC)
- Sarvam-1 (research-only)
- Aya Expanse / tiny-aya (NC)

**Test data:** Casablanca is CC-BY-NC-ND (evaluation only), and lahgtna's licence is unstated. Both were used only for local evaluation and are not redistributed.

**Indic Open Model License v1.0 (Bodhan AI / AI4Bharat Indic-Transcribe), plain-English summary.** Read from the full public text, version 1.0 dated 5 September 2026, at
https://github.com/Bodhan-AI/bodhan-model-info/blob/main/licenses/indic-open-model-license/v1/Indic_Open_Model_License.md.
That is the copy the Hugging Face gate links to; the Hugging Face copy itself can only be read after accepting. This is not legal advice.

- **Can an open-source app let users download and use it?** Yes. "Distribute" includes making the model available for download, and the preamble names "an ASR model inside a meeting-transcription product" as an intended use. Each copy distributed must include the unaltered licence text.
- **Attribution:** the app's user-facing interface must show "Built with [Model Name] from Bodhan AI / AI4Bharat", at least as prominently as any other third-party credit. Bodhan can ask for wording changes, to be made within 30 days.
- **Commercial use:** allowed "at any scale". The only exception is a separate licence above 500 million monthly active users or US$250 million annual revenue.
- **Share-alike:** fine-tuned, quantised or merged versions given to others must use this exact licence. Habibi's own code can stay MIT; only the model files carry this licence.
- **Hosting as an API or service for others:** needs Bodhan's prior written approval and a commercial agreement, unless the derivative is published under this licence within 90 days. Running it locally inside the app doesn't count as hosting.
- **Prohibited uses:** include weapons, mass surveillance, disinformation, voice impersonation without consent, robocalls and certain AI-companion products. The list can be extended with 30 days' public notice.
- **Other terms:**
  - no warranty, and the user indemnifies Bodhan
  - patent retaliation
  - termination after a 30-day cure period (immediate for some breaches)
  - Indian law, with arbitration in Chennai
  - the base model's (NVIDIA Canary-1b-v2, CC-BY-4.0) terms also apply
- **It is not an OSI-approved open-source licence.** Recommendation: offer it only as an optional, separately downloaded language pack with the credit line in the UI, not as a bundled default.

## 13. What was installed on this Mac, and how to remove it

| What | Where | Remove with |
|---|---|---|
| Homebrew `whisper.cpp` 1.9.6 and `llama.cpp` 1.1.1 (pulled in `ggml`, `libomp`) | /opt/homebrew | `brew uninstall whisper.cpp llama.cpp` then, if nothing else needs them (`brew uses --installed ggml libomp`), `brew uninstall ggml libomp` |
| Hugging Face login token (from `hf auth login`) | ~/.cache/huggingface/token and ~/.cache/huggingface/stored_tokens | `research/.venv/bin/hf auth logout` |
| Hugging Face cache entries from the research | ~/.cache/huggingface/hub/datasets--openslr--librispeech_asr, datasets--dianavdavidson--MUCS-Hinglish, models--parismitaglobalsolutions--indicconformer-sherpa-onnx, and models--bodhan-ai--indic-transcribe-flex (small files; the big-memory session downloads 4.7 GB of weights here and deletes them afterwards) | `rm -rf ~/.cache/huggingface/hub/{datasets--openslr--librispeech_asr,datasets--dianavdavidson--MUCS-Hinglish,models--parismitaglobalsolutions--indicconformer-sherpa-onnx,models--bodhan-ai--indic-transcribe-flex}` |
| uv download cache (packages for the research venvs) | ~/.cache/uv | `uv cache clean` (this also clears cache used by other uv projects) |
| Speech-recognition permission granted to the Apple test tool / Terminal | System Settings → Privacy & Security → Speech Recognition | Switch it off there, or `tccutil reset SpeechRecognition` |
| Everything inside the repo that is gitignored: test audio, models, Python environments, raw outputs, built Apple tools | research/data, research/models, research/.venv, research/itf-env, research/results/raw, research/apple/bin | `rm -rf research/{data,models,.venv,itf-env,results/raw,apple/bin}` |

**Not installed:** Command Line Tools 26.6 (deferred). **Left untouched:** the pre-existing `models--docling-project--*` entries in the Hugging Face cache.

## 14. Reproducing

See `research/README.md` for setup, the safety limits, and every command. In short:
- `uv run python fetch_data.py …` gets the test clips
- `./get_model.sh …` downloads a model
- `uv run python run_matrix.py` runs every model on every set
- `uv run python lid_bench.py …` and `notes_bench.py …` run language ID and the notes test
- `uv run python make_doc.py` refreshes the tables above from `research/results/`
