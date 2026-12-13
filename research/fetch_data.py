"""Download small test samples into research/data/<set>/ (gitignored).

Each set gets 16 kHz mono WAV clips plus manifest.jsonl with
{"id", "audio", "text", "lang", "dialect", "duration"}.

Usage: uv run python fetch_data.py <set> [<set> ...]   (or "all")
Gated datasets need `uv run hf auth login` and accepting the terms on the
dataset's Hugging Face page first.
"""
import json
import os
import subprocess
import sys
from pathlib import Path

import soundfile as sf
import pyarrow.parquet as pq
from datasets import Audio, load_dataset
from huggingface_hub import HfFileSystem

import guard

DATA = Path(__file__).parent / "data"

# name: (repo, config, split, audio_col, text_col, lang, dialect, n_clips, opts)
# repo "parquet" + config = hf:// glob loads raw parquet files (no dataset script).
# opts: {"filter": [(column, value), ...], "every": k (take every k-th row for speaker variety)}
FL = "hf://datasets/google/fleurs/parquet-data/{}/test-00000-of-00001.parquet"
IV = "hf://datasets/ai4bharat/IndicVoices/{}/valid-*.parquet"
CA = "hf://datasets/UBC-NLP/Casablanca/{}/test-*.parquet"
LA = "hf://datasets/oddadmix/lahgtna-v3-small/data/test-0000[0-2].parquet"
SETS = {
    "en-libri": ("openslr/librispeech_asr", "clean", "test", "audio", "text", "en", "", 30, None),
    "hi-fleurs": ("parquet", FL.format("hi_in"), "train", "audio", "transcription", "hi", "", 25, {"every": 7}),
    "kn-fleurs": ("parquet", FL.format("kn_in"), "train", "audio", "transcription", "kn", "", 25, {"every": 7}),
    "ta-fleurs": ("parquet", FL.format("ta_in"), "train", "audio", "transcription", "ta", "", 25, {"every": 7}),
    "ar-fleurs": ("parquet", FL.format("ar_eg"), "train", "audio", "transcription", "ar", "msa", 25, {"every": 7}),
    # Casablanca (UBC-NLP, CC-BY-NC-ND: evaluation only, never redistributed)
    "ar-egy-casa": ("parquet", CA.format("Egypt"), "test", "audio", "transcription", "ar", "egyptian", 25, {"every": 13}),
    "ar-uae-casa": ("parquet", CA.format("UAE"), "test", "audio", "transcription", "ar", "gulf-emirati", 25, {"every": 13}),
    "ar-jor-casa": ("parquet", CA.format("Jordan"), "test", "audio", "transcription", "ar", "levantine-jordan", 25, {"every": 13}),
    "ar-mor-casa": ("parquet", CA.format("Morocco"), "test", "audio", "transcription", "ar", "maghrebi-morocco", 25, {"every": 13}),
    # lahgtna-v3 (licence unspecified; evaluation only). In-domain for the oddadmix fine-tunes.
    "ar-sau-lahg": ("parquet", LA, "test", "audio", "transcript_text", "ar", "gulf-saudi", 20, {"filter": [("language", "sa")], "every": 3}),
    "ar-irq-lahg": ("parquet", LA, "test", "audio", "transcript_text", "ar", "iraqi", 20, {"filter": [("language", "iq")], "every": 3}),
    "ar-sud-lahg": ("parquet", LA, "test", "audio", "transcript_text", "ar", "sudanese", 20, {"filter": [("language", "sd")], "every": 3}),
    "ar-yem-lahg": ("parquet", LA, "test", "audio", "transcript_text", "ar", "yemeni", 20, {"filter": [("language", "ye")], "every": 3}),
    # IndicVoices (AI4Bharat, gated, CC-BY-4.0): natural read + extempore + conversational speech
    "hi-indicvoices": ("parquet", IV.format("hindi"), "valid", "audio_filepath", "text", "hi", "", 25, {"every": 31}),
    "kn-indicvoices": ("parquet", IV.format("kannada"), "valid", "audio_filepath", "text", "kn", "", 25, {"every": 31}),
    "ta-indicvoices": ("parquet", IV.format("tamil"), "valid", "audio_filepath", "text", "ta", "", 25, {"every": 31}),
    "hinglish-mucs": ("dianavdavidson/MUCS-Hinglish", None, "test", "audio", "transcript", "hi-en", "", 30, {"every": 97}),
}

