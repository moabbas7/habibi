"""Registry of ASR models the harness can run.

Each entry's build(manifest, hyp_file, lang) returns (cmd, post) where cmd is
the child process to time and post(proc, rows, hyp_file) (optional) converts
its output into hyp_file and returns model load time in seconds.
Model files live in research/models/ (gitignored); see README.md for downloads.
"""
import json
import re
import sys
from pathlib import Path

HERE = Path(__file__).parent
M = HERE / "models"
PY = sys.executable


# ---------- whisper.cpp ----------
WHISPER_LANG = {"hi-en": "hi"}


def whispercpp(model_file, lang_override=None, extra=()):
    def build(manifest, hyp_file, lang):
        rows = [json.loads(l) for l in open(manifest)]
        wl = lang_override or WHISPER_LANG.get(lang, lang.split("-")[0])
        cmd = ["whisper-cli", "-m", str(M / model_file), "-l", wl, "-t", "4", "-nt", "-np",
               "-otxt", *extra]
        for r in rows:
            cmd += ["-f", r["audio"]]

        def post(p, rows, hyp_file):
            with open(hyp_file, "w") as w:
                for r in rows:
                    txt = Path(r["audio"] + ".txt")
                    text = txt.read_text(errors="replace").strip() if txt.exists() else ""
                    txt.unlink(missing_ok=True)
                    w.write(json.dumps({"id": r["id"], "text": " ".join(text.split())},
                                       ensure_ascii=False) + "\n")
            m = re.search(r"load time =\s*([\d.]+) ms", p.stderr)
            return float(m.group(1)) / 1000 if m else 0.0
        return cmd, post
    return build


# ---------- sherpa-onnx ----------
def sherpa(kind, model_dir, **opts):
    def build(manifest, hyp_file, lang):
        o = dict(opts)
        if kind in ("whisper", "cohere") and "language" not in o:
            o["language"] = WHISPER_LANG.get(lang, lang.split("-")[0])
        md = model_dir(lang) if callable(model_dir) else model_dir
        if callable(o.get("tokens")):
            o["tokens"] = o["tokens"](lang)
        cmd = [PY, str(HERE / "workers" / "sherpa_run.py"), str(manifest), str(hyp_file), kind,
               str(M / md), *[f"{k}={v}" for k, v in o.items()]]
        return cmd, None
    return build


# ---------- Indic-Transcribe-Flex (official PyTorch code, separate venv) ----------
ITF_PY = HERE / "itf-env" / "bin" / "python"
ITF_ONNX_PY = HERE / "itf-onnx-env" / "bin" / "python"   # Hub84 port: no PyTorch, no official weights


def itflex(mode, device="mps", dtype="fp16"):
    def build(manifest, hyp_file, lang):
        return [str(ITF_PY), str(HERE / "workers" / "itf_run.py"), str(manifest), str(hyp_file),
                mode, lang, device, dtype], None
    return build


def itflex_port(mode):
    def build(manifest, hyp_file, lang):
        return [str(ITF_ONNX_PY), str(HERE / "workers" / "itf_onnx_run.py"), str(manifest), str(hyp_file),
                mode, lang, str(M / "itflex-hub84-onnx")], None
    return build


# ---------- Apple on-device (macOS only) ----------
APPLE_LOCALE = {"en": "en-US", "ar": "ar-SA", "hi": "hi-IN", "hi-en": "hi-IN", "ta": "ta-IN", "kn": "kn-IN"}
APPLE_BIN = HERE / "apple" / "bin" / "apple-asr.app" / "Contents" / "MacOS" / "apple-asr"


def apple(engine, locale_map=None):
    def build(manifest, hyp_file, lang):
        loc = (locale_map or APPLE_LOCALE).get(lang, lang)
        return [str(APPLE_BIN), engine, loc, str(manifest), str(hyp_file)], None
    return build


APPLE_DAEMONS = r"localspeechrecognition|speechanalyzer|transcriptiond|SpeechAnalyzer"

