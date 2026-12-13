"""Child process: Bodhan AI / AI4Bharat Indic-Transcribe-Flex (official code) over a manifest.
Big-memory session only (needs ~2.5-3 GB free); see research/README.md.

Runs in its own throwaway venv (research/itf-env: torch + transformers), using
the model code that ships inside the Hugging Face repo.

    itf-env/bin/python itf_run.py <manifest> <out.jsonl> <mode> <lang> [device] [dtype]

mode: native | mixed | romanized.  lang: hi, kn, ta ... ("hi-en" -> hi).
"""
import json
import os
import sys
import time

import torch
from huggingface_hub import snapshot_download

manifest, out, mode, lang, *rest = sys.argv[1:]
device = rest[0] if rest else ("mps" if torch.backends.mps.is_available() else "cpu")
dtype = {"fp16": torch.float16, "fp32": torch.float32}[rest[1] if len(rest) > 1 else "fp16"]
lang = lang.split("-")[0]

t0 = time.perf_counter()
model_dir = snapshot_download("bodhan-ai/indic-transcribe-flex",
                              allow_patterns=["*.py", "*.json", "*.model", "*.safetensors"],
                              ignore_patterns=["nemo/*"])
sys.path.insert(0, model_dir)
# The model code ships inside the repo. We build the wrapper ourselves instead of
# IndicTranscribe.from_pretrained(): that loads fp32 weights on the CPU, casts,
# then copies to the GPU (~5 GB peak). device_map loads fp16 tensors straight
# onto the device (~2.5 GB peak), which is what an 8 GB Mac needs.
from indic_transcribe import IndicTranscribe  # noqa: E402
from feature_extraction_indic_canary import IndicCanaryFeatureExtractor  # noqa: E402
from modeling_indic_canary import IndicCanaryForConditionalGeneration  # noqa: E402
from tokenization_indic_canary import IndicCanaryTokenizer  # noqa: E402

model = IndicCanaryForConditionalGeneration.from_pretrained(
    model_dir, dtype=dtype, device_map=device, low_cpu_mem_usage=True).eval()
asr = IndicTranscribe(model, IndicCanaryFeatureExtractor.from_pretrained(model_dir, device=device),
                      IndicCanaryTokenizer.from_pretrained(model_dir), device)
load_s = time.perf_counter() - t0

with open(manifest) as f, open(out, "w") as w:
    for line in f:
        r = json.loads(line)
        t = time.perf_counter()
        res = asr(r["audio"], lang=lang, mode=mode)
        text = res if isinstance(res, str) else getattr(res, "text", str(res))
        if device == "mps":
            torch.mps.synchronize()
        w.write(json.dumps({"id": r["id"], "text": text, "sec": round(time.perf_counter() - t, 3),
                            "load_s": round(load_s, 3), "device": device}, ensure_ascii=False) + "\n")
