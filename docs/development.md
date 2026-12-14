# Developing Habibi

Habibi v1 is a Tauri 2 app: a Rust core with a web UI (Svelte 5 + TypeScript). It is built on
macOS first. Windows and Linux plug in behind the same interfaces later. The stack follows
`docs/research.md` §10.

## Layout

| Path | What it is |
|---|---|
| `crates/habibi-core` | Platform-independent core. It has no Tauri dependency, so it is quick to test.<br>- `models.rs`: model catalogue and downloader (checksum, resume, disk check)<br>- `engine.rs`: speech engines, plus `ModelSlot`, which holds at most one speech model<br>- `pipeline.rs`: VAD and live transcription<br>- `session.rs`: one recording<br>- `meeting.rs`: Markdown and WAV files on disk<br>- `memory.rs`: free memory and macOS memory pressure<br>- `audio.rs`: stream labels and the resampler |
| `crates/habibi-audio` | Capture. On macOS: the microphone through `cpal` and system audio through a Core Audio process tap (`cidre`). Other platforms are stubbed in `other.rs`. |
| `app/` | The Tauri app: the Svelte UI in `src/`, and the Rust commands, config and `Info.plist` in `src-tauri/`. |
| `research/` | Phase 0 research harness (Python). It is not used by the app. |

## Build and run

```sh
# Rust from Homebrew's rustup is keg-only: put it on PATH for this shell.
export PATH="/opt/homebrew/opt/rustup/bin:$PATH"
# Keep memory down on an 8 GB Mac: two compile jobs at a time.
export CARGO_BUILD_JOBS=2

cd app
npm ci
npm run tauri build -- --debug      # builds target/debug/bundle/macos/Habibi.app
open ../target/debug/bundle/macos/Habibi.app
```

- **Build times:** the first build takes about 6 minutes on the M1 test Mac; later builds take about 1–2 minutes.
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
HABIBI_RUN_MODEL_TESTS=1 cargo test -p habibi-core --test transcribe
cd app && npm run check && npm run build            # UI type check and build
cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings
```

- **`tests/model_manager.rs`** runs a small local HTTP server with switchable faults: a corrupted file, a dropped connection, a server that ignores `Range`, and a full disk. It checks:
  - checksum verification
  - resume with `Range`
  - a clean restart when the range is ignored
  - the free-disk check before any request
  - the host allow-list
  - cancellation
- **`tests/transcribe.rs`** downloads Parakeet (about 660 MB) through the model manager into `target/test-models`, or `$HABIBI_TEST_MODELS`. It transcribes two short LibriSpeech clips (`crates/habibi-core/tests/fixtures`, CC BY 4.0) and checks:
  - the word error rate of each clip
  - the full live pipeline: VAD, interim and final lines, and "You" and "Others" kept separate
  - Without the models, and without `HABIBI_RUN_MODEL_TESTS=1`, it prints a note and passes.
  - Peak memory of this test on the test Mac: **1.17 GB**.

CI (`.github/workflows/ci.yml`) runs all of this on `macos-latest`, caches the models, and builds
the app. It also runs the same no-AI-attribution check on commit messages as `.githooks/pre-push`.

## Where the app keeps data

| What | Where |
|---|---|
| Speech models (downloaded on first use, never bundled) | `~/Library/Application Support/io.github.moabbas7.habibi/models/` |
| Meetings (`transcript.md`, `you.wav`, `others.wav` per meeting) | `~/Documents/Habibi/` |

Nothing is sent anywhere. The only network code is the model downloader. It fetches pinned
files from `huggingface.co` and `github.com` and verifies the SHA-256 of each one. The web view
has a strict CSP and makes no network requests.

## Memory on an 8 GB Mac

- **One speech model at a time.** `ModelSlot` drops the loaded model before it loads another.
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

Not installed: cmake (sherpa-onnx ships prebuilt), whisper.cpp and llama.cpp Rust bindings. Those
come with the Arabic and notes phases. The Homebrew `whisper.cpp` and `llama.cpp` from the
research are still installed and unused by the app.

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

## Not in this phase

- Arabic and Indian languages
- whisper.cpp and llama.cpp
- Nemotron true streaming
- diarization
- meeting notes
- Windows and Linux capture

The `SpeechEngine` trait and the `habibi-audio` platform modules are where these plug in.
