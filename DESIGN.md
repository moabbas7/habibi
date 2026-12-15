# Habibi design

## 1. Theme

Habibi is a quiet tool that sits beside a meeting. It is warm, legible and calm, never busy:
- **Paper and ink.** A cream canvas, a deep green identity and one amber accent.
- **The transcript is the product.** It gets the most room, the best typography and the fewest borders.
- **Bilingual from day one.** Every layout works the same in right-to-left (Arabic, Urdu) and left-to-right, and every text node can hold mixed scripts.

## 2. Colour roles

| Token | Light | Dark | Role |
|---|---|---|---|
| `--canvas` | `#F7F3EC` | `#14201D` | Window background |
| `--surface` | `#FFFDF9` | `#1B2A26` | Sidebar, cards, transcript sheet |
| `--hairline` | `#E6DFD3` | `#2C3D38` | Dividers, input borders |
| `--ink` | `#1E2623` | `#ECE7DE` | Body text |
| `--ink-muted` | `#5E6A65` | `#A3AFA9` | Timestamps, meta, captions |
| `--brand` | `#1F4E46` | `#7FB8AC` | Identity, primary buttons, focus rings, the "You" label |
| `--on-brand` | `#FFFFFF` | `#0E1916` | Text on brand fills |
| `--accent` | `#B86A1F` | `#E0A25E` | The "Others" label, progress fill |
| `--record` | `#C2412D` | `#F07A64` | Record dot and Stop button only |
| `--warn-bg` / `--warn-ink` | `#FBF0DC` / `#6B4310` | `#3A2C14` / `#F3D7A6` | Warning banners |
| `--error-bg` / `--error-ink` | `#FBE4E0` / `#7A2215` | `#3B1D18` / `#F5B8AC` | Error banners |
| `--info-bg` / `--info-ink` | `#E5EFEC` / `#1F4E46` | `#1E332E` / `#BFDCD5` | Info banners |

Every text and background pair is at least 4.5:1 contrast. Red is reserved for recording.

## 3. Typography

- **Family stack:** `"Noto Sans Variable", "Noto Sans Arabic Variable", "Noto Sans Devanagari Variable", "Noto Sans Bengali Variable", "Noto Sans Gurmukhi Variable", "Noto Sans Gujarati Variable", "Noto Sans Oriya Variable", "Noto Sans Tamil Variable", "Noto Sans Telugu Variable", "Noto Sans Kannada Variable", "Noto Sans Malayalam Variable", "Noto Sans Ol Chiki Variable", "Noto Sans Meetei Mayek Variable", system-ui, sans-serif`.
  - All the fonts are bundled, so nothing is fetched from the internet.
  - `unicode-range` means a script's font loads only when that script appears.
- **Sizes:** title 20/600; section 15/600; body 15/400 with line-height 1.6; transcript 16/400 with line-height 1.7; meta 12.5/500 with tabular numbers.
- **Scripts:** never set `letter-spacing` on text that may be Arabic or Indic. It breaks joining and conjuncts.
- **Line height:** Arabic and Indic scripts need the generous 1.6–1.7. Never go below 1.45.

## 4. Components

- **Record button:**
  - A pill, 44 px tall: a brand fill with a white dot and the label "Record".
  - While recording it becomes a `--record` fill with a square icon and "Stop", next to a tabular `mm:ss` timer.
  - It shows a spinner label ("Loading model…", "Saving…") while busy.
- **Transcript line:** a speaker chip ("You" in brand, "Others" in accent, "Speaker" in muted for imported audio, all 12.5/600), a `hh:mm:ss` timestamp in muted, and the text with `dir="auto"`. Interim lines use `--ink-muted` text in italics. Lines are separated by space, not borders.
- **Meeting list item:**
  - Two lines: the title (14/500) and "date · duration · size on disk" (12.5 muted). An imported meeting adds a brand-coloured "Imported" tag.
  - The selected item gets a `--canvas` background and a 3 px brand bar on the inline-start edge.
- **Banner:**
  - A full-width tinted block with a 12 px radius, an icon-free message and an optional action button (for example "Open System Settings").
  - It can be dismissed.
