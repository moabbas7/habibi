# Developing Habibi

Habibi v1 is a Tauri 2 app: a Rust core with a web UI (Svelte 5 + TypeScript). It is built on
macOS first. Windows and Linux plug in behind the same interfaces later. The stack follows
`docs/research.md` §10.

## Layout

| Path | What it is |
|---|---|
| `crates/habibi-core` | Platform-independent core. It has no Tauri dependency, so it is quick to test.<br>- `catalogue.rs`: every downloadable model, pinned to a commit and a SHA-256<br>- `models.rs`: the downloader (checksum, resume, disk check, whole-pack downloads, removal)<br>- `languages.rs`: language packs, meeting languages, which model serves each, accuracy notes<br>- `engine.rs`: speech engines (Parakeet and IndicConformer on sherpa-onnx; Whisper and the language detector on whisper.cpp), plus `ModelSlot`, which holds at most one model<br>- `pipeline.rs`: VAD and live transcription, language detection and switching mid-meeting<br>- `session.rs`: one recording<br>- `meeting.rs`: Markdown and WAV files on disk<br>- `settings.rs`: the remembered meeting language and notes choices (`settings.json`)<br>- `memory.rs`: free memory and macOS memory pressure, and the check before a notes model loads<br>- `audio.rs`: stream labels and the resampler<br>- `notes/`: meeting notes. `mod.rs` holds the prompt, the JSON grammar, the checks for empty and cut-off answers, and the Notes section of `transcript.md`. `verify.rs` (with `lexicon.rs`) is the fact check. `backend.rs` starts the local worker. `cloud.rs` handles the optional cloud service and its consent tokens. `runner.rs` frees the speech model, checks memory, writes and checks.<br>- `secrets.rs`: the cloud key in the macOS Keychain<br>- `import.rs`: importing an audio file as a meeting (the decoder and transcriber behind traits, progress, cancel, clear error messages)<br>- `storage.rs`: what happens to a meeting's audio after it ends (compress to AAC and verify before the WAVs go, keep the WAVs, or delete the audio)<br>- `consent.rs`: the "Let people know" messages in English, Arabic and Hindi, the user's own wording, and copying |
| `crates/habibi-notes` | The notes worker: a small binary that runs llama.cpp (`llama-cpp-2`, Metal) in its own process. It speaks JSON lines on stdin and stdout. whisper.cpp and llama.cpp each link their own copy of ggml statically, so the two never share a binary. The worker's memory is returned to macOS the moment it exits. |
| `crates/habibi-audio` | Capture. On macOS: the microphone through `cpal` and system audio through a Core Audio process tap (`cidre`). Other platforms are stubbed in `other.rs`.<br>- `file/`: reading files to import and compressing meeting audio. `ogg_opus.rs` decodes WhatsApp voice notes (Ogg Opus) with libopus, on every platform. `apple.rs` reads .m4a, .mp3, .wav, .mp4 and .mov with AVFoundation (`AVAssetReader`, 16 kHz mono), and writes AAC with AudioToolbox (`ExtAudioFile`, 32 kbps). The decoder is chosen by the file's content; its name only decides whether it is accepted. |
| `app/` | The Tauri app: the Svelte UI in `src/`, and the Rust commands, config and `Info.plist` in `src-tauri/`. The app icon's source is `src-tauri/icons/icon.svg`; every other file in that folder is generated from it with `cd app && npx tauri icon src-tauri/icons/icon.svg` (then delete the `android/`, `ios/` and Windows Store files it also writes, which Habibi doesn't use). `src-tauri/src/clipboard.rs` puts the consent message on the macOS pasteboard. |
| `research/` | Phase 0 research harness (Python). It is not used by the app. |

## Build and run

```sh
# Rust from Homebrew's rustup is keg-only: put it on PATH for this shell.
export PATH="/opt/homebrew/opt/rustup/bin:$PATH"
# Keep memory down on an 8 GB Mac: two compile jobs at a time, for Rust and for
# the whisper.cpp C++ build.
export CARGO_BUILD_JOBS=2 CMAKE_BUILD_PARALLEL_LEVEL=2
# This Mac's Command Line Tools (16.4) keep the C++ headers only inside the SDK,
# where clang doesn't look, so whisper.cpp fails with "'array' file not found".
# Point the compiler at them (not needed on CI, or with a full Xcode).
export CXXFLAGS="-isystem $(xcrun --show-sdk-path)/usr/include/c++/v1"

cd app
npm ci
npm run tauri build -- --debug      # builds target/debug/bundle/macos/Habibi.app
open ../target/debug/bundle/macos/Habibi.app
```

- **Build times:** the first build takes about 6 minutes on the M1 test Mac, plus about a minute for whisper.cpp and about 2 minutes for llama.cpp (each built once by cmake, with Metal only and no other GPU backends); later builds take about 1–2 minutes.
- **The notes worker** is built by `app/scripts/build-notes-worker.sh`, which `npm run tauri build` runs before the app build (debug or release to match). It is copied to `app/src-tauri/binaries/` (gitignored) and from there into `Habibi.app/Contents/MacOS/habibi-notes` (`bundle.macOS.files`). The app finds it next to its own executable; `HABIBI_NOTES_WORKER` points elsewhere.
- **Disk:** `target/` grows to about 4 GB.
- **Debug info:** debug builds keep line tables only (root `Cargo.toml`). Linking full debug info runs an 8 GB Mac out of memory.

**Test permissions with the bundled app, not `tauri dev`.** macOS gives the microphone and
system-audio permissions to the process that launched the app. Under `npm run tauri dev`, that
is your terminal. The prompts then name the terminal, and any denial applies to the terminal
too. The `.app` bundle is ad-hoc signed (`signingIdentity: "-"`) with the hardened runtime, and
has its own usage strings from `app/src-tauri/Info.plist`. The hardened runtime blocks the
microphone unless the app has the `com.apple.security.device.audio-input` entitlement, which
`app/src-tauri/Entitlements.plist` gives it (`bundle.macOS.entitlements`). Habibi needs macOS
14.2 or later (`minimumSystemVersion`), for the system-audio process tap.

To reset Habibi's permissions so the prompts appear again:

```sh
tccutil reset Microphone io.github.moabbas7.habibi
tccutil reset AudioCapture io.github.moabbas7.habibi
```

