
### ar-egy-casa

| Model | WER % | CER % | RTF | Peak mem MB (RSS / footprint / daemon) | Disk MB | Licence | Runtime |
|---|---|---|---|---|---|---|---|
| whisper-turbo-ar-dialectal-q5 | 48.7 | 19.1 | 2.884 | 702 / 800 / – | 547 | Apache-2.0 (training data licence unstated) | whisper.cpp (Metal) |

### ar-egy-casa-g25

| Model | WER % | CER % | RTF | Peak mem MB (RSS / footprint / daemon) | Disk MB | Licence | Runtime |
|---|---|---|---|---|---|---|---|
| whisper-turbo-ar-dialectal-q5 | 50.3 | 19.9 | 0.463 | 843 / 800 / – | 547 | Apache-2.0 (training data licence unstated) | whisper.cpp (Metal) |
| whisper-turbo-q5 | 53.9 | 23.5 | 0.21 | 800 / 807 / – | 574 | MIT | whisper.cpp (Metal) |
| nemotron-stream-560ms-int8 | 60.5 | 32.7 | 0.138 | 1077 / 1175 / – | 475 | OpenMDW-1.1 | sherpa-onnx streaming (CPU) |
| qwen3-asr-0.6b-int8 | 68.8 | 33.8 | 0.456 | 1716 / 2558 / – | 879 | Apache-2.0 | sherpa-onnx (CPU) |
| omnilingual-300m-int8 | 79.6 | 46.8 | 0.104 | 1098 / 1073 / – | 292 | Apache-2.0 | sherpa-onnx (CPU) |
| apple-sf | — | — | — | — | — | macOS system API | Apple SFSpeechRecognizer (on-device) — **not run: main/AppleASR.swift:42: Fatal error: ar-SA: on-device recognition not available (would need Apple servers)** |
| cohere-nano-int8 | — | — | — | — | — | Apache-2.0 | sherpa-onnx (CPU) — **not run: not measured: empty output (engine ran but returned no text on any clip)** |

### ar-fleurs

| Model | WER % | CER % | RTF | Peak mem MB (RSS / footprint / daemon) | Disk MB | Licence | Runtime |
|---|---|---|---|---|---|---|---|
| whisper-turbo-q5 | 11.3 | 2.7 | 0.272 | 762 / 805 / – | 574 | MIT | whisper.cpp (Metal) |
| nemotron-stream-560ms-int8 | 14.7 | 7.0 | 0.139 | 1204 / 1179 / – | 475 | OpenMDW-1.1 | sherpa-onnx streaming (CPU) |
| whisper-turbo-ar-dialectal-q5 | 15.4 | 4.0 | 0.609 | 769 / 800 / – | 547 | Apache-2.0 (training data licence unstated) | whisper.cpp (Metal) |
| omnilingual-300m-int8 | 25.7 | 6.2 | 0.09 | 1243 / 1218 / – | 292 | Apache-2.0 | sherpa-onnx (CPU) |
| qwen3-asr-0.6b-int8 | 29.4 | 9.8 | 0.279 | 2162 / 2401 / – | 879 | Apache-2.0 | sherpa-onnx (CPU) |
| apple-sf | — | — | — | — | — | macOS system API | Apple SFSpeechRecognizer (on-device) — **not run: main/AppleASR.swift:42: Fatal error: ar-SA: on-device recognition not available (would need Apple servers)** |
| cohere-nano-int8 | — | — | — | — | — | Apache-2.0 | sherpa-onnx (CPU) — **not run: not measured: empty output (engine ran but returned no text on any clip)** |

### ar-irq-lahg

| Model | WER % | CER % | RTF | Peak mem MB (RSS / footprint / daemon) | Disk MB | Licence | Runtime |
|---|---|---|---|---|---|---|---|
| whisper-turbo-ar-dialectal-q5 | 18.4 | 5.1 | 0.211 | 832 / 813 / – | 547 | Apache-2.0 (training data licence unstated) | whisper.cpp (Metal) |
| whisper-turbo-q5 | 37.8 | 15.3 | 0.226 | 804 / 807 / – | 574 | MIT | whisper.cpp (Metal) |
| nemotron-stream-560ms-int8 | 42.1 | 13.8 | 0.14 | 1175 / 1176 / – | 475 | OpenMDW-1.1 | sherpa-onnx streaming (CPU) |
| qwen3-asr-0.6b-int8 | 47.9 | 16.5 | 0.366 | 2413 / 2899 / – | 879 | Apache-2.0 | sherpa-onnx (CPU) |
| omnilingual-300m-int8 | 87.2 | 58.7 | 0.098 | 1299 / 1274 / – | 292 | Apache-2.0 | sherpa-onnx (CPU) |
| apple-sf | — | — | — | — | — | macOS system API | Apple SFSpeechRecognizer (on-device) — **not run: main/AppleASR.swift:42: Fatal error: ar-SA: on-device recognition not available (would need Apple servers)** |
| cohere-nano-int8 | — | — | — | — | — | Apache-2.0 | sherpa-onnx (CPU) — **not run: not measured: empty output (engine ran but returned no text on any clip)** |

