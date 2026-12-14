# Developing Habibi

Habibi v1 is a Tauri 2 app: a Rust core with a web UI (Svelte 5 + TypeScript). It is built on
macOS first. Windows and Linux plug in behind the same interfaces later. The stack follows
`docs/research.md` §10.

## Layout

| Path | What it is |
|---|---|
| `crates/habibi-core` | Platform-independent core. It has no Tauri dependency, so it is quick to test.<br>- `catalogue.rs`: every downloadable model, pinned to a commit and a SHA-256<br>- `models.rs`: the downloader (checksum, resume, disk check, whole-pack downloads, removal)<br>- `languages.rs`: language packs, meeting languages, which model serves each, accuracy notes<br>- `engine.rs`: speech engines (Parakeet and IndicConformer on sherpa-onnx; Whisper and the language detector on whisper.cpp), plus `ModelSlot`, which holds at most one model<br>- `pipeline.rs`: VAD and live transcription, language detection and switching mid-meeting<br>- `session.rs`: one recording<br>- `meeting.rs`: Markdown and WAV files on disk<br>- `settings.rs`: the remembered meeting language (`settings.json`)<br>- `memory.rs`: free memory and macOS memory pressure<br>- `audio.rs`: stream labels and the resampler |
| `crates/habibi-audio` | Capture. On macOS: the microphone through `cpal` and system audio through a Core Audio process tap (`cidre`). Other platforms are stubbed in `other.rs`. |
| `app/` | The Tauri app: the Svelte UI in `src/`, and the Rust commands, config and `Info.plist` in `src-tauri/`. |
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

- **Build times:** the first build takes about 6 minutes on the M1 test Mac, plus about a minute for whisper.cpp (built once by cmake, in Release, with Metal only and no other GPU backends); later builds take about 1–2 minutes.
- **Disk:** `target/` grows to about 4 GB.
- **Debug info:** debug builds keep line tables only (root `Cargo.toml`). Linking full debug info runs an 8 GB Mac out of memory.

**Test permissions with the bundled app, not `tauri dev`.** macOS gives the microphone and
system-audio permissions to the process that launched the app. Under `npm run tauri dev`, that
is your terminal. The prompts then name the terminal, and any denial applies to the terminal
too. The `.app` bundle is ad-hoc signed (`signingIdentity: "-"`) and has its own usage strings
from `app/src-tauri/Info.plist`.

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
HABIBI_RUN_HEAVY_MODEL_TESTS=1 cargo test -p habibi-core --test arabic   # the heavy ones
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

`HABIBI_WHISPER_CPU=1` keeps whisper.cpp off the GPU, for machines without Metal (CI sets it).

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
**heavy** ticked to run the Whisper turbo tests too. It also runs the same no-AI-attribution check on commit messages as `.githooks/pre-push`.

## Where the app keeps data

| What | Where |
|---|---|
| Speech models (downloaded from Settings → Language packs, never bundled) | `~/Library/Application Support/io.github.moabbas7.habibi/models/` |
| Remembered meeting language | `~/Library/Application Support/io.github.moabbas7.habibi/settings.json` |
| Meetings (`transcript.md`, `you.wav`, `others.wav` per meeting) | `~/Documents/Habibi/` |

Nothing is sent anywhere. The only network code is the model downloader. It fetches pinned
files from `huggingface.co` and `github.com` and verifies the SHA-256 of each one. The web view
has a strict CSP and makes no network requests.

## Language packs and their models

| Pack | Model | Download | Memory when loaded | Licence (model; conversion) |
|---|---|---|---|---|
| English | Parakeet TDT 0.6B v2 (sherpa-onnx) | 0.66 GB | ~1.2–1.5 GB | CC-BY-4.0 |
| Indian | IndicConformer, one per language, 22 languages (sherpa-onnx) | 198 MB each | ~0.7 GB | MIT; Apache-2.0 (Parismita Global Solutions) |
| Indian (Hinglish) and Arabic (MSA) | Whisper large-v3-turbo q5_0 (whisper.cpp), one file for both | 574 MB | ~0.85 GB | MIT; MIT (whisper.cpp) |
| Arabic (dialects) | Whisper large-v3-turbo Arabic-dialectal v2 q5_0 (whisper.cpp) | 574 MB | ~0.85 GB | Apache-2.0; Apache-2.0 (JoaoZaokk) |
| Detection (optional) | Whisper base q5_1 (whisper.cpp) | 60 MB | small | MIT; MIT (whisper.cpp) |
| Every pack | Silero VAD | 0.6 MB | small | MIT |

- **Pinning.** Every file is pinned to a repository commit and checked by SHA-256 (`catalogue.rs`).
- **Community conversions.** The IndicConformer and Arabic-dialect files are the exact ones `docs/research.md` measured: the research downloaded each repo's `main` on 13 December 2026, and `main` has not moved since September 2026 (`9721eb71` and `da87605d`).
- **Script.** Transcripts are in native script only; the *Transcript script* section in Settings is the place for mixed and romanized output when a model can do it.
- **Accuracy notes.** Languages marked *improving* or *not measured* in `languages.rs` (from research §4 and §9) show a short note when selected.
- **Automatic detection.** Whisper base listens to the first ~4 s of speech and picks English, Arabic or Hindi among the installed languages. The user can always choose the language instead, or change it mid-meeting.
- **Whisper segments.** Whisper languages get no interim lines and segments of up to 25 s: research found Whisper too slow on short single utterances. Text appears after each pause.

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

Not installed: llama.cpp Rust bindings (notes phase). The Homebrew `whisper.cpp` and `llama.cpp`
from the research are still installed and unused by the app, which builds its own whisper.cpp.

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
10. **Accuracy notes.** Choosing Egyptian, Emirati or Moroccan Arabic, Kannada, Tamil or Hinglish should show "Accuracy is still improving for this language". Bengali (for example) should show "hasn't been measured yet". English, Hindi and MSA should show no note.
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

## Not in this phase

- llama.cpp
- Nemotron true streaming
- mixed-script and romanized output (no measured model does it yet)
- Arabic dialect identification (only the language is detected; the dialect is the user's choice)
- diarization
- meeting notes
- Windows and Linux capture

The `SpeechEngine` trait and the `habibi-audio` platform modules are where these plug in.