Always run the bundled app, never `tauri dev` or the bare binary (see `CLAUDE.md`). A
**Habibi** alias on the Desktop opens `target/debug/bundle/macos/Habibi.app`. It keeps working
after rebuilds, because the alias falls back to the bundle's path. Delete it by dragging it to
the Bin, or with `rm ~/Desktop/Habibi`.

To check the layout in right-to-left, set `document.documentElement.dir = "rtl"`
(`app/src/lib/locale.ts` reads `dir` from one place).

## Tests

```sh
cargo test --workspace                              # unit + model-manager tests (no network)
HABIBI_RUN_MODEL_TESTS=1 cargo test -p habibi-core  # + the light model tests
HABIBI_RUN_MODEL_TESTS=1 cargo test -p habibi-audio --test import_model   # importing with Parakeet
HABIBI_RUN_HEAVY_MODEL_TESTS=1 cargo test -p habibi-core --test arabic   # the heavy ones
HABIBI_RUN_HEAVY_MODEL_TESTS=1 cargo test -p habibi-notes --test notes_model -- --test-threads=1 --nocapture
cd app && npm run check && npm run build            # UI type check and build
cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings
```

**Which model tests run when.** Models download through the model manager into
`target/test-models` (or `$HABIBI_TEST_MODELS`). Each pack has its own test binary, and
cargo runs the binaries one after another, so models are never loaded in parallel. Inside a
binary, every test that loads a model takes the same lock.

| Test | Models (download) | Runs when | Peak memory (test Mac) |
|---|---|---|---|
| `transcribe.rs`: English, Parakeet | Parakeet, Silero (0.66 GB) | `HABIBI_RUN_MODEL_TESTS=1` or models present; CI | 1.17 GB |
| `indian.rs`: Hindi, IndicConformer, direct and through the live pipeline | IndicConformer `hi` (198 MB) | same; CI | ~0.7 GB |
| `language_id.rs`: Whisper base tells English, Hindi and Arabic apart; English → Hindi → English switching; a meeting on "Detect automatically" handing off to IndicConformer | Whisper base (60 MB), plus the two above | same; CI | 1.2 GB |
| `arabic.rs` (**heavy**): dialect and MSA Whisper turbo on an Arabic clip; Hinglish (turbo in Hindi, Devanagari out); English → MSA → Hinglish switching | both turbo files (2 × 574 MB) | only `HABIBI_RUN_HEAVY_MODEL_TESTS=1`; in CI only when the workflow is started by hand with **heavy** ticked | 1.15 GB |
| `model_manager.rs`: downloads, including whole packs | none (local test server) | always | small |
| `notes_fact_check.rs`: the fact check on notes the research's models wrote (see below) | none | always | small |
| `cloud_consent.rs`: nothing is sent without a key or approval; the approved preview is byte for byte what is sent; a meeting told "nothing is uploaded" always asks, even for a trusted service | none (local test server) | always | small |
| `habibi-audio/tests/import_formats.rs` (macOS): every format decodes to 16 kHz mono with the right length and the same loudness envelope as the source; damaged, empty and unsupported files are refused with a clear message; real AAC compression is verified, and a file that can't be compressed keeps its WAV | none | always | small |
| `habibi-audio/tests/import_model.rs`: a WhatsApp-style .opus and an .m4a imported with Parakeet (word error rate, "imported" in the front matter); cancelling halfway leaves no folder and only one model loaded | Parakeet, Silero (as `transcribe.rs`) | `HABIBI_RUN_MODEL_TESTS=1` or models present; CI | ~1.2 GB |
| `habibi-notes/tests/notes_model.rs` (**heavy**): the real worker writes notes for the Arabic, Hinglish and Tamil meetings, in English and in the meeting's language; checks the chat template, empty or cut-off answers, citations and the worker's peak memory | Qwen3.5-2B (1.28 GB), Qwen3.5-4B (2.74 GB) | only `HABIBI_RUN_HEAVY_MODEL_TESTS=1`; in CI only with **heavy** ticked (on the CPU, `HABIBI_LLAMA_CPU=1`) | 1.72 GB (2B), 3.11 GB (4B) |

`HABIBI_WHISPER_CPU=1` keeps whisper.cpp off the GPU, and `HABIBI_LLAMA_CPU=1` does the same for llama.cpp, for machines without Metal (CI sets both).

- **Notes tests** (always run, no models):
  - **Fact check.** `notes_fact_check.rs` uses the research's three meetings (`tests/fixtures/notes/*.txt`, copied from `research/notes_data`). `cases.json` holds the notes nine model runs wrote in `research/results/notes`, restated as Habibi's JSON with the lines a careful reader would cite. The test checks:
    - every invented owner is removed: the 2B's made-up attendee "عبدالله" on all four Arabic action items, and "Manal"
    - invented dates and times are flagged or removed: "November 15th", "20 نوفمبر", "November 10", "October 1st", "6:00 PM", "Monday", and Karim's "Thursday" (he was asked for tomorrow morning)
    - invented places are flagged: "Tameer"
    - correct facts written differently pass: "25,000 EGP" for "خمسة وعشرين ألف جنيه", "1.8 lakh", "December 15th" against "December 15-க்குள்ள"
    - the two correct controls (Gemma's Arabic notes in English, the 4B's Tamil notes) get no flags at all
    - `-- --nocapture` prints what the check did with each case.
  - **Citations, empty and cut-off answers, Markdown.** Unit tests in `notes/mod.rs`:
    - an answer stopped at the token limit is refused even when it parses
    - empty and unreadable answers are refused, and nothing is saved
    - the Notes section round-trips and replaces itself without touching the transcript
  - **One model at a time.** `notes/runner.rs`, with fake engines and models:
    - the speech model is freed and confirmed gone (a dead `Weak`, a live count of 0) before memory is checked and the notes model starts
    - notes are refused while a recording still holds the speech model
    - cancelling (Record pressed during notes) frees the notes model before returning
  - **Keychain.** `secrets.rs`, on the real login Keychain under the test service `io.github.moabbas7.habibi.test`:
    - a round trip of saving, reading and deleting a key
    - saving a key through the settings flow leaves it in no file in the data folder
    - `HABIBI_SKIP_KEYCHAIN_TESTS=1` skips these where no Keychain is available.

