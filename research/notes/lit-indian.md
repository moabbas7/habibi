# Literature notes: Indian ASR (subagent web research, 2026-12-13; claims to verify before citing)
Key claims to verify against HF API when downloading:
- ai4bharat/indic-conformer-600m-multilingual: MIT, gated auto, ~2.56 GB split ONNX + TorchScript preproc, trust_remote_code; not sherpa-ready.
- ai4bharat/indicconformer_stt_{lang}_hybrid_ctc_rnnt_large: MIT, 120M, .nemo.
- parismitaglobalsolutions/indicconformer-sherpa-onnx (community): sherpa NeMo CTC int8 ~197 MB per lang, 22 langs + hi-hinglish-apex/swift (Oriserve whisper ONNX).
- bodhan-ai/indic-transcribe-{core,flex}: 1.2B, Sep 2026, custom "Indic Open Model License v1.0" (attribution, share-alike, no hosting without approval, MAU cap), gated form. Flex: native/mixed/romanized output. VoI avg WER core 8.7 / flex 11.3 vs IndicConformer 17.8. Community GGUF/CoreML/ONNX ports.
- vasista22/whisper-{hindi,tamil,kannada}-{small,medium}: Apache-2.0; ggml q5_1 ports at ukta-app/indic-whisper-ggml.
- Vistaar/IndicWhisper: MIT, medium zips at indicwhisper.objectstore.e2enetworks.net/{lang}_models.zip (hindi 4.26 GB).
- Oriserve/Whisper-Hindi2Hinglish-{Swift,Apex,Prime}: Apache-2.0, romanized Hinglish.
- ARTPARK-IISc/SraVaani-1.0: MIT, 430M TorchScript, 65 langs.
- nvidia/nemotron-3.5-asr-streaming-0.6b: OpenMDW, sherpa int8 streaming, only Hindi among Indic. FLEURS hi 6.8-8.1.
- facebook/omniASR-CTC-300M: Apache-2.0, sherpa int8 292 MB, weak on Indic (VoI 44-62).
- Excluded NC: mms-1b-all, indic-seamless, seamless-m4t, canary-1b; Sarvam API only.
Datasets: ai4bharat/IndicVoices (gated auto, configs hindi/kannada/tamil, split valid, cols audio_filepath,text); google/fleurs hi_in/kn_in/ta_in test (audio, transcription); dianavdavidson/MUCS-Hinglish test (audio, transcript), not gated, CC-BY-4.0.