### ar-jor-casa-g25

| Model | WER % | CER % | RTF | Peak mem MB (RSS / footprint / daemon) | Disk MB | Licence | Runtime |
|---|---|---|---|---|---|---|---|
| whisper-turbo-ar-dialectal-q5 | 35.0 | 12.5 | 0.452 | 850 / 802 / – | 547 | Apache-2.0 (training data licence unstated) | whisper.cpp (Metal) |
| whisper-turbo-q5 | 40.4 | 14.0 | 0.207 | 840 / 809 / – | 574 | MIT | whisper.cpp (Metal) |
| qwen3-asr-0.6b-int8 | 50.0 | 19.4 | 0.347 | 2260 / 2175 / – | 879 | Apache-2.0 | sherpa-onnx (CPU) |
| nemotron-stream-560ms-int8 | 52.5 | 22.8 | 0.142 | 1198 / 1175 / – | 475 | OpenMDW-1.1 | sherpa-onnx streaming (CPU) |
| omnilingual-300m-int8 | 68.9 | 33.8 | 0.126 | 1113 / 1089 / – | 292 | Apache-2.0 | sherpa-onnx (CPU) |
| apple-sf | — | — | — | — | — | macOS system API | Apple SFSpeechRecognizer (on-device) — **not run: main/AppleASR.swift:42: Fatal error: ar-SA: on-device recognition not available (would need Apple servers)** |
| cohere-nano-int8 | — | — | — | — | — | Apache-2.0 | sherpa-onnx (CPU) — **not run: not measured: empty output (engine ran but returned no text on any clip)** |

### ar-mor-casa-g25

| Model | WER % | CER % | RTF | Peak mem MB (RSS / footprint / daemon) | Disk MB | Licence | Runtime |
|---|---|---|---|---|---|---|---|
| whisper-turbo-ar-dialectal-q5 | 62.3 | 23.2 | 0.757 | 854 / 807 / – | 547 | Apache-2.0 (training data licence unstated) | whisper.cpp (Metal) |
| whisper-turbo-q5 | 83.4 | 33.9 | 0.229 | 782 / 808 / – | 574 | MIT | whisper.cpp (Metal) |
| nemotron-stream-560ms-int8 | 86.4 | 46.5 | 0.142 | 1200 / 1175 / – | 475 | OpenMDW-1.1 | sherpa-onnx streaming (CPU) |
| qwen3-asr-0.6b-int8 | 92.4 | 50.6 | 0.665 | 1819 / 2071 / – | 879 | Apache-2.0 | sherpa-onnx (CPU) |
| omnilingual-300m-int8 | 98.0 | 83.6 | 0.144 | 1097 / 1072 / – | 292 | Apache-2.0 | sherpa-onnx (CPU) |
| apple-sf | — | — | — | — | — | macOS system API | Apple SFSpeechRecognizer (on-device) — **not run: main/AppleASR.swift:42: Fatal error: ar-SA: on-device recognition not available (would need Apple servers)** |
| cohere-nano-int8 | — | — | — | — | — | Apache-2.0 | sherpa-onnx (CPU) — **not run: not measured: empty output (engine ran but returned no text on any clip)** |

### ar-sau-lahg

| Model | WER % | CER % | RTF | Peak mem MB (RSS / footprint / daemon) | Disk MB | Licence | Runtime |
|---|---|---|---|---|---|---|---|
| whisper-turbo-ar-dialectal-q5 | 9.6 | 3.3 | 0.23 | 771 / 809 / – | 547 | Apache-2.0 (training data licence unstated) | whisper.cpp (Metal) |
| whisper-turbo-q5 | 21.7 | 8.1 | 0.252 | 783 / 807 / – | 574 | MIT | whisper.cpp (Metal) |
| nemotron-stream-560ms-int8 | 26.4 | 9.6 | 0.142 | 1199 / 1176 / – | 475 | OpenMDW-1.1 | sherpa-onnx streaming (CPU) |
| qwen3-asr-0.6b-int8 | 37.2 | 13.5 | 0.474 | 2037 / 2681 / – | 879 | Apache-2.0 | sherpa-onnx (CPU) |
| omnilingual-300m-int8 | 68.2 | 36.9 | 0.129 | 1363 / 1338 / – | 292 | Apache-2.0 | sherpa-onnx (CPU) |
| apple-sf | — | — | — | — | — | macOS system API | Apple SFSpeechRecognizer (on-device) — **not run: main/AppleASR.swift:42: Fatal error: ar-SA: on-device recognition not available (would need Apple servers)** |
| cohere-nano-int8 | — | — | — | — | — | Apache-2.0 | sherpa-onnx (CPU) — **not run: not measured: empty output (engine ran but returned no text on any clip)** |

