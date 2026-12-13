"""Child process: Hub84/indic-transcribe-flex-onnx, a COMMUNITY quantised ONNX port
of Bodhan AI / AI4Bharat Indic-Transcribe-Flex, over a manifest.
Big-memory session only (~1.7-2.2 GB expected); see research/README.md and
notes/itflex-ports-check.md (its card mislabels the licence as Apache-2.0 and its
notice wrongly says the fp32 weights are unchanged: they are 8-bit MatMulNBits).

Prompts and detokenisation use the OFFICIAL tokenizer code and files from
bodhan-ai/indic-transcribe-flex (byte-identical to the port's tokenizer files);
no official weights are downloaded.

    itf-env/bin/python itf_onnx_run.py <manifest> <out.jsonl> <mode> <lang> <port_dir>
"""
import json
import os
import sys
import time

import numpy as np
import onnxruntime as ort
import soundfile as sf
from huggingface_hub import snapshot_download

DEBUG = bool(os.environ.get("ITF_DEBUG"))
MODES = {"native": (False, False), "mixed": (True, False), "romanized": (False, True)}
manifest, out, mode, lang, port_dir = sys.argv[1:6]
lang = lang.split("-")[0]
itn, romanized = MODES[mode]

t0 = time.perf_counter()
code_dir = snapshot_download("bodhan-ai/indic-transcribe-flex",
                             allow_patterns=["tokenization_indic_canary.py", "tokenizer_config.json",
                                             "tokenizer_*.model"])
sys.path.insert(0, code_dir)
from tokenization_indic_canary import IndicCanaryTokenizer  # noqa: E402

tok = IndicCanaryTokenizer.from_pretrained(code_dir)
so = ort.SessionOptions()
so.intra_op_num_threads = 4
enc = ort.InferenceSession(f"{port_dir}/encoder.onnx", so, providers=["CPUExecutionProvider"])
dec = ort.InferenceSession(f"{port_dir}/decoder.onnx", so, providers=["CPUExecutionProvider"])
load_s = time.perf_counter() - t0
STOP = {tok.eos_id, tok.pad_id}


def transcribe(audio: np.ndarray, max_new=448) -> str:
    cross_k, cross_v = enc.run(None, {"audio": audio[None, :].astype(np.float32)})
    prompt = tok.encode_prompt(lang, itn=itn, romanized=romanized)
    layers, heads, dim = cross_k.shape[0], cross_k.shape[1], cross_k.shape[3]
    past_k = np.zeros((0, layers, heads, dim), np.float32)
    past_v = np.zeros((0, layers, heads, dim), np.float32)
    ids, feed = list(prompt), list(prompt)
    for _ in range(max_new):
        logits, new_k, new_v = dec.run(None, {
            "input_ids": np.array([feed], np.int64), "past_k": past_k, "past_v": past_v,
            "cross_k": cross_k, "cross_v": cross_v})
        # the port returns either the whole cache or only this step's entries
        if new_k.shape[0] == past_k.shape[0] + len(feed):
            past_k, past_v = new_k, new_v
        else:
            past_k, past_v = np.concatenate([past_k, new_k]), np.concatenate([past_v, new_v])
        # The port's decoder returns logits for the LAST position only, shape [1, vocab]. (Indexing it as
        # [batch, time, vocab] with logits[0, -1] picked one scalar, so argmax was always token 0, EOS
        # never came and every clip decoded to an empty string: the 13 Dec 2026 run.)
        nxt = int(np.argmax(logits.reshape(-1, logits.shape[-1])[-1]))
        ids.append(nxt)
        if nxt in STOP:
            break
        feed = [nxt]
    out = tok.strip_prompt_and_trim(ids, prompt)
    if DEBUG:
        print("prompt", prompt, tok.ids_to_pieces(prompt), file=sys.stderr)
        print("first ids", out[:20], tok.ids_to_pieces(out[:20]), "n", len(out), file=sys.stderr)
    return tok.decode(out)


with open(manifest) as f, open(out, "w") as w:
    for line in f:
        r = json.loads(line)
        a, sr = sf.read(r["audio"], dtype="float32")
        assert sr == 16000 and a.ndim == 1, f"expected 16 kHz mono, got {sr} Hz {a.shape}"
        t = time.perf_counter()
        text = transcribe(a)
        w.write(json.dumps({"id": r["id"], "text": text, "sec": round(time.perf_counter() - t, 3),
                            "load_s": round(load_s, 3)}, ensure_ascii=False) + "\n")
