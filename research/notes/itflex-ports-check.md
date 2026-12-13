# Indic-Transcribe-Flex community ONNX ports vs the original (checked 2026-12-13)
Original: bodhan-ai/indic-transcribe-flex, snapshot ecba9bac9013c0340fe814b336897ee51ed80be9;
licence file Bodhan_AI_Open_Model_License.md sha256 prefix b39f2a9cb2d5 (25,501 bytes);
tokenizer_multilingual.model e6348e009ed4…, tokenizer_spl_tokens.model 3ddbe0c331fb…

## adidsh/indic-transcribe-flex-int8-onnx (2026-09-26)
- LICENSE: byte-identical to original. NOTICE gives the required attribution line + NVIDIA CC-BY-4.0 notice. Card licence "other". OK.
- Claims "upstream commit d1f27e693a2d…": that is actually the blob id of the original config.json, not a commit. Provenance claim inaccurate.
- Tokenizer .model files DIFFER from the original (caac4b6023fe…, 1fa35f710e3c…); adds a custom bodhan_vocab.json.
- int8 W8A8 dynamic (MatMulInteger), encoder.onnx 1.07 GB + decoder.onnx 0.43 GB = 1.45 GB. Ships no inference code
  (targets an Android app "CanaryAedEngine"); would need our own feature extraction + prompt/greedy decode.
- Manifest claims native/mixed/romanized + LID capabilities.
## Hub84/indic-transcribe-flex-onnx (2026-11-26)
- LICENSE.md: identical to original except a missing final newline. NOTICE has the attribution line.
- Card YAML says "license: apache-2.0": WRONG (weights are under Indic Open Model License v1.0).
- NOTICE says "fp32 weights unchanged … format change only": FALSE. Graph inspection shows MatMulNBits UINT8
  quantised weights (encoder 759M uint8 + 108M fp32 params; decoder 352M uint8 + 12M fp32); 1.5 GB total.
- Tokenizer .model files byte-identical to original.
- Clean interface: encoder(audio samples, mel front end inside) -> cross_k/v; decoder(input_ids, past_k/v, cross_k/v) -> logits.
  Needs our own prompt-token construction (from original tokenizer_config) + greedy loop.
## Memory
Both carry ~1.5 GB of weights; ONNX Runtime peak RSS expected ~1.7-2.2 GB, above the 1.5 GB per-job cap.