### ar-sud-lahg

| Model | WER % | CER % | RTF | Peak mem MB (RSS / footprint / daemon) | Disk MB | Licence | Runtime |
|---|---|---|---|---|---|---|---|
| whisper-turbo-ar-dialectal-q5 | 23.8 | 10.1 | 0.237 | 840 / 806 / – | 547 | Apache-2.0 (training data licence unstated) | whisper.cpp (Metal) |
| whisper-turbo-q5 | 32.7 | 13.5 | 0.235 | 777 / 808 / – | 574 | MIT | whisper.cpp (Metal) |
| nemotron-stream-560ms-int8 | 39.0 | 18.8 | 0.139 | 1143 / 1178 / – | 475 | OpenMDW-1.1 | sherpa-onnx streaming (CPU) |
| qwen3-asr-0.6b-int8 | 45.9 | 23.5 | 0.333 | 2169 / 2647 / – | 879 | Apache-2.0 | sherpa-onnx (CPU) |
| omnilingual-300m-int8 | 63.8 | 43.5 | 0.133 | 1184 / 1159 / – | 292 | Apache-2.0 | sherpa-onnx (CPU) |
| apple-sf | — | — | — | — | — | macOS system API | Apple SFSpeechRecognizer (on-device) — **not run: main/AppleASR.swift:42: Fatal error: ar-SA: on-device recognition not available (would need Apple servers)** |
| cohere-nano-int8 | — | — | — | — | — | Apache-2.0 | sherpa-onnx (CPU) — **not run: not measured: empty output (engine ran but returned no text on any clip)** |

### ar-uae-casa-g25

| Model | WER % | CER % | RTF | Peak mem MB (RSS / footprint / daemon) | Disk MB | Licence | Runtime |
|---|---|---|---|---|---|---|---|
| whisper-turbo-ar-dialectal-q5 | 51.8 | 18.9 | 0.192 | 757 / 797 / – | 547 | Apache-2.0 (training data licence unstated) | whisper.cpp (Metal) |
| nemotron-stream-560ms-int8 | 64.9 | 27.8 | 0.148 | 1199 / 1176 / – | 475 | OpenMDW-1.1 | sherpa-onnx streaming (CPU) |
| whisper-turbo-q5 | 65.6 | 37.4 | 0.181 | 759 / 809 / – | 574 | MIT | whisper.cpp (Metal) |
| qwen3-asr-0.6b-int8 | 66.7 | 28.1 | 0.405 | 2079 / 2283 / – | 879 | Apache-2.0 | sherpa-onnx (CPU) |
| omnilingual-300m-int8 | 81.9 | 40.2 | 0.137 | 1109 / 1085 / – | 292 | Apache-2.0 | sherpa-onnx (CPU) |
| apple-sf | — | — | — | — | — | macOS system API | Apple SFSpeechRecognizer (on-device) — **not run: main/AppleASR.swift:42: Fatal error: ar-SA: on-device recognition not available (would need Apple servers)** |
| cohere-nano-int8 | — | — | — | — | — | Apache-2.0 | sherpa-onnx (CPU) — **not run: not measured: empty output (engine ran but returned no text on any clip)** |

### ar-yem-lahg

| Model | WER % | CER % | RTF | Peak mem MB (RSS / footprint / daemon) | Disk MB | Licence | Runtime |
|---|---|---|---|---|---|---|---|
| whisper-turbo-ar-dialectal-q5 | 23.6 | 8.2 | 0.195 | 810 / 809 / – | 547 | Apache-2.0 (training data licence unstated) | whisper.cpp (Metal) |
| whisper-turbo-q5 | 30.6 | 14.7 | 0.19 | 766 / 808 / – | 574 | MIT | whisper.cpp (Metal) |
| nemotron-stream-560ms-int8 | 34.6 | 13.6 | 0.14 | 1203 / 1178 / – | 475 | OpenMDW-1.1 | sherpa-onnx streaming (CPU) |
| qwen3-asr-0.6b-int8 | 43.3 | 17.5 | 0.31 | 2385 / 2833 / – | 879 | Apache-2.0 | sherpa-onnx (CPU) |
| omnilingual-300m-int8 | 57.9 | 35.4 | 0.131 | 1248 / 1284 / – | 292 | Apache-2.0 | sherpa-onnx (CPU) |
| apple-sf | — | — | — | — | — | macOS system API | Apple SFSpeechRecognizer (on-device) — **not run: main/AppleASR.swift:42: Fatal error: ar-SA: on-device recognition not available (would need Apple servers)** |
| cohere-nano-int8 | — | — | — | — | — | Apache-2.0 | sherpa-onnx (CPU) — **not run: not measured: empty output (engine ran but returned no text on any clip)** |

