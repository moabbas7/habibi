# Habibi research harness (Phase 0)

Command-line tools that measure offline speech recognition, language ID and
meeting-notes LLMs on this Mac. Findings: [`docs/research.md`](../docs/research.md).
Nothing here is part of the app. Audio, datasets and model weights are downloaded
into gitignored folders (`data/`, `models/`, `itf-env/`, `itf-onnx-env/`, `results/raw/`) and are never committed.

## Setup

```sh
brew install whisper.cpp llama.cpp ffmpeg      # engines (ffmpeg was already installed)
cd research && uv sync                          # Python harness deps (sherpa-onnx, onnxruntime, jiwer…)
uv run hf auth login                            # gated test sets/models (IndicVoices, Indic-Transcribe-Flex)
apple/build.sh                                  # Apple on-device speech test tool (Swift)
```

Everything installed outside the repo, and how to remove it, is listed in
[`INSTALLED.md`](INSTALLED.md) and in the appendix of `docs/research.md`.

## Safety limits (every job)

`guard.py` is used by every script:

- Stops cleanly (exit 75, message `[guard] STOPPED: …`) if free disk falls below 5 GB
  (`HABIBI_MIN_FREE_GB`) or macOS memory pressure turns critical, checked before and every
  second during a job.
- One heavy job at a time: a second job refuses to start while `.heavy.lock` is held.
- Per-job memory cap, default 1.5 GB (`HABIBI_MAX_JOB_MB=1536`): an engine that grows past it is
  stopped and recorded as "not measured yet, needs a machine with more free memory".

`queue.sh` runs jobs in order, retries a guard-stopped job once after limits recover, and stops
the queue if the guard trips twice on the same job or any job fails.

## Running

```sh
cd research
uv run python fetch_data.py hi-indicvoices ar-egy-casa …   # test clips (see SETS in fetch_data.py)
uv run python make_grouped.py ar-egy-casa …                # join 3-5 s clips into ~25 s segments
./get_model.sh whisper-turbo                               # download one model (see get_model.sh)
uv run python bench.py whisper-turbo-q5 en-libri           # one model on one set
uv run python run_matrix.py [model …]                      # every model × every set it supports
uv run python lid_bench.py whisper-base-lid whisper-turbo-lid
uv run python notes_bench.py qwen3-1.7b-q4                 # meeting-notes LLM test (llama.cpp)
uv run python notes_bench.py --out /tmp/x --only arabic_egy_en qwen3.5-2b-q4   # test run, results untouched
uv run python bench.py --check-empty                       # mark all-empty ASR runs as not measured
uv run python notes_bench.py --recheck                     # mark empty / cut-off notes as not measured
uv run python summarize.py                                 # results/summary.{csv,md}
uv run python make_doc.py                                  # refresh result tables in docs/research.md
```

Metrics: WER/CER via jiwer after `textnorm.py` normalisation; for Hindi and Hinglish also a
script-independent "consonant skeleton" WER/CER (`textnorm.skeleton`). RTF = wall-clock time ÷
audio length (model load included). Memory = peak RSS and macOS peak footprint of the engine
process via `/usr/bin/time -l`; for Apple engines the system speech service is sampled too.

**Output check (permanent).** An engine that ran but returned no text on every clip is recorded as
`"not measured: empty output"`, never as 100% WER (`bench.py`). A notes answer that is empty, or
that stopped at the token limit (`finish_reason: "length"`), is recorded as `"not measured: empty
output"` / `"not measured: cut off"` and gets no score (`notes_bench.py`). Only the final answer is
saved; a thinking model's reasoning goes to `results/raw/notes/` (gitignored). The session scripts
treat any of these as "not measured yet", so a later session reruns them.

## Big-memory session (start later, by hand)

Some measurements need more than 1.5 GB of memory at once and were skipped while Chrome and
VS Code were open. To run them:

1. Quit Chrome, VS Code and other large apps (aim for 3+ GB free; check with `memory_pressure`).
2. From the repo root run:

   ```sh
   research/big_memory_session.sh
   ```

It runs, one at a time and with the per-job cap raised to 5.5 GB (disk and critical-pressure
guards still on):

1. **Indic-Transcribe-Flex, official code** (option A): fp16 weights loaded straight onto the GPU
   (~2.5 GB peak instead of ~5 GB); native, mixed-script and romanized modes on Hindi, Kannada,
   Tamil (FLEURS + IndicVoices) and Hinglish.
2. **Hub84 community 8-bit ONNX port** of Indic-Transcribe-Flex, the same tests, labelled as a
   community quantised port (see `notes/itflex-ports-check.md` for why it is not treated as official).
3. **Cohere Transcribe 2.0 nano and Qwen3-ASR 0.6B** (sherpa-onnx int8), which peaked at
   1.55–1.9 GB. Cohere returned empty transcripts again in the 13 Dec 2026 session (now recorded
   as "not measured: empty output"): the sherpa-onnx Cohere integration in `workers/sherpa_run.py`
   still needs debugging (e.g. its `language` argument) before it is worth rerunning.
4. **Notes LLMs skipped for memory:** Qwen3-1.7B (stopped at 1.6 GB by the 1.5 GB cap), Qwen3.5-4B, Gemma 4 E2B, Jais-3-3.7B (Q4_K_M, llama.cpp).
5. `make_doc.py`: rewrites the marked result tables in `docs/research.md` (written analysis is
   left alone; update its conclusions by hand if the new numbers change them).

It downloads about 11 GB in total but deletes each model after measuring it. It takes roughly
1–2 hours. Progress: `tail -f research/results/queue.log`. It does not commit anything.

## Rerun session (the three jobs the harness broke on 13 Dec 2026)

```sh
research/rerun_session.sh
```

Same rules and shared code (`session_common.sh`) as the big-memory session, but only:
the **Hub84 port** (worker fixed: it misread the decoder's `[1, vocab]` logits, so every clip
decoded to nothing; now checked on one Hindi and one Hinglish clip), **Jais-3-3.7B** (it always
thinks; it now runs with `reasoning_effort: "low"`, a 12k-token limit and 16k context) and
**Gemma 4 E2B** (thinking off, 2048-token limit). About 7.7 GB of downloads, at most ~3.2 GB at
once; quit Chrome and VS Code first. It regenerates the tables in `docs/research.md` and commits nothing.
