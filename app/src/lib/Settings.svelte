<script lang="ts">
  import { api, type AppInfo } from "./api";

  let { info, close }: { info: AppInfo | null; close: () => void } = $props();
</script>

<div class="page">
  <header>
    <h1>Settings</h1>
    <button class="btn" onclick={close}>Done</button>
  </header>

  <section>
    <p class="muted">Nothing to set yet. Languages, models and notes options will appear here.</p>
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
      <ul>
        {#each info.credits as c (c.name)}
          <li><strong>{c.name}.</strong> {c.credit}</li>
        {/each}
        <li><strong>Speech runtime.</strong> sherpa-onnx (Apache-2.0) and ONNX Runtime (MIT).</li>
        <li><strong>Fonts.</strong> Noto Sans families, SIL Open Font License 1.1.</li>
      </ul>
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
    gap: 24px;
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
  section {
    max-inline-size: 72ch;
  }
  .muted {
    color: var(--ink-muted);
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
    gap: 6px;
  }
</style>