### en-libri

| Model | WER % | CER % | RTF | Peak mem MB (RSS / footprint / daemon) | Disk MB | Licence | Runtime |
|---|---|---|---|---|---|---|---|
| parakeet-v2-int8 | 1.6 | 0.6 | 0.127 | 1469 / 1552 / – | 661 | CC-BY-4.0 | sherpa-onnx (CPU) |
| whisper-turbo-q5 | 2.0 | 0.7 | 0.797 | 839 / 810 / – | 574 | MIT | whisper.cpp (Metal) |
| qwen3-asr-0.6b-int8 | 3.1 | 1.0 | 0.259 | 2306 / 2564 / – | 879 | Apache-2.0 | sherpa-onnx (CPU) |
| nemotron-stream-560ms-int8 | 4.3 | 1.3 | 0.151 | 1179 / 1179 / – | 475 | OpenMDW-1.1 | sherpa-onnx streaming (CPU) |
| omnilingual-300m-int8 | 5.3 | 1.7 | 0.116 | 1201 / 1176 / – | 292 | Apache-2.0 | sherpa-onnx (CPU) |
| apple-sf | 8.7 | 2.8 | 0.246 | 22 / 12 / 324 | 0 | macOS system API | Apple SFSpeechRecognizer (on-device) |
| cohere-nano-int8 | — | — | — | — | — | Apache-2.0 | sherpa-onnx (CPU) — **not run: not measured: empty output (engine ran but returned no text on any clip)** |

### hi-fleurs

| Model | WER % | CER % | RTF | Peak mem MB (RSS / footprint / daemon) | Disk MB | Licence | Runtime |
|---|---|---|---|---|---|---|---|
| indicconformer-int8 | 11.4 | 4.9 | 0.086 | 480 / 619 / – | 188 | MIT (AI4Bharat); community ONNX export | sherpa-onnx (CPU) |
| nemotron-stream-560ms-int8 | 14.3 | 6.7 | 0.141 | 1072 / 1180 / – | 475 | OpenMDW-1.1 | sherpa-onnx streaming (CPU) |
| qwen3-asr-0.6b-int8 | 22.9 | 9.2 | 0.591 | 2267 / 2625 / – | 879 | Apache-2.0 | sherpa-onnx (CPU) |
| omnilingual-300m-int8 | 24.1 | 7.9 | 0.124 | 1255 / 1203 / – | 292 | Apache-2.0 | sherpa-onnx (CPU) |
| whisper-turbo-q5 | 31.8 | 15.1 | 0.644 | 776 / 809 / – | 574 | MIT | whisper.cpp (Metal) |
| apple-sf | — | — | — | — | — | macOS system API | Apple SFSpeechRecognizer (on-device) — **not run: main/AppleASR.swift:42: Fatal error: hi-IN: on-device recognition not available (would need Apple servers)** |
| cohere-nano-int8 | — | — | — | — | — | Apache-2.0 | sherpa-onnx (CPU) — **not run: not measured: empty output (engine ran but returned no text on any clip)** |
| itflex-mixed | — | — | — | — | — | Indic Open Model License v1.0 (custom, attribution + share-alike) | PyTorch MPS fp16, direct-to-GPU loading (official repo code; research only) — **not run: not measured: ran out of memory on this Mac** |
| itflex-native | — | — | — | — | — | Indic Open Model License v1.0 (custom, attribution + share-alike) | PyTorch MPS fp16, direct-to-GPU loading (official repo code; research only) — **not run: not measured: ran out of memory on this Mac** |
| itflex-port-mixed | — | — | — | — | — | Indic Open Model License v1.0 (port card wrongly says Apache-2.0) | ONNX Runtime CPU (COMMUNITY 8-bit port Hub84/indic-transcribe-flex-onnx) — **not run: not measured: empty output (engine ran but returned no text on any clip)** |
| itflex-port-native | — | — | — | — | — | Indic Open Model License v1.0 (port card wrongly says Apache-2.0) | ONNX Runtime CPU (COMMUNITY 8-bit port Hub84/indic-transcribe-flex-onnx) — **not run: not measured: empty output (engine ran but returned no text on any clip)** |
| itflex-port-romanized | — | — | — | — | — | Indic Open Model License v1.0 (port card wrongly says Apache-2.0) | ONNX Runtime CPU (COMMUNITY 8-bit port Hub84/indic-transcribe-flex-onnx) — **not run: not measured: empty output (engine ran but returned no text on any clip)** |
| itflex-romanized | — | — | — | — | — | Indic Open Model License v1.0 (custom, attribution + share-alike) | PyTorch MPS fp16, direct-to-GPU loading (official repo code; research only) — **not run: not measured: ran out of memory on this Mac** |

