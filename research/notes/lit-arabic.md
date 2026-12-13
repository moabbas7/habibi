# Literature notes: Arabic ASR (subagent research 2026-12-13; verify before citing)
- ArTST (all versions) relicensed MIT -> CC-BY-NC-4.0 on 2025-09-10 => EXCLUDED (old MIT revisions exist; legal call).
- CohereLabs/cohere-transcribe-2.0-nano (Apache-2.0, ~450M, sherpa-onnx int8 515 MB in k2-fsa asr-models; LB 22.3, Casablanca 47.5)
- CohereLabs/cohere-transcribe-2.0 (2B, Apache-2.0, GGUF ggml-org/cohere-transcribe-2.0-GGUF via transcribe.cpp; LB 19.96)
- IFM/Jais-ASR (Apache-2.0, Jais-3-4B based; MLX 4bit 4.5 GB; GGUF Q4_K_M 3.16 GB + mmproj; code-switch EN/FR; LB 22.8)
- oddadmix/whisper-large-v3-turbo-arabic-dialectal-v2 (Apache-2.0; ggml at JoaoZaokk/whisper-large-v3-turbo-arabic-dialectal-v2-ggml q5_0 574 MB; lahgtna-v3 33.2 overall)
- nemotron-3.5 streaming: LB 35.9, Casablanca 69.4 (weak on dialects)
- nvidia/stt_ar_fastconformer_hybrid_large_pcd_v1.0 (CC-BY-4.0, 115M, MSA)
- omniASR CTC 300M LB 46.7; whisper-large-v3-turbo LB 40.1; Casablanca paper whisper-large-v3 avg WER 69.5
- Excluded: ArTST, Sirocco (LB #1, NC), Seamless, MMS, Moonshine-ar, Audar Turbo, Nawah (no licence), NC-SA Emirati/Yemeni fine-tunes.
- Datasets: UBC-NLP/Casablanca (NOT gated; configs Algeria Egypt Jordan Mauritania Morocco Palestine UAE Yemen; test; audio, transcription; CC-BY-NC-ND eval only);
  oddadmix/lahgtna-v3-small test (13 dialects incl iq/sd/ye; audio, transcript_text, language; licence unspecified; in-domain for oddadmix);
  marioraafat10/arzen-clean test (Egyptian-English CS; audio, text, has_codeswitch; CC-BY-SA); sqrk/mixat-tri test (Emirati-English; NC-SA);
  MuntasirElagami/sudanese-arabic-speech test (CC-BY-4.0).
- Arabizi: no direct ASR; transliterate post-hoc (rule table or byt5-small-arabizi-word Apache-2.0).