- **Progress bar:** 6 px tall, rounded, with an accent fill on a hairline track and "312 of 661 MB" beside it.
- **Language picker:** a native select (36 px, 10 px radius, hairline border) beside Record, grouped English / Indian languages / Arabic, each option as "English name · native name". Languages not downloaded stay listed but disabled. While recording it becomes "Change language…".
- **Accuracy note:** an info-tinted block under the banners, one sentence, not dismissible; shown only for a language marked "improving" or "not measured".
- **Pack card:** a surface card per language pack with a hairline border and a 14 px radius. Each model gets a row: its label, its size (or "Downloaded"), and a muted licence-and-credit line beneath. One primary Download button shows the total size; packs whose parts are picked one by one use checkboxes.
- **Transcript text in a right-to-left meeting:** a line holding Arabic script is set `dir="rtl"`, even if it begins with a Latin word, and carries the meeting's `lang`; the speaker label and time stay in the interface direction.
- **Import card:** a surface card in the main pane (hairline border, 14 px radius, up to 640 px wide): the file name (15/600), its length, the same grouped language picker, the accuracy note and a primary **Transcribe**. While importing it shows the progress bar with "1:23 of 4:10 transcribed" and a secondary **Cancel**.
- **Drop overlay:** while a file is dragged over the window, a 2 px dashed brand outline inset 12 px with "Drop to import" in the centre over a lightly veiled canvas. Never shown while recording.
- **Let people know:** a secondary button beside the timer while recording. It opens a surface panel under the banners with English · العربية · हिन्दी tabs (the chosen one outlined in brand), the message in a canvas block (`dir="auto"`, `lang` set) and a primary **Copy** that confirms with "Copied". When a recording starts, an info-tinted reminder offers **Copy message**, **Other languages…** and **Dismiss**. Nothing is ever copied without a press.
- **Consent card reminder:** in the cloud consent card, a warning-tinted line when the user told the meeting nothing would be uploaded.
- **Buttons:**
  - primary (brand fill)
  - secondary (surface fill with a hairline border)
  - quiet (text only, brand colour)
  - All have a 10 px radius, a 36 px height and a 2 px brand focus ring with a 2 px offset.

- **App icon:** on Apple's 1024 px grid, an 824 px rounded square (185 px radius) with a soft shadow in the 100 px margin. A saffron-to-terracotta gradient (#F7B24A → #E0602C), a cream (#FFF7EC) speech bubble with its tail at the lower left, and inside it Devanagari ब and Arabic ب in brand green (#1F4E46), the Arabic dot in the record red. Source: `app/src-tauri/icons/icon.svg`.

## 5. Layout

- **Two panes.** A sidebar of past meetings (280 px) on the inline-start side, and the main pane.
- **Main pane:** a header (title, record controls, a settings icon button), the banner stack, then the transcript sheet, which scrolls.
- **Spacing:** a 4 px base, using 8, 12, 16, 24 and 32.
- **Physical directions:** use only logical CSS properties (`margin-inline-start`, `padding-inline`, `inset-inline-start`, `border-inline-start`). A `left` or `right` value is a bug.
- **Settings** replaces the main pane. It is not a modal.

## 6. Elevation

- Flat by default: hairline borders separate surfaces.
- There is one shadow, `0 1px 2px rgb(0 0 0 / 0.06)`, and only the transcript sheet uses it.
- No gradients and no glass.

## 7. Do's and don'ts

**Do**
- Do give the transcript the most space and the calmest styling.
- Do use `dir="auto"` on every element that shows user or model text.
- Do write the copy in plain, specific English. A message says what happened and what to do next.
- Do keep red for recording only.

**Don't**
- Don't load fonts or anything else from a CDN.
- Don't use `left` or `right` in CSS, or icons that point a fixed direction without mirroring them in RTL.
- Don't use letter-spacing, all-caps or condensed type on text that may be Arabic or Indic.
- Don't add a third accent colour.

## 8. Responsive

- The window has a 720 px minimum width.
- Below 860 px the sidebar narrows to 220 px.
- The transcript text has a 72-character maximum measure for reading; the sheet itself fills the width.

## 9. Agent prompt guide

- Build with the tokens above, as CSS custom properties on `:root`, and switch them with `@media (prefers-color-scheme: dark)`.
- The root element carries `lang` and `dir` from the app's locale setting. To test RTL, set `document.documentElement.dir = "rtl"`; the layout must mirror with no other change.
- New components follow the Components rules: hairlines over shadows, a 10 px control radius and the brand focus ring.