### hi-indicvoices

| Model | WER % | CER % | RTF | Peak mem MB (RSS / footprint / daemon) | Disk MB | Licence | Runtime |
|---|---|---|---|---|---|---|---|
| indicconformer-int8 | 18.9 | 8.8 | 0.04 | 640 / 614 / – | 188 | MIT (AI4Bharat); community ONNX export | sherpa-onnx (CPU) |
| nemotron-stream-560ms-int8 | 30.2 | 19.0 | 0.152 | 1202 / 1179 / – | 475 | OpenMDW-1.1 | sherpa-onnx streaming (CPU) |
| omnilingual-300m-int8 | 40.7 | 19.0 | 0.119 | 1183 / 1190 / – | 292 | Apache-2.0 | sherpa-onnx (CPU) |
| qwen3-asr-0.6b-int8 | 40.9 | 28.7 | 0.556 | 2168 / 2323 / – | 879 | Apache-2.0 | sherpa-onnx (CPU) |
| whisper-turbo-q5 | 41.2 | 24.4 | 0.578 | 812 / 812 / – | 574 | MIT | whisper.cpp (Metal) |
| apple-sf | — | — | — | — | — | macOS system API | Apple SFSpeechRecognizer (on-device) — **not run: main/AppleASR.swift:42: Fatal error: hi-IN: on-device recognition not available (would need Apple servers)** |
| cohere-nano-int8 | — | — | — | — | — | Apache-2.0 | sherpa-onnx (CPU) — **not run: not measured: empty output (engine ran but returned no text on any clip)** |
| itflex-mixed | — | — | — | — | — | Indic Open Model License v1.0 (custom, attribution + share-alike) | PyTorch MPS fp16, direct-to-GPU loading (official repo code; research only) — **not run: not measured: ran out of memory on this Mac** |
| itflex-native | — | — | — | — | — | Indic Open Model License v1.0 (custom, attribution + share-alike) | PyTorch MPS fp16, direct-to-GPU loading (official repo code; research only) — **not run: not measured: ran out of memory on this Mac** |
| itflex-port-mixed | — | — | — | — | — | Indic Open Model License v1.0 (port card wrongly says Apache-2.0) | ONNX Runtime CPU (COMMUNITY 8-bit port Hub84/indic-transcribe-flex-onnx) — **not run: not measured: empty output (engine ran but returned no text on any clip)** |
| itflex-port-native | — | — | — | — | — | Indic Open Model License v1.0 (port card wrongly says Apache-2.0) | ONNX Runtime CPU (COMMUNITY 8-bit port Hub84/indic-transcribe-flex-onnx) — **not run: not measured: empty output (engine ran but returned no text on any clip)** |
| itflex-port-romanized | — | — | — | — | — | Indic Open Model License v1.0 (port card wrongly says Apache-2.0) | ONNX Runtime CPU (COMMUNITY 8-bit port Hub84/indic-transcribe-flex-onnx) — **not run: not measured: empty output (engine ran but returned no text on any clip)** |
| itflex-romanized | — | — | — | — | — | Indic Open Model License v1.0 (custom, attribution + share-alike) | PyTorch MPS fp16, direct-to-GPU loading (official repo code; research only) — **not run: not measured: ran out of memory on this Mac** |

### hinglish-mucs

| Model | WER % | CER % | skeleton WER/CER % | RTF | Peak mem MB (RSS / footprint / daemon) | Disk MB | Licence | Runtime |
|---|---|---|---|---|---|---|---|---|
| indicconformer-int8 | 58.2 | 51.6 | 45.1 / 34.7 | 0.068 | 513 / 562 / – | 188 | MIT (AI4Bharat); community ONNX export | sherpa-onnx (CPU) |

### hinglish-mucs-g25

