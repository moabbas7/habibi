"""Child process: transcribe every clip in a manifest with sherpa-onnx (offline).

    python sherpa_run.py <manifest> <out.jsonl> <kind> <model_dir> [key=value ...]

kind: nemo_ctc | transducer | nemo_transducer | whisper | omnilingual | sense_voice
Writes one JSON line per clip: {"id", "text", "sec", "load_s"}.
"""
import json
import sys
import time
from pathlib import Path

import sherpa_onnx
import soundfile as sf


def find(d: Path, *pats):
    for p in pats:
        hits = sorted(d.glob(p))
        if hits:
            return str(hits[0])
    raise FileNotFoundError(f"{pats} in {d}")


def make(kind, d: Path, opts):
    threads = int(opts.get("threads", 4))
    if kind != "qwen3":   # Qwen3-ASR ships a tokenizer folder instead of tokens.txt
        tokens = opts.get("tokens") or find(d, "tokens.txt", "*tokens.txt")
    if kind == "nemo_ctc":
        return sherpa_onnx.OfflineRecognizer.from_nemo_ctc(
            model=opts.get("model") or find(d, "model.int8.onnx", "*.int8.onnx", "model.onnx", "*.onnx"),
            tokens=tokens, num_threads=threads)
    if kind in ("transducer", "nemo_transducer"):
        return sherpa_onnx.OfflineRecognizer.from_transducer(
            encoder=find(d, "encoder*.int8.onnx", "encoder*.onnx"),
            decoder=find(d, "decoder*.int8.onnx", "decoder*.onnx"),
            joiner=find(d, "joiner*.int8.onnx", "joiner*.onnx"),
            tokens=tokens, num_threads=threads,
            model_type="nemo_transducer" if kind == "nemo_transducer" else "")
    if kind == "whisper":
        return sherpa_onnx.OfflineRecognizer.from_whisper(
            encoder=find(d, "*encoder.int8.onnx", "*encoder.onnx"),
            decoder=find(d, "*decoder.int8.onnx", "*decoder.onnx"),
            tokens=tokens, language=opts.get("language", ""), task="transcribe",
            num_threads=threads)
    if kind == "omnilingual":
        return sherpa_onnx.OfflineRecognizer.from_omnilingual_asr_ctc(
            model=find(d, "model.int8.onnx", "*.onnx"), tokens=tokens, num_threads=threads)
    if kind == "cohere":   # files are cohere-encoder.int8.onnx / cohere-decoder.int8.onnx
        return sherpa_onnx.OfflineRecognizer.from_cohere_transcribe(
            encoder=find(d, "*encoder*.int8.onnx", "*encoder*.onnx"),
            decoder=find(d, "*decoder*.int8.onnx", "*decoder*.onnx"),
            tokens=tokens, num_threads=threads, language=opts.get("language", ""))
    if kind == "qwen3":
        return sherpa_onnx.OfflineRecognizer.from_qwen3_asr(
            conv_frontend=find(d, "conv*.onnx"),
            encoder=find(d, "encoder*.int8.onnx", "encoder*.onnx"),
            decoder=find(d, "decoder*.int8.onnx", "decoder*.onnx"),
            tokenizer=opts.get("tokenizer") or str(next(d.glob("tokenizer*"))),
            num_threads=threads, max_new_tokens=256)
    if kind == "sense_voice":
        return sherpa_onnx.OfflineRecognizer.from_sense_voice(
            model=find(d, "model.int8.onnx", "*.onnx"), tokens=tokens, num_threads=threads,
            use_itn=True)
    raise ValueError(kind)


def make_online(d: Path, opts):
    """Streaming (cache-aware) transducer, e.g. Nemotron 3.5 streaming."""
    return sherpa_onnx.OnlineRecognizer.from_transducer(
        encoder=find(d, "encoder*.int8.onnx", "encoder*.onnx"),
        decoder=find(d, "decoder*.int8.onnx", "decoder*.onnx"),
        joiner=find(d, "joiner*.int8.onnx", "joiner*.onnx"),
        tokens=opts.get("tokens") or find(d, "tokens.txt"),
        num_threads=int(opts.get("threads", 4)), model_type=opts.get("model_type", ""))


def run_online(manifest, out, d, opts):
    t0 = time.perf_counter()
    rec = make_online(d, opts)
    load_s = time.perf_counter() - t0
    chunk = int(16000 * float(opts.get("feed_sec", 0.56)))
    with open(manifest) as f, open(out, "w") as w:
        for line in f:
            r = json.loads(line)
            audio, sr = sf.read(r["audio"], dtype="float32")
            t = time.perf_counter()
            s = rec.create_stream()
            # feed audio in real-time-sized chunks, as a live capture would
            for i in range(0, len(audio), chunk):
                s.accept_waveform(sr, audio[i:i + chunk])
                while rec.is_ready(s):
                    rec.decode_stream(s)
            s.accept_waveform(sr, [0.0] * int(sr * 1.0))   # tail padding
            s.input_finished()
            while rec.is_ready(s):
                rec.decode_stream(s)
            w.write(json.dumps({"id": r["id"], "text": rec.get_result(s),
                                "sec": round(time.perf_counter() - t, 3),
                                "load_s": round(load_s, 3)}, ensure_ascii=False) + "\n")


def main():
    manifest, out, kind, model_dir, *kv = sys.argv[1:]
    opts = dict(x.split("=", 1) for x in kv)
    if kind == "online_transducer":
        return run_online(manifest, out, Path(model_dir), opts)
    t0 = time.perf_counter()
    rec = make(kind, Path(model_dir), opts)
    load_s = time.perf_counter() - t0
    with open(manifest) as f, open(out, "w") as w:
        for line in f:
            r = json.loads(line)
            audio, sr = sf.read(r["audio"], dtype="float32")
            t = time.perf_counter()
            s = rec.create_stream()
            s.accept_waveform(sr, audio)
            rec.decode_stream(s)
            w.write(json.dumps({"id": r["id"], "text": s.result.text,
                                "sec": round(time.perf_counter() - t, 3),
                                "load_s": round(load_s, 3)}, ensure_ascii=False) + "\n")


if __name__ == "__main__":
    main()
