<script lang="ts">
  import { api, type AppInfo, type Packs as PacksData, type Progress } from "./api";
  import Packs from "./Packs.svelte";
  import apache from "../licences/Apache-2.0.txt?raw";
  import mit from "../licences/MIT.txt?raw";
  import ccby from "../licences/CC-BY-4.0.txt?raw";

  let {
    info,
    packs,
    progress,
    outputScript,
    download,
    cancel,
    remove,
    close,
  }: {
    info: AppInfo | null;
    packs: PacksData | null;
    progress: Progress | null;
    outputScript: string;
    download: (ids: string[]) => void;
    cancel: () => void;
    remove: (id: string) => void;
    close: () => void;
  } = $props();

  // Copyright lines for the MIT-licensed models and libraries.
  const mitHolders = [
    "Whisper: Copyright (c) 2022 OpenAI",
    "whisper.cpp and ggml: Copyright (c) 2023-2024 The ggml authors",
    "Silero VAD: Copyright (c) 2020-present Silero Team",
    "IndicConformer: AI4Bharat (MIT, as stated on its model card)",
    "ONNX Runtime: Copyright (c) Microsoft Corporation",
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
      <p>Everything stays on this Mac. Nothing is uploaded.</p>
      <dl>
        <dt>Meetings</dt>
        <dd dir="ltr">{info.meetings_dir} <button class="btn quiet" onclick={() => api.openFolder()}>Open</button></dd>
        <dt>Speech models</dt>
        <dd dir="ltr">{info.models_dir}</dd>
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
        <li><strong>Speech runtimes.</strong> sherpa-onnx (Apache-2.0), ONNX Runtime (MIT), whisper.cpp and ggml (MIT).</li>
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
        <p class="meta">sherpa-onnx; the IndicConformer conversion (Parismita Global Solutions); the Arabic-dialect Whisper and its conversion (oddadmix, JoaoZaokk).</p>
        <pre>{apache}</pre>
        <h3>CC BY 4.0</h3>
        <p class="meta">NVIDIA Parakeet TDT 0.6B v2.</p>
        <pre>{ccby}</pre>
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