| Model | WER % | CER % | skeleton WER/CER % | RTF | Peak mem MB (RSS / footprint / daemon) | Disk MB | Licence | Runtime |
|---|---|---|---|---|---|---|---|---|
| nemotron-stream-560ms-int8 | 54.7 | 48.9 | 38.1 / 23.8 | 0.14 | 1203 / 1178 / – | 475 | OpenMDW-1.1 | sherpa-onnx streaming (CPU) |
| whisper-turbo-q5 | 55.0 | 42.5 | 41.9 / 28.6 | 0.219 | 790 / 807 / – | 574 | MIT | whisper.cpp (Metal) |
| qwen3-asr-0.6b-int8 | 56.6 | 49.7 | 44.1 / 27.9 | 0.63 | 2073 / 2796 / – | 879 | Apache-2.0 | sherpa-onnx (CPU) |
| indicconformer-int8 | 58.4 | 49.9 | 44.1 / 28.8 | 0.113 | 628 / 669 / – | 188 | MIT (AI4Bharat); community ONNX export | sherpa-onnx (CPU) |
| omnilingual-300m-int8 | 63.5 | 48.5 | 50.3 / 29.0 | 0.135 | 1389 / 1368 / – | 292 | Apache-2.0 | sherpa-onnx (CPU) |
| hinglish-swift-int8 | 96.8 | 82.2 | 38.9 / 23.4 | 0.103 | 856 / 831 / – | 150 | Apache-2.0 (Oriserve) | sherpa-onnx (CPU) |
| apple-sf-hinglish-translit | — | — | — | — | — | — | macOS system API | Apple SFSpeechRecognizer (on-device) — **not run: main/AppleASR.swift:42: Fatal error: hi-IN-translit: on-device recognition not available (would need Apple servers)** |
| apple-sf | — | — | — | — | — | — | macOS system API | Apple SFSpeechRecognizer (on-device) — **not run: main/AppleASR.swift:42: Fatal error: hi-IN: on-device recognition not available (would need Apple servers)** |
| cohere-nano-int8 | — | — | — | — | — | — | Apache-2.0 | sherpa-onnx (CPU) — **not run: not measured: empty output (engine ran but returned no text on any clip)** |
| itflex-mixed | — | — | — | — | — | — | Indic Open Model License v1.0 (custom, attribution + share-alike) | PyTorch MPS fp16, direct-to-GPU loading (official repo code; research only) — **not run: not measured: ran out of memory on this Mac** |
| itflex-native | — | — | — | — | — | — | Indic Open Model License v1.0 (custom, attribution + share-alike) | PyTorch MPS fp16, direct-to-GPU loading (official repo code; research only) — **not run: not measured: ran out of memory on this Mac** |
| itflex-port-mixed | — | — | — | — | — | — | Indic Open Model License v1.0 (port card wrongly says Apache-2.0) | ONNX Runtime CPU (COMMUNITY 8-bit port Hub84/indic-transcribe-flex-onnx) — **not run: not measured: empty output (engine ran but returned no text on any clip)** |
| itflex-port-native | — | — | — | — | — | — | Indic Open Model License v1.0 (port card wrongly says Apache-2.0) | ONNX Runtime CPU (COMMUNITY 8-bit port Hub84/indic-transcribe-flex-onnx) — **not run: not measured: empty output (engine ran but returned no text on any clip)** |
| itflex-port-romanized | — | — | — | — | — | — | Indic Open Model License v1.0 (port card wrongly says Apache-2.0) | ONNX Runtime CPU (COMMUNITY 8-bit port Hub84/indic-transcribe-flex-onnx) — **not run: not measured: empty output (engine ran but returned no text on any clip)** |
| itflex-romanized | — | — | — | — | — | — | Indic Open Model License v1.0 (custom, attribution + share-alike) | PyTorch MPS fp16, direct-to-GPU loading (official repo code; research only) — **not run: not measured: ran out of memory on this Mac** |

### kn-fleurs

