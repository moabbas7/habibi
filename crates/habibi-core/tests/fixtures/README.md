# Test clips

Short clips used by the model tests. Every one is from a corpus whose licence allows
redistribution, and each is credited here. No IndicVoices, Casablanca, lahgtna or MUCS
audio is committed (their licences don't allow it, or don't say).

All are 16 kHz mono, 16-bit PCM WAV, copied from the Phase 0 research set
(`research/data`, made by `research/fetch_data.py`).

| File | Length | Used by | Reference text |
|---|---|---|---|
| `en-libri_000.wav` | 3.5 s | `transcribe.rs`, `language_id.rs` | CONCORD RETURNED TO ITS PLACE AMIDST THE TENTS |
| `en-libri_002.wav` | 5.0 s | `transcribe.rs` | CONGRATULATIONS WERE POURED IN UPON THE PRINCESS EVERYWHERE DURING HER JOURNEY |
| `hi-fleurs_019.wav` | 5.5 s | `indian.rs`, `language_id.rs`, `arabic.rs` (Hinglish path) | मध्यपूर्व की गर्म जलवायु में घर उतना ज़रूरी नहीं था |
| `ar-fleurs_019.wav` | 5.0 s | `arabic.rs`, `language_id.rs` | يجمع الإنترنت بين عناصر كلٍّ من التواصل الجماهيري والشخصي |

Files for the import tests (`crates/habibi-audio/tests/import_formats.rs`). macOS can't
write MP3, and writing a video track takes more code than a test should, so these few are
committed. All were made from `en-libri_000.wav` with ffmpeg 9.0.2:

| File | Size | What it is |
|---|---|---|
| `en-libri_000.mp3` | 14.6 KB | MP3, 32 kbps, 16 kHz mono |
| `en-libri_000-video.mov` | 13.6 KB | QuickTime: a 16×16 black H.264 video at 2 fps, and the clip as AAC (24 kbps) |
| `en-libri_000-video.mp4` | 13.6 KB | the same as an MP4, with `+faststart` |
| `no-audio.mp4` | 1.6 KB | the black video alone, with no sound |

The .wav, .m4a, audio-only .mp4, .opus and .ogg files are generated from the WAV clips
while the tests run, and are never committed.

## Sources and licences

**LibriSpeech** (`en-libri_*`): LibriSpeech ASR corpus, test-clean subset (Panayotov, Chen,
Povey and Khudanpur, 2015), https://www.openslr.org/12, licensed under
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Retrieved through the Hugging Face
dataset `openslr/librispeech_asr`. The WAV clips are unmodified. Changes in the
import fixtures above: `en-libri_000` re-encoded as MP3, and as AAC alongside a black video
track.

**FLEURS** (`hi-fleurs_019`, `ar-fleurs_019`): Google FLEURS, test split, configurations
`hi_in` (Hindi) and `ar_eg` (Arabic, read Modern Standard Arabic by Egyptian speakers).
Conneau, Ma, Khanuja, Zhang, Axelrod, Dalmia, Riesa, Rivera and Bapna, "FLEURS: Few-shot
Learning Evaluation of Universal Representations of Speech", 2022,
https://huggingface.co/datasets/google/fleurs, licensed under
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Changes: decoded and written as
16 kHz mono 16-bit WAV with ffmpeg (FLEURS audio is already 16 kHz); the audio is otherwise
unmodified. The reference texts are FLEURS's own transcriptions.
