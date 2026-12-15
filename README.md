<p align="center">
  <img src="docs/media/logo.png" width="128" height="128" alt="Habibi app icon: a speech bubble with Devanagari ब and Arabic ب">
</p>

<h1 align="center">Habibi</h1>

<p align="center">
  <strong>Meeting transcripts and notes for Arabic dialects, Indian languages, Hinglish and English,
  made on your Mac and private by default.</strong>
</p>

Most transcription tools either send your meetings to a server or work well only in English.
Habibi runs open speech models on your own Mac: no account needed, and transcription happens
on your Mac. It's built for
languages the big tools handle badly: Egyptian or Gulf Arabic, Tamil, Kannada, Hindi with
English mixed in. It's honest about how well each one works today.

Version 0.1.0 is for Macs with Apple silicon. It's free and open source (MIT).

<p align="center">
  <a href="docs/media/habibi-launch.mp4">
    <img src="docs/media/habibi-launch.gif" width="720" alt="A short tour: a live English transcript, an Arabic meeting read right to left, a Hinglish meeting, and meeting notes with a flagged amount and a citation that jumps to its line">
  </a>
  <br>
  <sub><a href="docs/media/habibi-launch.mp4">Watch the video with sound (MP4, 24 s)</a></sub>
</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/media/notes-dark.png">
  <img src="docs/media/notes-light.png" alt="A meeting's notes: a summary, decisions and action items, each with clickable timestamps; one amount is flagged as unverified">
</picture>

| Live transcript | Arabic, right to left |
|---|---|
| <picture><source media="(prefers-color-scheme: dark)" srcset="docs/media/live-dark.png"><img src="docs/media/live-light.png" alt="A meeting being recorded, with You and Others lines appearing as people speak"></picture> | <picture><source media="(prefers-color-scheme: dark)" srcset="docs/media/arabic-dark.png"><img src="docs/media/arabic-light.png" alt="An Egyptian Arabic meeting, each line reading right to left with English words in place"></picture> |
| **Hinglish, in Devanagari** | **"Let people know"** |
| <picture><source media="(prefers-color-scheme: dark)" srcset="docs/media/hindi-dark.png"><img src="docs/media/hindi-light.png" alt="A Hinglish meeting written in Devanagari"></picture> | <picture><source media="(prefers-color-scheme: dark)" srcset="docs/media/consent-dark.png"><img src="docs/media/consent-light.png" alt="The Let people know panel during a recording, showing the Arabic message ready to copy"></picture> |
| **Language packs** | |
| <picture><source media="(prefers-color-scheme: dark)" srcset="docs/media/packs-dark.png"><img src="docs/media/packs-light.png" alt="Settings, Language packs: downloaded languages, two more ticked, with sizes, licences and credits"></picture> | |

<sub>The screenshots and video show fictional sample meetings, made with Habibi's own interface and made-up data.</sub>

## Contents