| Model | WER % | CER % | RTF | Peak mem MB (RSS / footprint / daemon) | Disk MB | Licence | Runtime |
|---|---|---|---|---|---|---|---|
| indicconformer-int8 | 18.6 | 3.6 | 0.124 | 643 / 620 / – | 188 | MIT (AI4Bharat); community ONNX export | sherpa-onnx (CPU) |
| omnilingual-300m-int8 | 35.8 | 6.0 | 0.12 | 1262 / 1237 / – | 292 | Apache-2.0 | sherpa-onnx (CPU) |
| whisper-turbo-q5 | 65.5 | 25.2 | 0.903 | 849 / 808 / – | 574 | MIT | whisper.cpp (Metal) |
| apple-sf | — | — | — | — | — | macOS system API | Apple SFSpeechRecognizer (on-device) — **not run: main/AppleASR.swift:39: Fatal error: no SFSpeechRecognizer for kn-IN** |
| itflex-mixed | — | — | — | — | — | Indic Open Model License v1.0 (custom, attribution + share-alike) | PyTorch MPS fp16, direct-to-GPU loading (official repo code; research only) — **not run: not measured: ran out of memory on this Mac** |
| itflex-native | — | — | — | — | — | Indic Open Model License v1.0 (custom, attribution + share-alike) | PyTorch MPS fp16, direct-to-GPU loading (official repo code; research only) — **not run: not measured: ran out of memory on this Mac** |
| itflex-port-mixed | — | — | — | — | — | Indic Open Model License v1.0 (port card wrongly says Apache-2.0) | ONNX Runtime CPU (COMMUNITY 8-bit port Hub84/indic-transcribe-flex-onnx) — **not run: not measured: empty output (engine ran but returned no text on any clip)** |
| itflex-port-native | — | — | — | — | — | Indic Open Model License v1.0 (port card wrongly says Apache-2.0) | ONNX Runtime CPU (COMMUNITY 8-bit port Hub84/indic-transcribe-flex-onnx) — **not run: not measured: empty output (engine ran but returned no text on any clip)** |
| itflex-port-romanized | — | — | — | — | — | Indic Open Model License v1.0 (port card wrongly says Apache-2.0) | ONNX Runtime CPU (COMMUNITY 8-bit port Hub84/indic-transcribe-flex-onnx) — **not run: not measured: empty output (engine ran but returned no text on any clip)** |
| itflex-romanized | — | — | — | — | — | Indic Open Model License v1.0 (custom, attribution + share-alike) | PyTorch MPS fp16, direct-to-GPU loading (official repo code; research only) — **not run: not measured: ran out of memory on this Mac** |

### kn-indicvoices

| Model | WER % | CER % | RTF | Peak mem MB (RSS / footprint / daemon) | Disk MB | Licence | Runtime |
|---|---|---|---|---|---|---|---|
| indicconformer-int8 | 42.9 | 11.1 | 0.041 | 654 / 629 / – | 188 | MIT (AI4Bharat); community ONNX export | sherpa-onnx (CPU) |
| omnilingual-300m-int8 | 86.5 | 46.4 | 0.118 | 1080 / 1059 / – | 292 | Apache-2.0 | sherpa-onnx (CPU) |
| whisper-turbo-q5 | 94.7 | 48.7 | 1.036 | 798 / 810 / – | 574 | MIT | whisper.cpp (Metal) |
| apple-sf | — | — | — | — | — | macOS system API | Apple SFSpeechRecognizer (on-device) — **not run: main/AppleASR.swift:39: Fatal error: no SFSpeechRecognizer for kn-IN** |
| itflex-mixed | — | — | — | — | — | Indic Open Model License v1.0 (custom, attribution + share-alike) | PyTorch MPS fp16, direct-to-GPU loading (official repo code; research only) — **not run: not measured: ran out of memory on this Mac** |
| itflex-native | — | — | — | — | — | Indic Open Model License v1.0 (custom, attribution + share-alike) | PyTorch MPS fp16, direct-to-GPU loading (official repo code; research only) — **not run: not measured: ran out of memory on this Mac** |
| itflex-port-mixed | — | — | — | — | — | Indic Open Model License v1.0 (port card wrongly says Apache-2.0) | ONNX Runtime CPU (COMMUNITY 8-bit port Hub84/indic-transcribe-flex-onnx) — **not run: not measured: empty output (engine ran but returned no text on any clip)** |
| itflex-port-native | — | — | — | — | — | Indic Open Model License v1.0 (port card wrongly says Apache-2.0) | ONNX Runtime CPU (COMMUNITY 8-bit port Hub84/indic-transcribe-flex-onnx) — **not run: not measured: empty output (engine ran but returned no text on any clip)** |
| itflex-port-romanized | — | — | — | — | — | Indic Open Model License v1.0 (port card wrongly says Apache-2.0) | ONNX Runtime CPU (COMMUNITY 8-bit port Hub84/indic-transcribe-flex-onnx) — **not run: not measured: empty output (engine ran but returned no text on any clip)** |
| itflex-romanized | — | — | — | — | — | Indic Open Model License v1.0 (custom, attribution + share-alike) | PyTorch MPS fp16, direct-to-GPU loading (official repo code; research only) — **not run: not measured: ran out of memory on this Mac** |

### ta-fleurs