MODELS = {
    "whisper-turbo-q5": dict(
        build=whispercpp("ggml-large-v3-turbo-q5_0.bin"), runtime="whisper.cpp (Metal)",
        licence="MIT", disk_mb=574),
    "apple-sf": dict(
        build=apple("sf"), runtime="Apple SFSpeechRecognizer (on-device)", licence="macOS system API",
        disk_mb=0, daemon_pattern=APPLE_DAEMONS,
        note="macOS-only; work happens partly in system speech daemons"),
    "apple-sf-hinglish-translit": dict(
        build=apple("sf", {"hi-en": "hi-IN-translit"}), runtime="Apple SFSpeechRecognizer (on-device)",
        licence="macOS system API", disk_mb=0, daemon_pattern=APPLE_DAEMONS, lang_filter=["hi-en"]),
    "apple-dictation": dict(
        build=apple("analyzer", {k: "dictation:" + v for k, v in APPLE_LOCALE.items()}),
        runtime="Apple SpeechAnalyzer/DictationTranscriber (macOS 26)", licence="macOS system API",
        disk_mb=0, daemon_pattern=APPLE_DAEMONS),
    "apple-analyzer": dict(
        build=apple("analyzer"), runtime="Apple SpeechAnalyzer/SpeechTranscriber (macOS 26)",
        licence="macOS system API", disk_mb=0, daemon_pattern=APPLE_DAEMONS,
        note="macOS-only; work happens partly in system speech daemons"),
    # ---- sherpa-onnx (CPU, int8) ----
    "parakeet-v2-int8": dict(
        build=sherpa("nemo_transducer", "sherpa-onnx-nemo-parakeet-tdt-0.6b-v2-int8"),
        runtime="sherpa-onnx (CPU)", licence="CC-BY-4.0", disk_mb=661, lang_filter=["en"]),
    "cohere-nano-int8": dict(
        build=sherpa("cohere", "sherpa-onnx-cohere-transcribe-2.0-nano-int8"),
        runtime="sherpa-onnx (CPU)", licence="Apache-2.0", disk_mb=515, lang_filter=["en", "ar", "hi"]),
    "nemotron-stream-560ms-int8": dict(
        build=sherpa("online_transducer", "sherpa-onnx-nemotron-3.5-asr-streaming-0.6b-560ms-int8-2026-06-11"),
        runtime="sherpa-onnx streaming (CPU)", licence="OpenMDW-1.1", disk_mb=475,
        lang_filter=["en", "ar", "hi"], note="true streaming, 560 ms chunks"),
    "omnilingual-300m-int8": dict(
        build=sherpa("omnilingual", "sherpa-onnx-omnilingual-asr-1600-languages-300M-ctc-v2-int8-2026-02-05"),
        runtime="sherpa-onnx (CPU)", licence="Apache-2.0", disk_mb=292),
    "qwen3-asr-0.6b-int8": dict(
        build=sherpa("qwen3", "sherpa-onnx-qwen3-asr-0.6B-int8-2026-03-25"),
        runtime="sherpa-onnx (CPU)", licence="Apache-2.0", disk_mb=879, lang_filter=["en", "ar", "hi"]),
    "indicconformer-int8": dict(
        build=sherpa("nemo_ctc", lambda lang: f"indicconformer-sherpa/{lang.split('-')[0]}",
                     tokens=str(M / "indicconformer-sherpa" / "tokens.txt")),
        runtime="sherpa-onnx (CPU)", licence="MIT (AI4Bharat); community ONNX export",
        disk_mb=188, lang_filter=["hi", "kn", "ta"], note="one ~188 MB model per language"),
    "hinglish-swift-int8": dict(
        build=sherpa("whisper", "indicconformer-sherpa/hi-hinglish-swift", language="hi"),
        runtime="sherpa-onnx (CPU)", licence="Apache-2.0 (Oriserve)", disk_mb=150,
        lang_filter=["hi-en"], note="outputs romanized Hinglish"),
    "whisper-turbo-ar-dialectal-q5": dict(
        build=whispercpp("ggml-whisper-large-v3-turbo-arabic-dialectal-v2-q5_0.bin"),
        runtime="whisper.cpp (Metal)", licence="Apache-2.0 (training data licence unstated)",
        disk_mb=547, lang_filter=["ar"],
        note="oddadmix fine-tune; lahgtna sets are in-domain for it"),
    "itflex-native": dict(
        build=itflex("native"), runtime="PyTorch MPS fp16, direct-to-GPU loading (official repo code; research only)",
        licence="Indic Open Model License v1.0 (custom, attribution + share-alike)", disk_mb=4663,
        lang_filter=["hi", "kn", "ta"], note="Bodhan AI / AI4Bharat Indic-Transcribe-Flex, native output"),
    "itflex-mixed": dict(
        build=itflex("mixed"), runtime="PyTorch MPS fp16, direct-to-GPU loading (official repo code; research only)",
        licence="Indic Open Model License v1.0 (custom, attribution + share-alike)", disk_mb=4663,
        lang_filter=["hi", "kn", "ta"], note="Bodhan AI / AI4Bharat Indic-Transcribe-Flex, mixed output"),
    "itflex-romanized": dict(
        build=itflex("romanized"), runtime="PyTorch MPS fp16, direct-to-GPU loading (official repo code; research only)",
        licence="Indic Open Model License v1.0 (custom, attribution + share-alike)", disk_mb=4663,
        lang_filter=["hi", "kn", "ta"], note="Bodhan AI / AI4Bharat Indic-Transcribe-Flex, romanized output"),
    "itflex-port-native": dict(
        build=itflex_port("native"), runtime="ONNX Runtime CPU (COMMUNITY 8-bit port Hub84/indic-transcribe-flex-onnx)",
        licence="Indic Open Model License v1.0 (port card wrongly says Apache-2.0)", disk_mb=1517,
        lang_filter=["hi", "kn", "ta"], note="community quantised port, not the official model; native output"),
    "itflex-port-mixed": dict(
        build=itflex_port("mixed"), runtime="ONNX Runtime CPU (COMMUNITY 8-bit port Hub84/indic-transcribe-flex-onnx)",
        licence="Indic Open Model License v1.0 (port card wrongly says Apache-2.0)", disk_mb=1517,
        lang_filter=["hi", "kn", "ta"], note="community quantised port, not the official model; mixed output"),
    "itflex-port-romanized": dict(
        build=itflex_port("romanized"), runtime="ONNX Runtime CPU (COMMUNITY 8-bit port Hub84/indic-transcribe-flex-onnx)",
        licence="Indic Open Model License v1.0 (port card wrongly says Apache-2.0)", disk_mb=1517,
        lang_filter=["hi", "kn", "ta"], note="community quantised port, not the official model; romanized output"),
}