- **Import, consent and storage tests** (always run, no models):
  - **Formats.** `import_formats.rs` makes its files from `en-libri_000.wav` at test time: a WAV copy, an .m4a and an audio-only .mp4 (with Habibi's own AAC encoder), a 16 kHz mono .opus like WhatsApp's and a 48 kHz stereo .OGG (libopus and an Ogg writer in `tests/common`). macOS can't write MP3, and writing video needs more code than a test should, so the .mp3, the .mov and .mp4 with a video track, and a video-only .mp4 are small committed files (14 KB at most), made with ffmpeg and credited in `crates/habibi-core/tests/fixtures/README.md`.
  - **Damaged and unsupported files.** Random bytes named .m4a, .mp3 and .wav, a truncated .m4a, an .ogg with a flipped byte, an empty file, text named .wav, .txt/.flac/.webm, an Ogg Vorbis stream and a video with no sound. Each is refused with a message that says what Habibi can import, or that the file may be damaged.
  - **Cancel.** `import.rs` (fake decoder): cancelling, a decode error partway and an empty file each remove the meeting folder and save nothing; `pipeline.rs`: a cancelled worker skips the speech it had queued.
  - **Consent.** `consent.rs` (a fake clipboard): the defaults in all three languages; with cloud notes set up, no default promises that nothing is uploaded (checked for "upload", "يُرفع" and "अपलोड"); custom wording is copied exactly, trimmed, and removed when emptied. `clipboard.rs` in the app copies Arabic and Hindi to a private, uniquely named pasteboard, so the test never touches your clipboard.
  - **Storage.** `storage.rs` (a fake codec): compressed replaces the WAVs, WAV keeps them, delete leaves only `transcript.md` and waits for the transcript to be finished; an encoder that fails, writes a short file or writes garbage never deletes a WAV and leaves no partial file behind.

- **`tests/model_manager.rs`** runs a small local HTTP server with switchable faults: a corrupted file, a dropped connection, a server that ignores `Range`, and a full disk. It checks:
  - checksum verification
  - resume with `Range`
  - a clean restart when the range is ignored
  - the free-disk check before any request
  - the host allow-list
  - cancellation
- **Pack downloads** (also in `model_manager.rs`): several models in one job, a shared file fetched once, a partly installed pack fetching only what is missing, the free-disk check covering the whole selection before any request, and removal.
- **One model at a time** is checked three ways: the unit tests in `engine.rs` and `pipeline.rs` (fake engines; detection then switching, with each load seeing the previous model already gone), and `language_id.rs` and `arabic.rs` on the real models (a `Weak` reference to the old engine must be dead after each switch).
- **Test clips:** LibriSpeech and FLEURS only (CC BY 4.0), credited in `crates/habibi-core/tests/fixtures/README.md`. IndicVoices, Casablanca, lahgtna and MUCS audio is never committed.
- **`tests/transcribe.rs`** downloads Parakeet (about 660 MB) through the model manager into `target/test-models`, or `$HABIBI_TEST_MODELS`. It transcribes two short LibriSpeech clips (`crates/habibi-core/tests/fixtures`, CC BY 4.0) and checks:
  - the word error rate of each clip
  - the full live pipeline: VAD, interim and final lines, and "You" and "Others" kept separate
  - Without the models, and without `HABIBI_RUN_MODEL_TESTS=1`, it prints a note and passes.
  - Peak memory of this test on the test Mac: **1.17 GB**.

CI (`.github/workflows/ci.yml`) runs all of this except the heavy tests on `macos-latest`,
caches the models, and builds the app. Start it by hand (Actions → CI → Run workflow) with
**heavy** ticked to run the Whisper turbo and notes-model tests too. It also runs the same no-AI-attribution check on commit messages as `.githooks/pre-push`.

## Where the app keeps data

| What | Where |
|---|---|
| Speech models (downloaded from Settings → Language packs, never bundled) | `~/Library/Application Support/io.github.moabbas7.habibi/models/` |
| Remembered meeting language, notes choices (`notes`: language, local model, automatic notes, the cloud service if set up, services trusted without asking), the consent message (`consent`: reminder on or off, its first language, the user's own wording per language) and what to keep of meeting audio (`audio_storage`: `compressed`, `wav` or `delete`) | `~/Library/Application Support/io.github.moabbas7.habibi/settings.json` |
| Cloud-notes API key, if added | the login Keychain, service `io.github.moabbas7.habibi.cloud-notes`, account = the service (e.g. `anthropic:api.anthropic.com`); never in a file |
| Meeting notes | in each meeting's `transcript.md`: a `## Notes` section above `## Transcript`, readable Markdown plus a hidden `<!-- habibi-notes … -->` copy the app reads back |
| Meetings: `transcript.md`, plus the audio as chosen in Settings → Meeting audio: `you.m4a` and `others.m4a` (compressed, the default), `you.wav` and `others.wav`, or none. Imported meetings are in folders named "… Import", with `source: imported` and the original file name in the front matter, and their audio in `audio.m4a` or `audio.wav`. The file that was imported is never changed or copied. A meeting where the user copied a "nothing is uploaded" message has `told_no_upload: true`. | `~/Documents/Habibi/` |

Nothing is sent anywhere unless the user sets up cloud notes. There are two pieces of
network code:

- **The model downloader.** It fetches pinned files from `huggingface.co` and `github.com` and verifies the SHA-256 of each one.
- **Cloud notes.** These are off by default. They send a meeting to the service the user set up, with the user's own key, and only after the user has seen the exact request body and the address and approved them, or earlier ticked "Don't ask again" for that same service.
  - The backend enforces this, not just the UI: `generate_notes` sends only when the token matches the SHA-256 of service, address and body.
  - A different address is a different service, so it asks again.
  - The formats follow the official API docs, which are linked in `notes/cloud.rs`.

The consent message is never sent: it goes to the clipboard only when the user presses **Copy**.

The web view has a strict CSP and makes no network requests.

## Language packs and their models

| Pack | Model | Download | Memory when loaded | Licence (model; conversion) |
|---|---|---|---|---|
| English | Parakeet TDT 0.6B v2 (sherpa-onnx) | 0.66 GB | ~1.2–1.5 GB | CC-BY-4.0 |
| Indian | IndicConformer, one per language, 22 languages (sherpa-onnx) | 198 MB each | ~0.7 GB | MIT; Apache-2.0 (Parismita Global Solutions) |
| Indian (Hinglish) and Arabic (MSA) | Whisper large-v3-turbo q5_0 (whisper.cpp), one file for both | 574 MB | ~0.85 GB | MIT; MIT (whisper.cpp) |
| Arabic (dialects) | Whisper large-v3-turbo Arabic-dialectal v2 q5_0 (whisper.cpp) | 574 MB | ~0.85 GB | Apache-2.0; Apache-2.0 (JoaoZaokk) |
| Detection (optional) | Whisper base q5_1 (whisper.cpp) | 60 MB | small | MIT; MIT (whisper.cpp) |
| Every pack | Silero VAD | 0.6 MB | small | MIT |
| Meeting notes (default) | Qwen3.5-2B Q4_K_M (llama.cpp) | 1.28 GB | 1.72 GB peak | Apache-2.0; Apache-2.0 (Unsloth) |
| Meeting notes ("better notes", optional) | Qwen3.5-4B Q4_K_M (llama.cpp) | 2.74 GB | 3.11 GB peak; needs about 3.3 GB free | Apache-2.0; Apache-2.0 (Unsloth) |

- **Pinning.** Every file is pinned to a repository commit and checked by SHA-256 (`catalogue.rs`).
- **Community conversions.** The IndicConformer and Arabic-dialect files are the exact ones `docs/research.md` measured: the research downloaded each repo's `main` on 13 December 2026, and `main` has not moved since September 2026 (`9721eb71` and `da87605d`).
- **Script.** Transcripts are in native script only; the *Transcript script* section in Settings is the place for mixed and romanized output when a model can do it.
- **Accuracy notes.** Languages marked *improving* or *not measured* in `languages.rs` (from research §4 and §9) show a short note when selected.
- **Automatic detection.** Whisper base listens to the first ~4 s of speech and picks English, Arabic or Hindi among the installed languages. The user can always choose the language instead, or change it mid-meeting.
- **Whisper segments.** Whisper languages get no interim lines and segments of up to 25 s: research found Whisper too slow on short single utterances. Text appears after each pause.

### Meeting notes

The notes setup follows research §7 and §10. The notes models are the `unsloth/Qwen3.5-{2B,4B}-GGUF` files research measured: the 2B at the same commit; the 4B pinned on 14 Dec 2026.

- **Thinking off.** Thinking is switched off as Qwen's template does with `enable_thinking=false`: the assistant turn opens with an empty `<think></think>` block. A llama.cpp grammar then forces the JSON answer, so no reasoning can use up the token limit.
- **Start-up.** Each time the worker starts, llama.cpp compiles its Metal shaders, which takes about 13 s on the M1 test Mac. The notes show "Starting the notes model…" meanwhile.
- **Limits.** Up to 2,048 new tokens, temperature 0.2, llama-server's default samplers. The context is sized to each request, up to 8,192 tokens. Longer meetings are written in parts, and their summaries are combined in one more short pass.
- **Bad answers.** An answer that is empty, cut off at the limit, or unreadable is reported ("…so nothing was saved"), never saved. Earlier notes are kept.
- **Citations.** The model cites line numbers (`L12`), which become the lines' timestamps. Clicking one scrolls the transcript to that line.
- **Fact check.** Every name, date, number and amount in a decision or action item must appear in its cited lines. Names in the item text are checked against the whole transcript. The check works in Arabic, Hindi, Hinglish, Tamil and English, across scripts. An unsupported owner or due date is removed. Anything else is kept but marked ⚠. The summary is checked against the whole transcript. The limits are listed at the top of `notes/verify.rs`.
- **Cloud.** The Anthropic model defaults to `claude-sonnet-5-5`, because the user pays. The field is editable.
- **Arabic warning.** With only local notes, Arabic meetings show a note that local Arabic notes may be unreliable.

### If a community model repo disappears

Two packs depend on repositories run by individuals: `parismitaglobalsolutions/indicconformer-sherpa-onnx`
and `JoaoZaokk/whisper-large-v3-turbo-arabic-dialectal-v2-ggml`. Either could be deleted or rewritten.

- **What users see.** Downloads are pinned to a commit and checked by SHA-256, so a changed file is refused, never used. If a repo is deleted, new downloads of that pack fail with an HTTP error, and copies already downloaded keep working.
- **What we'd do:**
  - IndicConformer: re-export the AI4Bharat checkpoints with sherpa-onnx's `scripts/nemo` exporters. The conversion repo's notebooks (`ai4bharat_export_pipeline.ipynb`) show its steps.
  - The dialect model: convert `oddadmix/whisper-large-v3-turbo-arabic-dialectal-v2` with whisper.cpp's `models/convert-h5-to-ggml.py`, then `quantize` to q5_0.
  - Then publish the files in a repository we control, update the URLs, sizes and checksums in `catalogue.rs`, and re-run the model tests and the research scores before shipping.

## Memory on an 8 GB Mac

- **One speech model at a time.** `ModelSlot` drops the loaded model before it loads another. This includes the language detector, a switch of language mid-meeting (the pipeline worker lets go of its engine before the new one loads), and Whisper MSA vs Hinglish, which share a file but are separate engines.
- **When the model is loaded and freed:** it loads when you press Record. It is freed 60 s after recording stops, or straight away when the window loses focus while idle.
- **Warnings:**
  - Before loading the model, the app warns if less than 2 GB is available or macOS memory pressure is "warn" or worse.
  - While recording, it checks every 5 s and warns if pressure becomes critical.
- **Audio never piles up in memory.** It flows through bounded queues and is streamed to the WAV files.
- **Notes come after recording, one model at a time.**
  - When a recording stops and notes will be written, the speech model is freed straight away instead of after 60 s. The runner confirms it is gone (a dead `Weak` to every engine the slot loaded) before anything else happens.
  - Notes are refused if a recording still holds the speech model.
  - Then free memory is checked. The 2B is refused below 1.0 GB available and warned about below 1.9 GB. The 4B is refused below 2.5 GB, with a suggestion of the 2B if it is installed, and warned about below 3.3 GB. These follow the worker's measured peaks (resident size, including the memory-mapped model file): 1.72 GB for the 2B and 3.11 GB for the 4B, above research's 1.48 and 2.2 GB. Critical pressure always refuses.
  - Only then does the worker start and load the notes model.
  - Pressing Record while notes are being written stops them, and waits for the worker to exit before the speech model loads.

## What was installed on this Mac for development, and how to remove it

Already present and not changed: Node 24 and npm, Homebrew, Command Line Tools (Swift 6.1, macOS
15 SDK), ffmpeg, gh, and the research tools listed in `docs/research.md` §13.

| What | Where | Remove with |
|---|---|---|
| Homebrew `rustup` (keg-only, not linked) | /opt/homebrew/opt/rustup | `brew uninstall rustup` |
| Rust stable toolchain 1.100.1 with clippy and rustfmt (installed by `rustup default stable`) | ~/.rustup (about 1.4 GB) | `rustup self uninstall` (before `brew uninstall rustup`), or `rm -rf ~/.rustup` |
| Cargo registry and crate cache | ~/.cargo (about 0.8 GB) | `rm -rf ~/.cargo` |
| sherpa-onnx 2.0.4 prebuilt static library, downloaded by the `sherpa-onnx` crate's build script | target/sherpa-onnx-prebuilt (inside the repo, gitignored) | `cargo clean`, or `rm -rf target` |
| Rust build output, and the test copy of the models (about 660 MB) | target/ (gitignored, about 4 GB) | `rm -rf target` |
| npm packages for the UI, including the Tauri CLI and the Noto fonts | app/node_modules (gitignored, about 100 MB) | `rm -rf app/node_modules` |
| Models downloaded by the app | ~/Library/Application Support/io.github.moabbas7.habibi | `rm -rf ~/Library/Application\ Support/io.github.moabbas7.habibi` |
| Meetings recorded during testing | ~/Documents/Habibi | Delete them in Finder |
| Desktop alias **Habibi** that opens the built app | ~/Desktop/Habibi | Drag it to the Bin, or `rm ~/Desktop/Habibi` |
| Microphone and System Audio Recording permissions for Habibi | System Settings → Privacy & Security | `tccutil reset Microphone io.github.moabbas7.habibi`, then `tccutil reset AudioCapture io.github.moabbas7.habibi` |

Added in the language-packs phase:

| What | Where | Remove with |
|---|---|---|
| Homebrew `cmake` 4.5.1 (builds whisper.cpp for the `whisper-rs` crate) | /opt/homebrew | `brew uninstall cmake` |
| whisper.cpp 1.8.3 sources and build, from the `whisper-rs-sys` crate | ~/.cargo/registry and target/ (gitignored) | `cargo clean` (build); the crate sources go with `rm -rf ~/.cargo` |
| Test copies of IndicConformer Hindi, Whisper base and, after a heavy run, both Whisper turbo files (about 1.4 GB) | target/test-models (gitignored) | `rm -rf target/test-models` |
| Language packs downloaded by the app | ~/Library/Application Support/io.github.moabbas7.habibi/models | Remove them in Settings → Language packs, or delete the folder |

The Homebrew `whisper.cpp` and `llama.cpp` from the research are still installed and unused by
the app, which builds its own.

Added in the notes phase:

| What | Where | Remove with |
|---|---|---|
| llama.cpp sources and build, from the `llama-cpp-sys-2` 0.1.161 crate (plus `llama-cpp-2`, `security-framework` already present) | ~/.cargo/registry and target/ (gitignored) | `cargo clean` (build); the crate sources go with `rm -rf ~/.cargo` |
| The notes worker copied for the bundle | app/src-tauri/binaries/ (gitignored) | `rm -rf app/src-tauri/binaries` |
| Test copies of Qwen3.5-2B and, after a heavy run, Qwen3.5-4B (about 4 GB) | target/test-models (gitignored) | `rm -rf target/test-models/qwen3.5-*` |
| Notes models downloaded by the app | ~/Library/Application Support/io.github.moabbas7.habibi/models | Remove them in Settings → Language packs → Meeting notes, or delete the folder |
| The cloud-notes API key, if you saved one | login Keychain | Settings → Meeting notes → Remove key, or `security delete-generic-password -s io.github.moabbas7.habibi.cloud-notes -a <service>` (the account is shown in Keychain Access) |
| A Keychain test item, only if a test run was interrupted | login Keychain | `security delete-generic-password -s io.github.moabbas7.habibi.test` |

Added in the import phase:

| What | Where | Remove with |
|---|---|---|
| `ogg` 0.9 (Ogg reader, BSD-3-Clause) and `opus` 0.4 with `opusic-sys` 0.7 (libopus 1.5, BSD-3-Clause, built from its bundled source by cmake, statically linked) | ~/.cargo/registry and target/ (gitignored) | `cargo clean` (build); the crate sources go with `rm -rf ~/.cargo` |
| `tauri-plugin-dialog` 2 (the open panel, called from Rust only) and the `app` feature of `cidre` (the pasteboard) | ~/.cargo/registry and target/ | as above |
| Meetings imported or compressed during testing | ~/Documents/Habibi | Delete them in Finder |

No new Homebrew packages: ffmpeg (already installed) was used once to make the small committed test files.

Added in the release phase:

| What | Where | Remove with |
|---|---|---|
| Release build output (the app, the notes worker, the .dmg) | target/release (gitignored, about 6 GB) | `rm -rf target/release` |
| dmgbuild 2.0.0, ds-store and mac-alias, only while `make-dmg.sh` runs | a temporary venv in `$TMPDIR` | removed automatically |
| A copy of the .dmg for manual check 46 | ~/Desktop/habibi-dmg-test | `rm -rf ~/Desktop/habibi-dmg-test` |

Added for the README images (see *Showcase images and video*):

| What | Where | Remove with |
|---|---|---|
| `playwright` 1.66.0 (npm dev dependency; drives a headless browser) | app/node_modules (gitignored) | `cd app && npm uninstall playwright` |
| Playwright's own headless Chromium (chromium-headless-shell, about 220 MB), separate from any other Playwright cache on the Mac | app/.playwright (gitignored) | `rm -rf app/.playwright` |
| Pillow and numpy, only while `compress.py` and `music.py` run under `uv run --with …` | uv's cache | `uv cache prune` |

## Manual checks still to do

These need a person at the Mac: real permission prompts, a voice, and a look at the screen.
Run them with the bundled app, opened from the Desktop alias or with
`open target/debug/bundle/macos/Habibi.app`.

1. **Model download.**
   - On first start, the main pane offers **Download (0.7 GB)**. Click it.
   - The progress bar should fill and finish, and **Record** should become active.
   - Quit during a second try to check it resumes: the button then reads **Resume download**.
2. **Permissions.** Click **Record**.
   - macOS should ask for the **Microphone**, then for **System Audio Recording**, and both prompts should name **Habibi** (not the terminal or cmux).
   - Allow both.
3. **Recording with a known input.**
   - While recording, run `afplay research/data/en-libri/en-libri_003.wav` (23 s) and speak a sentence or two yourself.
4. **"You" and "Others" lines.**
   - Grey draft lines should appear while someone talks, then turn into final lines.
   - The clip should appear under **Others** and read close to: *"From the respect paid her on all sides she seemed like a queen, and from the adoration with which she was treated by two or three she appeared an object of worship. The Queen Mother gave the French the most affectionate reception. France was her native country…"*
   - What you said should appear under **You**.
5. **Saved files.**
   - Click **Stop**. The meeting should appear at the top of the sidebar, and opening it should show the saved lines.
   - **Show in Finder** should open `~/Documents/Habibi/<date> Meeting/`, which should hold:
     - `transcript.md`: timestamped `**[hh:mm:ss] You:**` and `Others:` lines, with `duration_s` in the front matter
     - `you.wav` and `others.wav`, both playable
6. **Permission-denied banners.**
   - Turn Habibi off under System Settings → Privacy & Security → Microphone, or run `tccutil reset Microphone io.github.moabbas7.habibi` and click **Don't Allow** at the prompt.
   - Record again. A banner should say Habibi can't hear your microphone, with an **Open System Settings** button that opens the Microphone pane.
   - Do the same for **Screen & System Audio Recording** and check the "isn't allowed to record system audio" banner, or the "No sound from other apps yet" hint after about 10 s.
7. **Memory.** With a browser and other apps open, check that a "Low memory" banner appears when memory is tight. In Activity Monitor, `habibi` should stay around 1.2 GB while recording and drop about 60 s after **Stop**, or when you switch to another app.
8. **Language packs.**
   - Settings → Language packs: each item should show its size, licence (with the conversion's licence where there is one) and credit line before you download.
   - Indian languages: tick Hindi and Tamil. The button should show the total (about 0.4 GB) and download both with one progress bar. **Remove** should delete one again.
   - Arabic: download both parts (1.1 GB). If the disk is nearly full, the button should be disabled with a message saying how much is needed and how much is free.
9. **Language picker.**
   - Next to **Record**: English, the Indian languages and the Arabic varieties, with ones not downloaded greyed out and marked "(not downloaded)".
   - The choice should still be selected after quitting and reopening Habibi.
10. **Accuracy notes.** Choosing Egyptian, Emirati, Saudi or Moroccan Arabic, Kannada, Tamil or Hinglish should show "Accuracy is still improving for this language". Bengali (for example) should show "hasn't been measured yet". English, Hindi and MSA should show no note.
11. **Arabic display.**
    - Choose Arabic: Modern Standard, record, and play `afplay research/data/ar-fleurs/ar-fleurs_019.wav`. The line should appear after the pause and read right to left, aligned to the right of its column.
    - Speak or play a line mixing Arabic and English (for example "الاجتماع على Zoom بكرة"): the English word should stay in place inside the right-to-left line, and the line should still read right to left if it starts with the English word.
12. **Indian scripts.**
    - Hindi: play `research/data/hi-fleurs/hi-fleurs_019.wav`; the Devanagari should join correctly (conjuncts such as "ध्य", no dotted circles).
    - Tamil: play a clip from `research/data/ta-fleurs/`; the Tamil should render with its own font.
    - If you download Urdu, its lines should read right to left.
    - A Hindi line with English words should display in order.
13. **Automatic detection.**
    - With English, Hindi (or Arabic) and **Automatic language detection** downloaded, choose "Detect automatically". Record, and play the Hindi clip.
    - After about 4 s of speech, the header should read "Detected: Hindi", and the clip's text should appear.
    - Then use **Change language…** to pick English. It should read "switching…", then "English", and later speech should be transcribed in English.
14. **Memory while switching.** In Activity Monitor during step 13, `habibi` should never hold two models at once: about 0.7 GB with IndicConformer and up to ~1.5 GB with Parakeet, never their sum. With an Arabic model, about 0.9–1 GB.
15. **Transcript script.** Settings → Transcript script should show "Native script" selected, with Mixed and Romanized greyed out and the "Not available yet" note.
16. **Credits.** Settings → Credits should list Parakeet, Silero VAD, IndicConformer (MIT; conversion Apache-2.0), OpenAI Whisper (MIT; conversion MIT) and the Arabic-dialect Whisper (Apache-2.0; conversion Apache-2.0, with the training-data note). **Licence texts** should open the MIT, Apache-2.0 and CC BY 4.0 texts.
17. **Notes model download.**
    - Settings → Language packs → **Meeting notes** should list Qwen3.5-2B (1.3 GB) and Qwen3.5-4B (2.7 GB), each with its licence (Apache-2.0; conversion by Unsloth, Apache-2.0) and credit.
    - Downloading only a notes model should not add voice activity detection to the total.
    - Settings → Credits should now include Qwen3.5-2B, Qwen3.5-4B and llama.cpp (MIT).
18. **Notes after Stop.** With the 2B downloaded, record a short English meeting with a clear decision and an action item ("Let's move the launch to Friday. Sara, send the plan tomorrow."), then click **Stop**.
    - The meeting opens, with a **Notes** block above the transcript showing progress ("Freeing the speech model…", "Writing notes…", "Checking names, dates and numbers…"), then the summary, decisions and action items.
    - In Activity Monitor, `habibi` should drop back (speech model freed) before `habibi-notes` appears. The two models should never be resident together, and `habibi-notes` should disappear when the notes are done.
19. **Citations.** Click a timestamp next to a decision. The transcript should scroll to that line and highlight it briefly, also in an Arabic meeting (right-to-left).
20. **Language of the notes.** For a Hindi, Tamil or Arabic meeting, choose "In the meeting's language", then **Write again**. The notes should be in that language and script, read correctly (`dir="auto"`, right to left for Arabic), and still show English timestamps and labels.
21. **Regenerate.** **Write again** should replace the notes, in the app and in `transcript.md`: open it in Finder and check there is one `## Notes` section above `## Transcript`, with `[hh:mm:ss]` citations and `⚠` lines, and the transcript unchanged.
22. **Unverified items.** In a meeting where the notes mark something ⚠ (an Arabic meeting with the 2B is likely to), the flag should show under the item in the warning colours, and the header should count the things to check. The same lines should be in the `.md` file.
23. **Empty or cut-off notes.** If a model's answer is cut off (for example the 4B writing Tamil notes in Tamil), the notes block should say "The notes were cut off … so nothing was saved", and earlier notes should still be there.
24. **Low memory.** With many apps open so that less than 1 GB is free (or 2.5 GB for the 4B), writing notes should refuse with a message saying how much is free and needed. With the 4B and the 2B both installed, the message should suggest the 2B.
25. **Record during notes.** Press **Record** while notes are being written. Recording should start, an info banner should say the notes were stopped, and `habibi-notes` should be gone from Activity Monitor.
26. **Arabic note.** Open an Arabic meeting with no cloud key: under the notes controls, a note should say local Arabic notes may be unreliable and suggest adding a cloud key.
27. **Cloud key.** Settings → Meeting notes → tick **Use a cloud service with my own key**.
    - It should show Anthropic, `https://api.anthropic.com` and `claude-sonnet-5-5`, with the line "Cloud notes use your own account with the service and may cost money".
    - Save a key. Keychain Access should show `io.github.moabbas7.habibi.cloud-notes`, and `settings.json` should not contain the key.
    - After a rebuild, macOS may ask whether Habibi may use the key in your keychain: the ad-hoc signature changes with every build. Choose **Always Allow**.
    - Switching to OpenAI-compatible should fill `https://api.openai.com/v1` and an empty model field.
28. **Consent.** In a meeting, choose **With Anthropic (your key)** and **Write notes**.
    - An inline card should name the service and address, show the exact text in a scrollable box and its size, and offer **Send**, **Cancel** and "Don't ask again".
    - **Cancel** should send nothing: no network activity, for example in Little Snitch or `nettop -p habibi`.
    - **Send** should write the notes, marked "Written by Anthropic (claude-sonnet-5-5), a cloud service".
    - With "Don't ask again" ticked, the next time should skip the card. The service should be listed under "Sent without asking each time", and **Ask again** should bring the card back.
29. **Turning cloud off.** Untick **Use a cloud service**: the key should be removed from the Keychain, and the notes controls should offer only "On this Mac".

30. **Import from the menu.** File → **Import Audio File…** (⌘O), and the **Import audio…** button in the sidebar, should open a panel showing only .opus, .ogg, .m4a, .mp3, .wav, .mp4 and .mov files. Choose one: the file name and length should appear with the language picker and **Transcribe**.
31. **Drag and drop.** Drag a file over the window: a "Drop to import" outline should appear and go when you drag away. Dropping two files should say "Drop one file at a time". Dropping a file while recording should be refused with "Stop the recording before importing a file".
32. **A real WhatsApp voice note.** Export one from WhatsApp (Share → Save to Files, or from a chat export), import it in its language and check the transcript. The meeting should be listed as "Imported", with the original file name under its title, and lines labelled "Speaker" in grey.
33. **A video from an iPhone.** Import a .mov recorded on an iPhone (and an .mp4 from a screen recording): only the sound should be transcribed.
34. **Progress and Cancel.** Import a file of several minutes. The bar should move with "1:23 of 4:10 transcribed". **Cancel** should say "The import was cancelled. Nothing was saved", and no "… Import" folder should be left in ~/Documents/Habibi. In Activity Monitor, only one model should be loaded at any time.
35. **A damaged or wrong file.** Rename a .txt to .m4a and import it, and import a .flac: each should show a clear message, and nothing should be saved.
36. **Import, then notes.** After an import, notes should be written as for a recording (automatically, if that is on), and their citations should jump to "Speaker" lines.
37. **Let people know.** While recording, **Let people know** should open the message with English · العربية · हिन्दी tabs. **Copy** should say "Copied"; paste it in Notes or a chat to check the text, and check Arabic reads right to left. Nothing should be sent anywhere (Little Snitch or `nettop -p habibi`).
38. **The reminder.** Start a recording: a reminder should offer **Copy message**, **Other languages…** and **Dismiss**. Untick Settings → Let people know → "Remind me when a recording starts", and it should no longer appear.
39. **Own wording.** In Settings → Let people know, edit the Arabic message and **Save**: the tab should say "(yours)", and copying in a meeting should give your text. **Reset to default** should bring back the built-in one.
40. **Arabic and Hindi wording.** Ask a native speaker of each to read the built-in messages, with and without cloud notes set up, and say whether they are natural and polite.
41. **Messages with cloud notes set up.** With a cloud key saved, the default messages should no longer say nothing is uploaded ("The transcription happens on my device"); Settings should explain why. Remove the key and the promise should come back.
42. **The reminder on the consent card.** With no cloud key, record a meeting and copy the default message. Then save a cloud key, choose cloud notes for that meeting and **Write notes**: the card should remind you that you told people nothing would be uploaded, and it should appear even if "Don't ask again" was ticked for that service before.
43. **Meeting audio: compressed.** With the default, record a minute and stop. After a few seconds the folder should hold `you.m4a` and `others.m4a` and no WAVs; both should play in QuickTime. The meeting list should show its size (about 0.5 MB a minute).
44. **Meeting audio: WAV and delete.** Choose "Keep the original WAV files", record and check the WAVs stay. Choose "Delete the audio", record and check only `transcript.md` is left, and that notes can still be written.
45. **App icon.** Check the app icon in the Dock, Finder and Desktop at small and large sizes: an orange rounded square with a cream speech bubble holding a dark green ब and ب, and a red dot. It should be the same size as other apps' icons in the Dock, look right in light and dark mode, and still read as a bubble in Finder's list view (16 px). If an old blank icon is still shown, run `killall Dock; killall Finder`.

46. **Installing the release .dmg from a fresh copy** (before tagging a release). Build the .dmg (see *Release build*), then make a copy that macOS treats as downloaded from the internet:

    ```sh
    mkdir -p ~/Desktop/habibi-dmg-test
    cp target/release/bundle/dmg/Habibi_0.1.0_aarch64.dmg ~/Desktop/habibi-dmg-test/
    xattr -w com.apple.quarantine "0081;$(printf %x "$(date +%s)");Safari;" ~/Desktop/habibi-dmg-test/Habibi_0.1.0_aarch64.dmg
    ```

    - Quit any running Habibi, and move any older copy out of /Applications.
    - Open the copied .dmg. The window should show Habibi on the left, an arrow, and **Applications** on the right, with the volume named "Habibi 0.1.0" and Habibi's icon.
    - Drag Habibi to Applications, eject the disk image, and follow the README's **Install** steps 4–7 word for word: the first open is refused; System Settings → Privacy & Security → **Open Anyway** works; the second dialog's **Open Anyway** opens it. Note any wording that differs from the README.
    - Settings should show "Habibi 0.1.0" at the bottom.
    - Download English, press **Record**: both permission prompts should name **Habibi**. Record a few seconds and check the lines and the saved meeting.
    - Download Qwen3.5 2B and write notes for that meeting: this checks the notes worker runs from `/Applications/Habibi.app`.
    - Quit, reopen from Launchpad or Finder: it should open with no warning.
    - Afterwards, `rm -rf ~/Desktop/habibi-dmg-test`. The copy in /Applications can stay or go to the Bin.

## Showcase images and video

The images in `docs/media/` come from the **showcase**: Habibi's real Svelte interface with a
mocked backend (`@tauri-apps/api/mocks`) and fictional sample meetings, rendered in a headless
browser. It never touches the desktop, the real app or any macOS permission. It's for development
only: it's a separate Vite entry (`app/vite.showcase.config.ts`, `app/showcase/`), and the app's
own build (`vite.config.ts`, `index.html`) never includes it.

- `app/showcase/data.ts`: the sample data (made-up people and companies), typed against
  `src/lib/api.ts`, so `npm run check` catches drift. The consent messages are the defaults for
  when cloud notes are set up, which don't promise that nothing is uploaded.
- `app/showcase/main.ts`: the mocked commands and events, and `window.showcase.liveAt(ms)`,
  which plays the live transcript.
- `app/showcase/social.html`: the 1280×640 social preview card.
- `app/showcase/capture.mjs`: drives the interface the way a user would (Record, a meeting,
  Settings, "Let people know") and saves each scene at 2× in light and dark, plus the social
  preview and the 256 px logo. It first checks the transcript's speaker colours in both
  themes (You and Others in their own colours, an imported meeting's "Speaker" in grey, using
  a sample import listed only with `?imported=1`), and stops before writing anything if
  they're wrong.
- `app/showcase/compress.py`: reduces the screenshots to a 256-colour palette (the interface is
  flat colour, so text stays sharp).
- `app/showcase/video.html`: the launch video's composition, with its storyboard at the top.
  It shows the showcase in four windows and draws every frame as a function of time (`seek(t)`).
- `app/showcase/music.py`: the soundtrack, synthesized with numpy (24 s, 120 BPM, cuts on the
  beat).
- `app/showcase/video.mjs`: renders the 720 frames (1920×1080, 30 fps), makes the music, and
  encodes `docs/media/habibi-launch.mp4` and `habibi-launch.gif` with ffmpeg. Its working
  files go in `target/showcase-video` and are deleted when it finishes (about 120 MB while it
  runs). It takes about 10 minutes on the M1 test Mac.

```sh
cd app
npm run showcase       # the showcase in a normal browser, at http://localhost:1421
# One-time: Playwright's headless browser, kept inside the project (about 220 MB).
PLAYWRIGHT_BROWSERS_PATH=$PWD/.playwright npx playwright install chromium-headless-shell
npm run showcase:capture -- ../target/showcase-raw            # all scenes; or name some: ... live notes
uv run --with pillow python -I showcase/compress.py ../target/showcase-raw ../docs/media

# The launch video (needs ffmpeg and uv). Writes docs/media/habibi-launch.mp4 and .gif.
npm run showcase:video
npm run showcase:video -- stills 2.5,9.5,18.7   # or check single moments first (PNGs in target/showcase-video)
```

Don't edit files under `app/` while a capture or the video renders: the Vite server behind
them could reload the page mid-render. `docs/media/social-preview.png` is uploaded by hand in
the repository's Settings → General → Social preview.

To remove the tooling: `rm -rf app/.playwright`, then `cd app && npm uninstall playwright`.

## Release build

Habibi's releases are Apple silicon only (arm64), ad-hoc signed and **not notarised** (there is no Apple Developer account), so users allow the first open in System Settings → Privacy & Security → Open Anyway, as the README explains.

**Locally** (same environment as *Build and run*; the release build needs about 6 GB more disk in `target/release`):

```sh
cd app && npm ci && npm run tauri build      # release; builds and signs the notes worker too
cd .. && app/scripts/make-dmg.sh target/release/bundle/macos/Habibi.app \
  target/release/bundle/dmg/Habibi_0.1.0_aarch64.dmg
shasum -a 256 target/release/bundle/dmg/Habibi_0.1.0_aarch64.dmg
```

- `app/scripts/make-dmg.sh` checks the app first: arm64 only for `habibi` and `habibi-notes`, a valid signature (`codesign --verify --deep --strict`), the microphone entitlement, and the version and minimum macOS in `Info.plist` matching `tauri.conf.json`. Then it builds the .dmg with [dmgbuild](https://github.com/dmgbuild/dmgbuild) (`app/dmg/settings.py`: the app, an arrow and an Applications link, LZMA-compressed). dmgbuild writes the Finder layout itself, so no Finder automation prompt appears and it works the same on CI. It is installed into a temporary venv from `app/dmg/requirements.txt`, pinned with hashes, and removed afterwards.
- Release builds use thin LTO (root `Cargo.toml`). The first one takes about 15–20 minutes on the M1 test Mac.

**On GitHub** (`.github/workflows/release.yml`): pushing a tag like `v0.1.0` runs it, and nothing else does.
1. The commit-message attribution check runs on the tag's whole history.
2. `.github/scripts/check-version.sh` checks the tag matches the version in the workspace `Cargo.toml`, `tauri.conf.json`, `package.json` and `package-lock.json`, and that `.github/release-notes/<tag>.md` exists.
3. It runs the unit tests, builds from a clean checkout (no caches), packages the .dmg and its `.sha256`, and uploads both as a workflow artifact.
4. It creates a **draft** release with the two files and the release notes, plus the checksum and the Open Anyway pointer. It never publishes: review the draft on GitHub and publish it by hand.

**To cut a release:** set the version (workspace `Cargo.toml`, `app/src-tauri/tauri.conf.json`, `app/package.json`, then `npm install --package-lock-only` in `app/`), write `.github/release-notes/vX.Y.Z.md`, run the manual checks (including 46), then `git tag vX.Y.Z && git push origin vX.Y.Z`.

## Not in this phase

- Nemotron true streaming
- mixed-script and romanized output (no measured model does it yet)
- Arabic dialect identification (only the language is detected; the dialect is the user's choice)
- diarization (notes see only "You" and "Others", so owners come from names said aloud)
- Windows and Linux capture

The `SpeechEngine` trait and the `habibi-audio` platform modules are where these plug in.