| Model | WER % | CER % | RTF | Peak mem MB (RSS / footprint / daemon) | Disk MB | Licence | Runtime |
|---|---|---|---|---|---|---|---|
| indicconformer-int8 | 26.4 | 8.5 | 0.025 | 665 / 640 / – | 188 | MIT (AI4Bharat); community ONNX export | sherpa-onnx (CPU) |
| omnilingual-300m-int8 | 49.0 | 10.9 | 0.12 | 1064 / 1266 / – | 292 | Apache-2.0 | sherpa-onnx (CPU) |
| whisper-turbo-q5 | 70.6 | 19.9 | 0.342 | 779 / 808 / – | 574 | MIT | whisper.cpp (Metal) |
| apple-sf | — | — | — | — | — | macOS system API | Apple SFSpeechRecognizer (on-device) — **not run: main/AppleASR.swift:39: Fatal error: no SFSpeechRecognizer for ta-IN** |
| itflex-mixed | — | — | — | — | — | Indic Open Model License v1.0 (custom, attribution + share-alike) | PyTorch MPS fp16, direct-to-GPU loading (official repo code; research only) — **not run: not measured: ran out of memory on this Mac** |
| itflex-native | — | — | — | — | — | Indic Open Model License v1.0 (custom, attribution + share-alike) | PyTorch MPS fp16, direct-to-GPU loading (official repo code; research only) — **not run: not measured: ran out of memory on this Mac** |
| itflex-port-mixed | — | — | — | — | — | Indic Open Model License v1.0 (port card wrongly says Apache-2.0) | ONNX Runtime CPU (COMMUNITY 8-bit port Hub84/indic-transcribe-flex-onnx) — **not run: not measured: empty output (engine ran but returned no text on any clip)** |
| itflex-port-native | — | — | — | — | — | Indic Open Model License v1.0 (port card wrongly says Apache-2.0) | ONNX Runtime CPU (COMMUNITY 8-bit port Hub84/indic-transcribe-flex-onnx) — **not run: not measured: empty output (engine ran but returned no text on any clip)** |
| itflex-port-romanized | — | — | — | — | — | Indic Open Model License v1.0 (port card wrongly says Apache-2.0) | ONNX Runtime CPU (COMMUNITY 8-bit port Hub84/indic-transcribe-flex-onnx) — **not run: not measured: empty output (engine ran but returned no text on any clip)** |
| itflex-romanized | — | — | — | — | — | Indic Open Model License v1.0 (custom, attribution + share-alike) | PyTorch MPS fp16, direct-to-GPU loading (official repo code; research only) — **not run: not measured: ran out of memory on this Mac** |

### ta-indicvoices

| Model | WER % | CER % | RTF | Peak mem MB (RSS / footprint / daemon) | Disk MB | Licence | Runtime |
|---|---|---|---|---|---|---|---|
| indicconformer-int8 | 37.3 | 9.9 | 0.04 | 605 / 580 / – | 188 | MIT (AI4Bharat); community ONNX export | sherpa-onnx (CPU) |
| omnilingual-300m-int8 | 89.3 | 44.6 | 0.115 | 1047 / 1023 / – | 292 | Apache-2.0 | sherpa-onnx (CPU) |
| whisper-turbo-q5 | 90.7 | 52.0 | 0.965 | 850 / 813 / – | 574 | MIT | whisper.cpp (Metal) |
| apple-sf | — | — | — | — | — | macOS system API | Apple SFSpeechRecognizer (on-device) — **not run: main/AppleASR.swift:39: Fatal error: no SFSpeechRecognizer for ta-IN** |
| itflex-mixed | — | — | — | — | — | Indic Open Model License v1.0 (custom, attribution + share-alike) | PyTorch MPS fp16, direct-to-GPU loading (official repo code; research only) — **not run: not measured: ran out of memory on this Mac** |
| itflex-native | — | — | — | — | — | Indic Open Model License v1.0 (custom, attribution + share-alike) | PyTorch MPS fp16, direct-to-GPU loading (official repo code; research only) — **not run: not measured: ran out of memory on this Mac** |
| itflex-port-mixed | — | — | — | — | — | Indic Open Model License v1.0 (port card wrongly says Apache-2.0) | ONNX Runtime CPU (COMMUNITY 8-bit port Hub84/indic-transcribe-flex-onnx) — **not run: not measured: empty output (engine ran but returned no text on any clip)** |
| itflex-port-native | — | — | — | — | — | Indic Open Model License v1.0 (port card wrongly says Apache-2.0) | ONNX Runtime CPU (COMMUNITY 8-bit port Hub84/indic-transcribe-flex-onnx) — **not run: not measured: empty output (engine ran but returned no text on any clip)** |
| itflex-port-romanized | — | — | — | — | — | Indic Open Model License v1.0 (port card wrongly says Apache-2.0) | ONNX Runtime CPU (COMMUNITY 8-bit port Hub84/indic-transcribe-flex-onnx) — **not run: not measured: empty output (engine ran but returned no text on any clip)** |
| itflex-romanized | — | — | — | — | — | Indic Open Model License v1.0 (custom, attribution + share-alike) | PyTorch MPS fp16, direct-to-GPU loading (official repo code; research only) — **not run: not measured: ran out of memory on this Mac** |