- [What it does](#what-it-does)
- [Languages and how well they work](#languages-and-how-well-they-work)
- [Privacy](#privacy)
- [Requirements](#requirements)
- [Install](#install)
- [Building from source](#building-from-source)
- [Contributing and helping the research](#contributing-and-helping-the-research)
- [Credits](#credits)
- [Licence](#licence)

## What it does

- **Live transcription.** Press **Record** and Habibi writes what is said as it is said. Your
  microphone is labelled **You**, and the sound from your Mac (the other people in a Zoom,
  Meet, Teams or WhatsApp call) is labelled **Others**. Arabic and Urdu read right to left,
  and lines that mix scripts display in the right order.
- **Language packs.** Download only the languages you need, from Settings → Language packs.
  Each pack shows its size, licence and credit before you download it:
  - **English**: NVIDIA Parakeet.
  - **Indian**: IndicConformer by AI4Bharat for all 22 scheduled Indian languages (choose the
    ones you want), plus Hinglish (Hindi with English) on Whisper.
  - **Arabic**: Modern Standard Arabic on Whisper, and Egyptian, Gulf (Emirati, Saudi),
    Levantine, Iraqi, Moroccan, Yemeni, Sudanese and other dialects on a Whisper model
    fine-tuned for dialects.
  - **Automatic detection** (optional): tells English, Arabic and Hindi apart at the start of
    a meeting. You can always choose or change the language yourself, even mid-meeting.
- **Meeting notes.** When a meeting ends, a small local model (Qwen3.5 2B, or the optional,
  better 4B) writes a summary, decisions and action items, in English or the meeting's
  language. Every item cites the lines it came from; click a citation to jump there.
- **The fact check.** Small models sometimes invent names, dates and amounts. Habibi checks
  every name, date, number and amount in a decision or action item against the lines it
  cites. An owner or due date it can't find there is removed. Anything else it can't find
  is kept but marked ⚠, so you know what to double-check.
- **Import.** Transcribe an existing recording: **WhatsApp voice notes** (.opus, .ogg),
  .m4a, .mp3 and .wav audio, and the sound from .mp4 and .mov videos. Use File → Import
  Audio File… (⌘O) or drag a file onto the window. The original file is never changed.
- **"Let people know."** A ready-made message in English, Arabic and Hindi, or your own
  words, telling the others in the meeting that you're transcribing it. It's copied to
  your clipboard when you press **Copy** and never sent by Habibi. A reminder can appear when
  a recording starts.
- **Local storage.** Each meeting is a folder in `~/Documents/Habibi` holding a readable
  `transcript.md` (with the notes at the top) and the audio. Settings → Meeting audio
  chooses whether the audio is compressed (the default, about 0.5 MB a minute), kept as WAV
  files, or deleted after transcription.

## Languages and how well they work

These ratings come from tests on a deliberately modest Mac (an 8 GB M1). The full method,
the numbers and their limits are in [docs/research.md](docs/research.md). Word error rate
(WER) is the share of words that come out wrong: lower is better. Below about 15% a
transcript reads well; above 30% it needs real correcting. Habibi shows a short note in the
app when you choose a language that isn't rated **good**.

| Rating | Languages | Measured WER |
|---|---|---|
| **Good** | English | 1.6% |
| | Hindi | 11% read speech, 19% natural speech |
| | Arabic: Modern Standard (formal) | 11% |
| **Still improving** | Arabic: Egyptian | 50% |
| | Arabic: Gulf (Emirati) | 52% |
| | Arabic: Levantine (tested on Jordanian) | 35% |
| | Arabic: Moroccan (Maghrebi) | 62% |
| | Arabic: Gulf (Saudi), Iraqi, Yemeni, Sudanese | 10–24%, but only on the dialect model's own training data, so real meetings are likely to do worse |
| | Kannada | 19% read, 43% natural speech (only ~10% of characters wrong: readable, needs correcting) |
| | Tamil | 26% read, 37% natural speech (~11% of characters wrong) |
| | Hinglish (Hindi with English) | ~42% on a script-independent score; written in Devanagari |
| **Not measured yet** | Assamese, Bengali, Bodo, Dogri, Gujarati, Konkani, Kashmiri, Maithili, Malayalam, Manipuri, Marathi, Nepali, Odia, Punjabi, Sanskrit, Santali, Sindhi, Telugu, Urdu | – |
| | Arabic: other or mixed dialects (for example Algerian, Tunisian, Syrian, Lebanese) | – |

**Meeting notes** are good from English, Hinglish and Tamil-English meetings when written in
English. **Notes from Arabic meetings aren't reliable with any local model yet**: in the
research every one invented a date, a person or an amount. The fact check catches much of
this, but for Arabic meetings Habibi suggests cloud notes with your own key (see
[Privacy](#privacy)). Notes written in Tamil script aren't reliable either; choose English
notes for Tamil and Kannada meetings.

Not done yet: mixed-script or romanized output (for example Hinglish in Latin letters, or
Arabizi), telling apart more than two speakers, and Windows and Linux.

## Privacy

**Everything happens on your Mac by default.** Recording, transcription, import and storage
always run locally, and so do meeting notes unless you choose cloud notes with your own key
(below). Habibi has no account, no analytics, no crash reporting and no update check.

**What stays on your Mac, and where:**

| What | Where |
|---|---|
| Meetings: `transcript.md` with the notes, and the audio if you keep it | `~/Documents/Habibi/` |
| Downloaded models | `~/Library/Application Support/io.github.moabbas7.habibi/models/` |
| Settings | `~/Library/Application Support/io.github.moabbas7.habibi/settings.json` |
| Your cloud-notes API key, only if you add one | the macOS Keychain, never in a file |

**What is downloaded, and from where.** The app contains no models. When you click
**Download** in Settings → Language packs, Habibi fetches model files from
**huggingface.co** and **github.com**, and nowhere else. Every file is pinned to an exact
version and checked against a SHA-256 checksum built into the app. A file that doesn't
match is refused, never used.

**When anything is sent anywhere.** Only for **cloud notes**, which are off unless you turn
them on:

1. You turn on Settings → Meeting notes → **Use a cloud service with my own key**, and save
   your own API key (Anthropic, or any OpenAI-compatible service at an address you choose).
   You pay that service directly; it may cost money.
2. You choose the cloud service for a meeting's notes and press **Write notes**.
3. Habibi shows you the service, its address and the **exact text that would be sent**, with
   its size. Nothing is sent until you press **Send**. **Cancel** sends nothing.
4. If you ticked **Don't ask again** for that service, Habibi skips step 3 for that same
   service and address. You can undo this in Settings. If you copied a "nothing is uploaded"
   message for a meeting, Habibi always asks for that meeting and reminds you what you told
   people.

Only the transcript text and the instructions for writing notes are sent, never the audio. Transcription itself never uses the
cloud.

**The consent message** goes only to your clipboard, and only when you press **Copy**.
Links you click (for example a model's source in Settings → Credits) open in your browser.

## Requirements

- **A Mac with Apple silicon** (M1 or later). Intel Macs aren't supported in this version.
- **macOS 14.2 (Sonoma) or later.** Recording the other side of a call uses a Core Audio
  feature that arrived in 14.2.
- **8 GB of memory or more.** Habibi was tested on an 8 GB M1 with a browser open. It loads
  one model at a time and warns you when memory is tight.
- **Disk space** for the app and the packs you choose:

| What | Download |
|---|---|
| The app | 55 MB (the .dmg download is 13 MB) |
| English | 0.66 GB |
| Each Indian language | 0.2 GB |
| Hinglish, and Arabic: Modern Standard (one file serves both) | 0.57 GB |
| Arabic dialects | 0.57 GB |
| Automatic detection (optional) | 0.06 GB |
| Meeting notes: Qwen3.5 2B (default) | 1.28 GB |
| Meeting notes: Qwen3.5 4B ("better notes", optional; needs about 3.3 GB of free memory) | 2.74 GB |
| Meetings | about 0.5 MB a minute with compressed audio (the default), about 4 MB a minute with WAV, almost nothing with the audio deleted |

## Install

Habibi isn't notarised by Apple, because that needs a paid Apple Developer account. The app
is signed, but not with an Apple-issued certificate, so macOS asks you to confirm the first
time you open it. You do this once.

1. **Download** `Habibi_0.1.0_aarch64.dmg` and `Habibi_0.1.0_aarch64.dmg.sha256` from the
   [Releases page](https://github.com/moabbas7/habibi/releases).
2. **Check the download** (optional, recommended). In Terminal, in the folder you downloaded
   both files to (usually `cd ~/Downloads`), run:

   ```sh
   shasum -a 256 -c Habibi_0.1.0_aarch64.dmg.sha256
   ```

   It should print `Habibi_0.1.0_aarch64.dmg: OK`.
3. **Open the .dmg** and drag **Habibi** onto the **Applications** folder beside it. Then
   eject the disk image (the ⏏ button next to "Habibi 0.1.0" in Finder's sidebar).
4. **Open Habibi** from your Applications folder. macOS refuses the first time, with
   *"Apple could not verify 'Habibi' is free of malware…"* (on macOS 14: *"…can't be opened
   because Apple cannot check it for malicious software"*). Click **Done** (or **OK**).
   Don't click Move to Bin.
5. **Allow it in System Settings:**
   1. Open the Apple menu  → **System Settings** → **Privacy & Security**.
   2. Scroll down to the **Security** section. You'll see *"Habibi" was blocked to protect
      your Mac.*
   3. Click **Open Anyway**.
   4. Enter your Mac's password (or use Touch ID).
   5. In the dialog that appears, click **Open Anyway** again.

   Habibi opens. From now on it opens normally, like any other app.
6. **Download a language pack.** Habibi opens with an offer to download English. For other
   languages, open Settings (the gear) → **Language packs**.
7. **Allow the microphone and system audio.** The first time you press **Record**, macOS asks
   two questions. Allow both:
   - **"Habibi" would like to access the microphone**, for your own voice (**You**).
   - **"Habibi" would like to record this computer's audio**, for the other people in the
     call (**Others**).

   The exact wording differs a little between macOS versions. If you clicked **Don't Allow**
   by mistake, Habibi shows a banner with an **Open System Settings** button. You can also
   go to System Settings → Privacy & Security → **Microphone**, or **Screen & System Audio
   Recording** (on macOS 15 and later, under *System Audio Recording Only*), and switch
   **Habibi** on.

**If you can't find Open Anyway:** it appears only for about an hour after macOS blocked the
app. Open Habibi again (step 4), then go straight to System Settings.

**Advanced alternative.** If you've checked the SHA-256 and trust the download, you can
remove the "downloaded from the internet" flag in Terminal instead of steps 4 and 5:
`xattr -dr com.apple.quarantine /Applications/Habibi.app`. This skips macOS's check for this
one app, so only do it for a file you've verified.

**Uninstalling:** drag Habibi from Applications to the Bin. To also remove the downloaded
models and settings, delete `~/Library/Application Support/io.github.moabbas7.habibi`. Your
meetings in `~/Documents/Habibi` stay until you delete them.

## Building from source

Habibi is a Tauri 2 app: a Rust core with a Svelte web UI. The build needs Rust, Node 24,
cmake and the Xcode Command Line Tools. [docs/development.md](docs/development.md) covers
everything: building and running, the tests, where the app keeps data, the release build,
and the manual checks.

## Contributing and helping the research

Contributions are welcome. See [CONTRIBUTING.md](CONTRIBUTING.md). Some especially useful
ways to help:

- **Tell us how well your language works.** Open an issue with what you tried and what went
  wrong. A native speaker's judgement is worth a lot here. Please don't attach private
  meeting audio.
- **Run the research on a bigger Mac.** Several promising models couldn't be measured on an
  8 GB Mac. If you have a Mac with 16 GB or more, [research/README.md](research/README.md)
  explains the setup, and [`research/rerun_session.sh`](research/rerun_session.sh) re-runs
  exactly the jobs that still need measuring.
- **Security issues:** please report them privately, as described in
  [SECURITY.md](SECURITY.md).

## Credits

Habibi stands on the work of many people. Settings → Credits in the app lists the same
credits, with the licence texts.

**Speech and notes models** (downloaded on request, never bundled):

| Model | Licence | Credit |
|---|---|---|
| [Parakeet TDT 0.6B v2](https://huggingface.co/nvidia/parakeet-tdt-0.6b-v2) | CC-BY-4.0 | NVIDIA. Converted to ONNX by the sherpa-onnx project. |
| [IndicConformer](https://huggingface.co/ai4bharat/indic-conformer-600m-multilingual) | MIT | AI4Bharat. [Converted for sherpa-onnx](https://huggingface.co/parismitaglobalsolutions/indicconformer-sherpa-onnx) by Parismita Global Solutions (Apache-2.0). |
| [Whisper large-v3-turbo](https://huggingface.co/openai/whisper-large-v3-turbo) and [Whisper base](https://huggingface.co/openai/whisper-base) | MIT | OpenAI. [Converted to ggml](https://huggingface.co/ggerganov/whisper.cpp) by the whisper.cpp project (MIT). |
| [Whisper large-v3-turbo Arabic-dialectal v2](https://huggingface.co/oddadmix/whisper-large-v3-turbo-arabic-dialectal-v2) | Apache-2.0 | oddadmix, fine-tuned from OpenAI Whisper. The licence of its training data isn't stated. [Converted to ggml](https://huggingface.co/JoaoZaokk/whisper-large-v3-turbo-arabic-dialectal-v2-ggml) by JoaoZaokk (Apache-2.0). |
| [Silero VAD](https://github.com/snakers4/silero-vad) | MIT | Silero team. |
| [Qwen3.5-2B](https://huggingface.co/Qwen/Qwen3.5-2B) and [Qwen3.5-4B](https://huggingface.co/Qwen/Qwen3.5-4B) | Apache-2.0 | Qwen team, Alibaba Cloud. GGUF conversions by [Unsloth](https://huggingface.co/unsloth/Qwen3.5-2B-GGUF) (Apache-2.0). |

**Libraries:**

| Library | Licence | Used for |
|---|---|---|
| [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx), with [ONNX Runtime](https://github.com/microsoft/onnxruntime) | Apache-2.0; MIT | Running Parakeet, IndicConformer and Silero VAD |
| [whisper.cpp](https://github.com/ggml-org/whisper.cpp) via [whisper-rs](https://codeberg.org/tazz4843/whisper-rs) | MIT; Unlicense | Running the Whisper models |
| [llama.cpp](https://github.com/ggml-org/llama.cpp) via [llama-cpp-2](https://github.com/utilityai/llama-cpp-rs) | MIT; MIT or Apache-2.0 | Running the notes models |
| [Tauri](https://tauri.app) | MIT or Apache-2.0 | The app shell |
| [Svelte](https://svelte.dev) and [Vite](https://vite.dev) | MIT | The interface |
| [cpal](https://github.com/RustAudio/cpal) | Apache-2.0 | The microphone |
| [cidre](https://github.com/yury/cidre) | MIT | System audio (Core Audio), AVFoundation, the clipboard |
| [libopus](https://opus-codec.org) via [opus](https://github.com/SpaceManiac/opus-rs) and [opusic-sys](https://github.com/DoumanAsh/opusic-sys); [ogg](https://github.com/RustAudio/ogg) | BSD-3-Clause; MIT or Apache-2.0 | Reading WhatsApp voice notes |
| [hound](https://github.com/ruuda/hound) | Apache-2.0 | WAV files |
| [reqwest](https://github.com/seanmonstar/reqwest) and [Tokio](https://tokio.rs) | MIT or Apache-2.0; MIT | Model downloads and cloud notes |
| [security-framework](https://github.com/kornelski/rust-security-framework) | MIT or Apache-2.0 | The Keychain |
| [Noto Sans](https://fonts.google.com/noto) fonts, via [Fontsource](https://fontsource.org) | SIL Open Font License 1.1 | Every script, bundled so nothing is fetched online |
| [dmgbuild](https://github.com/dmgbuild/dmgbuild) | MIT | Building the .dmg (not shipped in the app) |

Plus many smaller Rust and npm packages, listed in `Cargo.lock` and `app/package-lock.json`.

**Test data:** the clips in the test suite come from
[LibriSpeech](https://www.openslr.org/12) and [FLEURS](https://huggingface.co/datasets/google/fleurs)
(both CC-BY-4.0). The research also used IndicVoices, MUCS 2021, Casablanca and lahgtna for
evaluation only; see [docs/research.md](docs/research.md).

## Licence

Habibi's own code is under the [MIT licence](LICENSE). The models you download have their
own licences, listed above and in the app.
