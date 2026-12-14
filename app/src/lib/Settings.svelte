<script lang="ts">
  import {
    api,
    errorText,
    type AppInfo,
    type AudioStorage,
    type ConsentLanguage,
    type ConsentSettings,
    type GeneralSettings,
    type NotesSettings,
    type NotesSettingsView,
    type Packs as PacksData,
    type Progress,
    type Provider,
  } from "./api";
  import Packs from "./Packs.svelte";
  import apache from "../licences/Apache-2.0.txt?raw";
  import mit from "../licences/MIT.txt?raw";
  import ccby from "../licences/CC-BY-4.0.txt?raw";
  import bsd from "../licences/BSD-3-Clause.txt?raw";

  let {
    info,
    packs,
    progress,
    outputScript,
    notes,
    setNotes,
    general,
    setGeneral,
    download,
    cancel,
    remove,
    close,
  }: {
    info: AppInfo | null;
    packs: PacksData | null;
    progress: Progress | null;
    outputScript: string;
    notes: NotesSettingsView | null;
    setNotes: (v: NotesSettingsView) => void;
    general: GeneralSettings | null;
    setGeneral: (v: GeneralSettings) => void;
    download: (ids: string[]) => void;
    cancel: () => void;
    remove: (id: string) => void;
    close: () => void;
  } = $props();

  let notesError = $state<string | null>(null);
  let generalError = $state<string | null>(null);
  /** The consent message being edited, per language. */
  let editLang = $state<ConsentLanguage>("en");
  let draft = $state("");
  let saved = $state(false);
  const defaultText = $derived(general?.defaults.find((d) => d.language === editLang)?.text ?? "");
  $effect(() => {
    // Show the saved wording (or the default) when the language changes.
    const g = general;
    const l = editLang;
    draft = g?.consent.custom[l] ?? g?.defaults.find((d) => d.language === l)?.text ?? "";
  });

  async function saveGeneral(consent: ConsentSettings, audioStorage: AudioStorage) {
    generalError = null;
    try {
      setGeneral(await api.setGeneralSettings(consent, audioStorage));
    } catch (e) {
      generalError = errorText(e);
    }
  }

  async function saveWording() {
    if (!general) return;
    const custom = { ...general.consent.custom };
    if (draft.trim() === defaultText.trim()) delete custom[editLang];
    else custom[editLang] = draft;
    await saveGeneral({ ...general.consent, custom }, general.audio_storage);
    saved = !generalError;
  }

  async function resetWording() {
    if (!general) return;
    const custom = { ...general.consent.custom };
    delete custom[editLang];
    await saveGeneral({ ...general.consent, custom }, general.audio_storage);
    saved = false;
  }
  let key = $state("");
  // Editable cloud fields, saved with "Save service".
  let provider = $state<Provider>("anthropic");
  let baseUrl = $state("");
  let model = $state("");
  $effect(() => {
    const c = notes?.settings.cloud;
    if (c) {
      provider = c.provider;
      baseUrl = c.base_url;
      model = c.model;
    }
  });

  async function save(change: Partial<NotesSettings>) {
    if (!notes) return;
    notesError = null;
    try {
      setNotes(await api.setNotesSettings({ ...notes.settings, ...change }));
    } catch (e) {
      notesError = errorText(e);
    }
  }

  function pickProvider(p: Provider) {
    provider = p;
    baseUrl = p === "anthropic" ? notes!.anthropic_default.base_url : notes!.openai_default_base;
    model = p === "anthropic" ? notes!.anthropic_default.model : "";
  }

  async function setCloud(on: boolean) {
    if (!notes) return;
    notesError = null;
    try {
      if (on) {
        setNotes(await api.setNotesSettings({ ...notes.settings, cloud: notes.anthropic_default }));
      } else {
        // The key is removed with the service, so nothing is left behind.
        await api.removeCloudKey();
        setNotes(await api.setNotesSettings({ ...notes.settings, cloud: null }));
      }
    } catch (e) {
      notesError = errorText(e);
    }
  }

  async function saveService() {
    await save({ cloud: { provider, base_url: baseUrl.trim(), model: model.trim() } });
  }

  async function saveKey() {
    notesError = null;
    try {
      setNotes(await api.setCloudKey(key));
      key = "";
    } catch (e) {
      notesError = errorText(e);
    }
  }

  async function removeKey() {
    notesError = null;
    try {
      setNotes(await api.removeCloudKey());
    } catch (e) {
      notesError = errorText(e);
    }
  }

  const serviceChanged = $derived(
    !!notes?.settings.cloud &&
      (notes.settings.cloud.provider !== provider ||
        notes.settings.cloud.base_url !== baseUrl.trim() ||
        notes.settings.cloud.model !== model.trim()),
  );

  // Copyright lines for the MIT-licensed models and libraries.
  const mitHolders = [
    "Whisper: Copyright (c) 2022 OpenAI",
    "whisper.cpp and ggml: Copyright (c) 2023-2024 The ggml authors",
    "Silero VAD: Copyright (c) 2020-present Silero Team",
    "IndicConformer: AI4Bharat (MIT, as stated on its model card)",
    "ONNX Runtime: Copyright (c) Microsoft Corporation",
    "llama.cpp: Copyright (c) 2023-2024 The ggml authors",
  ];