MAX_SEC = 30.0   # skip clips longer than this (keeps every backend on one window)
MIN_SEC = 1.0


def to_wav16k(raw: bytes, out: Path) -> float:
    p = subprocess.run(
        ["ffmpeg", "-nostdin", "-loglevel", "error", "-y", "-i", "pipe:0",
         "-ac", "1", "-ar", "16000", "-sample_fmt", "s16", str(out)],
        input=raw, capture_output=True)
    if p.returncode != 0:
        raise RuntimeError(p.stderr.decode()[:300])
    return sf.info(str(out)).duration


def iter_parquet(glob: str, columns, flt=None):
    """Yield rows from parquet files with little memory.

    Each file is downloaded to research/data/_tmp, read memory-mapped (so its
    audio does not sit in RAM), filtered on the small columns first, and
    deleted afterwards. Reading whole files in memory (some are one 743 MB
    row group) had pushed this 8 GB Mac to critical memory pressure.
    """
    fs = HfFileSystem()
    tmp = DATA / "_tmp"
    tmp.mkdir(parents=True, exist_ok=True)
    for path in sorted(fs.glob(glob.removeprefix("hf://"))):
        guard.check()
        local = tmp / Path(path).name
        fs.get_file(path, str(local))
        try:
            table = pq.read_table(local, columns=columns, memory_map=True)
            idx = range(table.num_rows)
            if flt:
                keep = [table.column(k).to_pylist() for k, _ in flt]
                idx = [i for i in idx if all(str(col[i]) == v for col, (_, v) in zip(keep, flt))]
            for i in idx:
                yield table.slice(i, 1).to_pylist()[0]
            del table
        finally:
            local.unlink(missing_ok=True)


def fetch(name: str) -> None:
    repo, config, split, acol, tcol, lang, dialect, n, opts = SETS[name]
    opts = opts or {}
    flt, every = opts.get("filter"), opts.get("every", 1)
    out_dir = DATA / name
    out_dir.mkdir(parents=True, exist_ok=True)
    if repo == "parquet":
        ds = iter_parquet(config, [acol, tcol] + [k for k, _ in (flt or [])], flt)
        flt = None   # already applied
    else:
        ds = load_dataset(repo, config, split=split, streaming=True)
        ds = ds.cast_column(acol, Audio(decode=False))
    rows, total = [], 0.0
    for i, ex in enumerate(ds):
        if i % 20 == 0:
            guard.check()
        if i % every:
            continue
        if flt and any(str(ex.get(k)) != v for k, v in flt):
            continue
        text = ex[tcol]
        if isinstance(text, list):
            text = " ".join(text)
        if not text or not str(text).strip():
            continue
        a = ex[acol]
        raw = a.get("bytes") or Path(a["path"]).read_bytes()
        wav = out_dir / f"{name}_{len(rows):03d}.wav"
        try:
            dur = to_wav16k(raw, wav)
        except RuntimeError as e:
            print("skip (decode):", e)
            continue
        if not (MIN_SEC <= dur <= MAX_SEC):
            wav.unlink()
            continue
        rows.append({"id": wav.stem, "audio": str(wav.resolve()), "text": str(text).strip(),
                     "lang": lang, "dialect": dialect, "duration": round(dur, 3)})
        total += dur
        if len(rows) >= n or i > 5000 * every:
            break
    with open(out_dir / "manifest.jsonl", "w") as f:
        for r in rows:
            f.write(json.dumps(r, ensure_ascii=False) + "\n")
    print(f"{name}: {len(rows)} clips, {total/60:.1f} min")


if __name__ == "__main__":
    names = list(SETS) if sys.argv[1:] == ["all"] else sys.argv[1:]
    guard.preflight("fetch_data " + " ".join(names))
    for nm in names:
        fetch(nm)
    # datasets' streaming threads can keep the interpreter alive; exit hard.
    sys.stdout.flush()
    os._exit(0)
