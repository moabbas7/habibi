<script lang="ts">
  import { accuracyNote, formatSeconds, type FileInfo, type ImportProgress, type Language, type Languages } from "./api";

  type Group = { label: string; items: Language[] };

  let {
    file,
    langs,
    groups,
    language,
    pick,
    running,
    progress,
    start,
    cancel,
    close,
  }: {
    file: FileInfo;
    langs: Languages | null;
    groups: Group[];
    language: string;
    pick: (id: string) => void;
    running: boolean;
    progress: ImportProgress | null;
    start: () => void;
    cancel: () => void;
    close: () => void;
  } = $props();

  const chosen = $derived(langs?.languages.find((l) => l.id === language));
  const note = $derived(chosen ? accuracyNote(chosen.accuracy) : null);
  const usable = $derived(
    language === "auto" ? !!langs?.detect_available : !!chosen?.installed,
  );
  const total = $derived(progress?.total_s ?? file.duration_s);
  const fraction = $derived(progress && total ? Math.min(1, progress.done_s / total) : 0);
</script>

<section class="card" aria-label="Import an audio file">
  <h2 dir="auto">{file.file_name}</h2>
  <p class="meta">
    {file.duration_s != null ? formatSeconds(file.duration_s) : "Length unknown"} · transcribed on this Mac as a new meeting
  </p>

  {#if running}
    <div class="progress" role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-valuenow={Math.round(fraction * 100)}>
      <div class="fill" style:inline-size="{fraction * 100}%"></div>
    </div>
    <div class="row">
      <span class="meta" role="status">
        {#if progress}
          {formatSeconds(progress.done_s)}{total ? ` of ${formatSeconds(total)}` : ""} transcribed
        {:else}
          Loading the speech model…
        {/if}
      </span>
      <button class="btn" onclick={cancel}>Cancel</button>
    </div>
  {:else}
    <label class="field">
      Language spoken in the file
      <select value={language} onchange={(e) => pick(e.currentTarget.value)}>
        {#if langs?.detect_available}
          <option value="auto">Detect automatically (English, Arabic or Hindi)</option>
        {/if}
        {#each groups as g (g.label)}
          <optgroup label={g.label}>
            {#each g.items as l (l.id)}
              <option value={l.id} disabled={!l.installed}>
                {l.name} · {l.native_name}{l.installed ? "" : " (not downloaded)"}
              </option>
            {/each}
          </optgroup>
        {/each}
      </select>
    </label>
    {#if note}
      <p class="note" role="note">{note}</p>
    {/if}
    <div class="row">
      <button class="btn primary" onclick={start} disabled={!usable}>Transcribe</button>
      <button class="btn" onclick={close}>Cancel</button>
    </div>
  {/if}
</section>

<style>
  .card {
    margin: 0 24px 24px;
    padding: 20px 24px;
    background: var(--surface);
    border: 1px solid var(--hairline);
    border-radius: 14px;
    display: grid;
    gap: 12px;
    max-inline-size: 640px;
  }
  h2 {
    font-size: 15px;
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  .field {
    display: grid;
    gap: 4px;
    max-inline-size: 48ch;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 8px;
    justify-content: space-between;
  }
  .row:has(.primary) {
    justify-content: flex-start;
  }
  .progress {
    block-size: 6px;
    border-radius: 3px;
    background: var(--hairline);
    overflow: hidden;
  }
  .fill {
    block-size: 100%;
    background: var(--accent);
  }
  .note {
    padding: 8px 12px;
    border-radius: 10px;
    background: var(--info-bg);
    color: var(--info-ink);
    font-size: 13.5px;
  }
</style>