</script>

<div class="page">
  <header>
    <h1>Settings</h1>
    <button class="btn" onclick={close}>Done</button>
  </header>

  <section>
    <h2>Language packs</h2>
    <p class="muted">
      Download the languages you need. Each one shows its size, licence and credit before you download.
      Only one speech model is loaded at a time, so having many downloaded costs disk space, not memory.
    </p>
    {#if packs}
      <Packs {packs} {progress} {download} {cancel} {remove} />
    {/if}
  </section>

  {#if notes}
    <section>
      <h2>Meeting notes</h2>
      <p class="muted">
        A summary, decisions and action items, written after a recording stops. Every item cites the transcript lines it
        comes from, and names, dates, numbers and amounts not found in those lines are removed or marked ⚠.
      </p>
      <fieldset>
        <legend>Notes language</legend>
        <label>
          <input type="radio" name="notes-lang" checked={notes.settings.language === "english"} onchange={() => save({ language: "english" })} />
          English
        </label>
        <label>
          <input type="radio" name="notes-lang" checked={notes.settings.language === "meeting"} onchange={() => save({ language: "meeting" })} />
          The meeting's own language
        </label>
      </fieldset>
      {#if notes.models.some((m) => m.installed)}
        <label class="field">
          Notes model on this Mac
          <select value={notes.settings.local_model} onchange={(e) => save({ local_model: e.currentTarget.value })}>
            {#each notes.models.filter((m) => m.installed) as m (m.id)}
              <option value={m.id}>{m.name}</option>
            {/each}
          </select>
        </label>
        <label class="check">
          <input
            type="checkbox"
            checked={notes.settings.auto_after_recording}
            onchange={(e) => save({ auto_after_recording: e.currentTarget.checked })}
          />
          Write notes on this Mac when a recording stops
        </label>
      {:else}
        <p class="meta">No notes model is downloaded yet: choose one under Language packs → Meeting notes.</p>
      {/if}

      <h3>Cloud notes (off by default)</h3>
      <p class="muted">
        Optional: write notes with a service you have your own API key for. Nothing is sent until you have seen exactly
        what will be sent, and where, and said yes. Without a key everything stays on this Mac.
      </p>
      <label class="check">
        <input type="checkbox" checked={!!notes.settings.cloud} onchange={(e) => setCloud(e.currentTarget.checked)} />
        Use a cloud service with my own key
      </label>
      {#if notes.settings.cloud}
        <p class="meta">Cloud notes use your own account with the service and may cost money.</p>
        <label class="field">
          Service
          <select value={provider} onchange={(e) => pickProvider(e.currentTarget.value as Provider)}>
            <option value="anthropic">Anthropic</option>
            <option value="openai">OpenAI-compatible</option>
          </select>
        </label>
        <label class="field">
          Address
          <input dir="ltr" type="url" bind:value={baseUrl} spellcheck="false" autocomplete="off" />
        </label>
        <label class="field">
          Model
          <input dir="ltr" bind:value={model} spellcheck="false" autocomplete="off" placeholder="Model name" />
        </label>
        {#if serviceChanged}
          <div><button class="btn" onclick={saveService}>Save service</button></div>
        {/if}
        {#if notes.has_key}
          <p>
            A key is saved in your macOS Keychain.
            <button class="btn quiet" onclick={removeKey}>Remove key</button>
          </p>
        {:else}
          <form class="row" onsubmit={(e) => { e.preventDefault(); saveKey(); }}>
            <label class="field grow">
              API key
              <input type="password" dir="ltr" bind:value={key} autocomplete="off" spellcheck="false" />
            </label>
            <button class="btn primary" type="submit" disabled={!key.trim() || serviceChanged}>Save key</button>
          </form>
          <p class="meta">Kept in your macOS Keychain, never in a file.</p>
        {/if}
        {#if notes.settings.cloud_trusted.length > 0}
          <p class="meta">Sent without asking each time:</p>
          <ul class="trusted">
            {#each notes.settings.cloud_trusted as t (t)}
              <li>
                <span dir="ltr">{t}</span>
                <button
                  class="btn quiet"
                  onclick={() => save({ cloud_trusted: notes!.settings.cloud_trusted.filter((x) => x !== t) })}
                >
                  Ask again
                </button>
              </li>
            {/each}
          </ul>
        {/if}
      {/if}
      {#if notesError}
        <p class="error" role="alert">{notesError}</p>
      {/if}
    </section>
  {/if}

  {#if general}
    <section>
      <h2>Let people know</h2>
      <p class="muted">
        A short message you can paste in the meeting chat to say you are transcribing. It is copied only when you press
        Copy, and Habibi never sends it anywhere.
      </p>
      <label class="check">
        <input
          type="checkbox"
          checked={general.consent.remind_on_start}
          onchange={(e) =>
            saveGeneral({ ...general!.consent, remind_on_start: e.currentTarget.checked }, general!.audio_storage)}
        />
        Remind me when a recording starts
      </label>
      <label class="field">
        Offer it first in
        <select
          value={general.consent.language}
          onchange={(e) =>
            saveGeneral(
              { ...general!.consent, language: e.currentTarget.value as ConsentLanguage },
              general!.audio_storage,
            )}
        >
          {#each general.defaults as d (d.language)}
            <option value={d.language}>{d.name}</option>
          {/each}
        </select>
      </label>
      <fieldset>
        <legend>Your own wording</legend>
        <div class="row">
          {#each general.defaults as d (d.language)}
            <label class="tab">
              <input type="radio" name="consent-edit" checked={editLang === d.language} onchange={() => { editLang = d.language; saved = false; }} />
              {d.name}{general.consent.custom[d.language] ? " (yours)" : ""}
            </label>
          {/each}
        </div>
        <textarea dir="auto" lang={editLang} rows="3" bind:value={draft} oninput={() => (saved = false)}></textarea>
        <div class="row">
          <button class="btn" onclick={saveWording} disabled={!draft.trim()}>Save</button>
          <button class="btn quiet" onclick={resetWording} disabled={!general.consent.custom[editLang]}>Reset to default</button>
          {#if saved}<span class="meta" role="status">Saved</span>{/if}
        </div>
      </fieldset>
      {#if general.cloud_ready}
        <p class="meta">
          Cloud notes are set up, so the default messages don't say that nothing is uploaded: a meeting you send for cloud
          notes leaves this Mac.
        </p>
      {/if}
    </section>

    <section>
      <h2>Meeting audio</h2>
      <p class="muted">What to keep after a meeting ends. This applies to meetings that end from now on.</p>
      <fieldset>
        <legend class="visually-hidden">Meeting audio</legend>
        <label>
          <input type="radio" name="storage" checked={general.audio_storage === "compressed"} onchange={() => saveGeneral(general!.consent, "compressed")} />
          Keep compressed audio (about 30 MB for an hour of recording)
        </label>
        <label>
          <input type="radio" name="storage" checked={general.audio_storage === "wav"} onchange={() => saveGeneral(general!.consent, "wav")} />
          Keep the original WAV files (about 230 MB for an hour)
        </label>
        <label>
          <input type="radio" name="storage" checked={general.audio_storage === "delete"} onchange={() => saveGeneral(general!.consent, "delete")} />
          Delete the audio, keep only the transcript and notes
        </label>
      </fieldset>
      <p class="meta">
        Compressed audio is checked against the original before the WAV files are removed. If anything goes wrong, the
        WAV files are kept.
      </p>
      {#if generalError}
        <p class="error" role="alert">{generalError}</p>
      {/if}
    </section>
  {/if}

  <section>
    <h2>Transcript script</h2>
    <fieldset>
      <legend class="visually-hidden">How transcripts are written</legend>
      <label><input type="radio" name="script" value="native" checked={outputScript === "native"} /> Native script (Devanagari, Tamil, Arabic …)</label>
      <label class="off"><input type="radio" name="script" value="mixed" disabled /> Mixed: English words in Latin letters</label>
      <label class="off"><input type="radio" name="script" value="romanized" disabled /> Romanized (Latin letters only, Arabizi)</label>
    </fieldset>
    <p class="meta">
      Not available yet: no model tested so far writes mixed or romanized text reliably. This is where the choice will
      appear when one does.
    </p>
  </section>

  {#if info}
    <section>
      <h2>Where your data is</h2>
      <p>
        Everything stays on this Mac. Nothing is uploaded, except meetings you choose to send for cloud notes, after you
        have approved what is sent. Imported files are read where they are and never changed.
      </p>
      <dl>
        <dt>Meetings</dt>
        <dd dir="ltr">{info.meetings_dir} <button class="btn quiet" onclick={() => api.openFolder()}>Open</button></dd>
        <dt>Models</dt>
        <dd dir="ltr">{info.models_dir}</dd>
        <dt>Cloud key</dt>
        <dd>macOS Keychain (Keychain Access), as “io.github.moabbas7.habibi.cloud-notes”</dd>
      </dl>
    </section>

    <section>
      <h2>Credits</h2>
      <p class="muted">The models Habibi can download, with the licence of each original model and of each conversion.</p>
      <ul>
        {#each info.credits as c (c.name + c.credit)}
          <li>
            <strong>{c.name}</strong> ({c.licence}{c.conversion ? `; conversion: ${c.conversion.licence}` : ""}). {c.credit}
            <span class="meta src" dir="ltr">
              Source: {c.source_url}{#if c.conversion}<br />Converted files: {c.conversion.url} (commit {c.conversion.commit.slice(0, 8)}){/if}
            </span>
          </li>
        {/each}
        <li><strong>Runtimes.</strong> sherpa-onnx (Apache-2.0), ONNX Runtime (MIT), whisper.cpp, llama.cpp and ggml (MIT). Audio files are read and compressed with macOS's own AVFoundation and AudioToolbox.</li>
        <li><strong>Fonts.</strong> Noto Sans families, SIL Open Font License 1.1.</li>
      </ul>
      <details>
        <summary>Licence texts</summary>
        <h3>MIT License</h3>
        <ul class="holders">
          {#each mitHolders as h (h)}<li>{h}</li>{/each}
        </ul>
        <pre>{mit}</pre>
        <h3>Apache License 2.0</h3>
        <p class="meta">sherpa-onnx; the IndicConformer conversion (Parismita Global Solutions); the Arabic-dialect Whisper and its conversion (oddadmix, JoaoZaokk); Qwen3.5 (Qwen team, Alibaba Cloud) and its GGUF conversion (Unsloth).</p>
        <pre>{apache}</pre>
        <h3>CC BY 4.0</h3>
        <p class="meta">NVIDIA Parakeet TDT 0.6B v2.</p>
        <pre>{ccby}</pre>
        <h3>BSD 3-Clause License</h3>
        <p class="meta">Opus (libopus), which decodes WhatsApp voice notes, and the ogg crate, which reads their container.</p>
        <pre>{bsd}</pre>
      </details>
      <p class="meta">Habibi {info.version} · MIT licence</p>
    </section>
  {/if}
</div>

<style>
  .page {
    flex: 1;
    overflow-y: auto;
    padding: 20px 32px 32px;
    display: grid;
    align-content: start;
    gap: 28px;
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  h1 {
    font-size: 20px;
    font-weight: 600;
  }
  h2 {
    font-size: 15px;
    font-weight: 600;
    margin-block-end: 6px;
  }
  h3 {
    font-size: 14px;
    font-weight: 600;
    margin-block: 16px 6px;
  }
  section {
    max-inline-size: 80ch;
    display: grid;
    gap: 8px;
  }
  .muted {
    color: var(--ink-muted);
  }
  fieldset {
    border: 0;
    padding: 0;
    margin: 0;
    display: grid;
    gap: 6px;
  }
  fieldset label {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .off {
    color: var(--ink-muted);
  }
  legend {
    font-weight: 500;
    margin-block-end: 4px;
  }
  .field {
    display: grid;
    gap: 4px;
    max-inline-size: 48ch;
  }
  .field.grow {
    flex: 1;
  }
  .check {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .row {
    display: flex;
    gap: 8px;
    align-items: end;
    max-inline-size: 60ch;
  }
  textarea {
    font: inherit;
    line-height: 1.6;
    padding: 8px 10px;
    border: 1px solid var(--hairline);
    border-radius: var(--radius);
    background: var(--surface);
    color: var(--ink);
    max-inline-size: 60ch;
  }
  .tab {
    display: flex;
    gap: 6px;
    align-items: center;
  }
  .trusted {
    list-style: none;
    padding: 0;
  }
  .error {
    padding: 8px 12px;
    border-radius: 10px;
    background: var(--error-bg);
    color: var(--error-ink);
  }
  .visually-hidden {
    position: absolute;
    inline-size: 1px;
    block-size: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
  dl {
    display: grid;
    grid-template-columns: max-content 1fr;
    gap: 4px 16px;
    margin-block: 8px 0;
  }
  dt {
    color: var(--ink-muted);
  }
  dd {
    margin: 0;
    font-size: 13.5px;
    word-break: break-all;
  }
  ul {
    padding-inline-start: 18px;
    margin-block: 0 8px;
    display: grid;
    gap: 8px;
  }
  .src {
    display: block;
    word-break: break-all;
  }
  pre {
    white-space: pre-wrap;
    font-size: 12px;
    max-block-size: 240px;
    overflow-y: auto;
    padding: 12px;
    background: var(--canvas);
    border: 1px solid var(--hairline);
    border-radius: 10px;
  }
  summary {
    cursor: pointer;
    color: var(--brand);
    font-weight: 500;
  }
</style>
