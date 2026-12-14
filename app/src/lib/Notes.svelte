<script lang="ts">
  import { untrack } from "svelte";
  import {
    api,
    errorText,
    formatBytes,
    type NoteItem,
    type Notes,
    type NotesLanguage,
    type NotesSettingsView,
    type NotesStage,
    type Preview,
  } from "./api";

  let {
    meetingId,
    meetingLanguage,
    meetingLanguageName,
    notes,
    view,
    running,
    stage,
    error,
    recording,
    jump,
    openSettings,
  }: {
    meetingId: string;
    /** The meeting language id ("ar-eg", …). */
    meetingLanguage: string;
    meetingLanguageName: string;
    notes: Notes | null;
    view: NotesSettingsView | null;
    /** The meeting whose notes are being written, if any. */
    running: string | null;
    stage: NotesStage | null;
    /** The last failure for this meeting. */
    error: string | null;
    recording: boolean;
    jump: (lines: number[]) => void;
    openSettings: () => void;
  } = $props();

  const localModel = $derived(view?.models.find((m) => m.id === view.settings.local_model && m.installed) ?? null);
  const cloudReady = $derived(!!view?.settings.cloud && view.has_key);
  const cloudName = $derived(
    view?.settings.cloud?.provider === "anthropic" ? "Anthropic" : "your cloud service",
  );

  let engine = $state<"local" | "cloud">("local");
  let language = $state<NotesLanguage>("english");
  let preview = $state<Preview | null>(null);
  let dontAsk = $state(false);
  let busy = $state(false);
  let localError = $state<string | null>(null);

  // Defaults from Settings, whenever another meeting is shown.
  $effect(() => {
    void meetingId;
    untrack(() => {
      language = view?.settings.language ?? "english";
      engine = localModel || !cloudReady ? "local" : "cloud";
      preview = null;
      localError = null;
    });
  });
  // Keep the engine valid if Settings change what is available.
  $effect(() => {
    if (engine === "local" && !localModel && cloudReady) engine = "cloud";
    if (engine === "cloud" && !cloudReady) engine = "local";
  });

  const writingHere = $derived(running === meetingId);
  const writingElsewhere = $derived(running !== null && running !== meetingId);
  const canWrite = $derived(!recording && !running && !busy && (engine === "local" ? !!localModel : cloudReady));
  const arabic = $derived(meetingLanguage.startsWith("ar"));
  const englishMeeting = $derived(meetingLanguage === "en");

  function stageText(s: NotesStage | null): string {
    if (!s) return "Starting…";
    switch (s.stage) {
      case "unloading":
        return "Freeing the speech model…";
      case "loading":
        return "Starting the notes model…";
      case "writing":
        return s.parts > 1
          ? `Writing notes, part ${s.part} of ${s.parts}…`
          : s.tokens > 0
            ? `Writing notes (${s.tokens} tokens so far)…`
            : "Reading the transcript…";
      case "combining":
        return "Combining the parts…";
      case "checking":
        return "Checking names, dates and numbers against the transcript…";
    }
  }

  async function write() {
    localError = null;
    busy = true;
    try {
      if (engine === "local") {
        await api.generateNotes(meetingId, "local", language);
      } else {
        const p = await api.notesPreview(meetingId, language);
        // A meeting told "nothing is uploaded" always shows the card.
        if (view?.settings.cloud_trusted.includes(p.service_id) && !p.told_no_upload) {
          await api.generateNotes(meetingId, "cloud", language);
        } else {
          dontAsk = false;
          preview = p;
        }
      }
    } catch (e) {
      localError = errorText(e);
    }
    busy = false;
  }

  async function send() {
    if (!preview) return;
    const p = preview;
    busy = true;
    localError = null;
    try {
      await api.generateNotes(meetingId, "cloud", language, p.token, dontAsk);
      preview = null;
    } catch (e) {
      localError = errorText(e);
    }
    busy = false;
  }

  function generatedText(n: Notes): string {
    const when = new Date(n.meta.generated).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" });
    return n.meta.on_device
      ? `Written on this Mac by ${n.meta.engine}, ${when}`
      : `Written by ${n.meta.engine}, a cloud service, ${when}`;
  }

  const flagCount = $derived(
    notes
      ? notes.summary_flags.length +
          [...notes.decisions, ...notes.action_items].reduce((a, i) => a + i.flags.length, 0)
      : 0,
  );
</script>

{#snippet citations(item: NoteItem)}
  {#each item.times as t, j (j)}
    <button class="cite" onclick={() => jump([item.lines[j]])} title="Show this line in the transcript">{t}</button>
  {/each}
{/snippet}

{#snippet flags(list: string[])}
  {#each list as f (f)}
    <p class="flag" role="note">⚠ {f}</p>
  {/each}
{/snippet}

{#snippet items(list: NoteItem[], heading: string)}
  <h3>{heading}</h3>
  {#if list.length === 0}
    <p class="meta">None recorded.</p>
  {:else}
    <ul>
      {#each list as item, i (i)}
        <li>
          <p class="item">
            <span dir="auto" lang={notes?.meta.text_lang}>{item.text}</span>
            {#if item.owner}<span class="chip">Owner: <bdi lang={notes?.meta.text_lang}>{item.owner}</bdi></span>{/if}
            {#if item.due}<span class="chip">Due: <bdi lang={notes?.meta.text_lang}>{item.due}</bdi></span>{/if}
            {@render citations(item)}
          </p>
          {@render flags(item.flags)}
        </li>
      {/each}
    </ul>
  {/if}
{/snippet}

<section class="notes" aria-label="Meeting notes">
  <header>
    <h2>Notes</h2>
    {#if writingHere}
      <span class="meta" role="status">{stageText(stage)}</span>
      <button class="btn quiet" onclick={() => api.cancelNotes()}>Cancel</button>
    {/if}
  </header>

  {#if notes && !writingHere}
    <p class="meta">
      {generatedText(notes)}.
      {#if flagCount > 0}
        {flagCount === 1 ? "1 thing" : `${flagCount} things`} to check, marked ⚠.
      {:else}
        Names, dates and numbers were found in the transcript.
      {/if}
    </p>
    <p class="summary" dir="auto" lang={notes.meta.text_lang}>{notes.summary}</p>
    {@render flags(notes.summary_flags)}
    {@render items(notes.decisions, "Decisions")}
    {@render items(notes.action_items, "Action items")}
  {/if}

  {#if error && !writingHere}
    <p class="error" role="alert">{error}</p>
  {/if}
  {#if localError}
    <p class="error" role="alert">{localError}</p>
  {/if}

  {#if preview}
    <div class="consent" role="group" aria-label="Approve sending">
      <p><strong>Send this meeting to {preview.service_name}?</strong></p>
      <p class="meta">
        Address: <span dir="ltr">{preview.url}</span> · model <span dir="ltr">{preview.model}</span> ·
        {formatBytes(preview.bytes)}. This is exactly what will be sent (your API key goes with it, hidden). It uses your own
        account and may cost money.
      </p>
      {#if preview.told_no_upload}
        <p class="told" role="note">
          During this meeting you copied a message telling people that nothing would be uploaded. Sending it to
          {preview.service_name} uploads the transcript, so you may want to ask them first.
        </p>
      {/if}
      <pre dir="auto" aria-label="The text that will be sent">{preview.body}</pre>
      <label class="check">
        <input type="checkbox" bind:checked={dontAsk} />
        Don't ask again for {preview.service_name}
      </label>
      <div class="row">
        <button class="btn primary" onclick={send} disabled={busy}>Send</button>
        <button class="btn" onclick={() => (preview = null)} disabled={busy}>Cancel</button>
      </div>
    </div>
  {:else if !writingHere}
    {#if !localModel && !cloudReady}
      <p class="meta">
        To write a summary, decisions and action items, download a notes model.
        <button class="btn quiet" onclick={openSettings}>Open Settings</button>
      </p>
    {:else}
      <div class="row">
        <label>
          <span class="visually-hidden">Notes language</span>
          <select bind:value={language} aria-label="Notes language" disabled={busy}>
            <option value="english">In English</option>
            {#if !englishMeeting}
              <option value="meeting">In the meeting's language ({meetingLanguageName})</option>
            {/if}
          </select>
        </label>
        <label>
          <span class="visually-hidden">Where the notes are written</span>
          <select bind:value={engine} aria-label="Where the notes are written" disabled={busy}>
            {#if localModel}<option value="local">On this Mac ({localModel.name})</option>{/if}
            {#if cloudReady}<option value="cloud">With {cloudName} (your key)</option>{/if}
          </select>
        </label>
        <button class="btn {notes ? '' : 'primary'}" onclick={write} disabled={!canWrite}>
          {notes ? "Write again" : "Write notes"}
        </button>
      </div>
      {#if writingElsewhere}
        <p class="meta">Notes for another meeting are being written.</p>
      {:else if recording}
        <p class="meta">Notes can be written once the recording stops.</p>
      {/if}
      {#if notes}
        <p class="meta">Writing again replaces these notes in the meeting's file. If it fails, these are kept.</p>
      {/if}
    {/if}
  {/if}

  {#if arabic && engine === "local" && !preview}
    <p class="note" role="note">
      Notes from Arabic meetings written on this Mac may be unreliable: local models were found to invent names and
      dates. Check them against the transcript{#if cloudReady}, or write them with {cloudName}{:else}, or add your own
      cloud key in Settings{/if}.
    </p>
  {/if}
</section>

<style>
  .notes {
    display: grid;
    gap: 8px;
    padding-block-end: 20px;
    margin-block-end: 20px;
    border-block-end: 1px solid var(--hairline);
  }
  header {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  h2 {
    font-size: 15px;
    font-weight: 600;
  }
  h3 {
    font-size: 13.5px;
    font-weight: 600;
    margin-block: 8px 0;
  }
  .summary {
    font-size: 16px;
    line-height: 1.7;
    max-inline-size: 72ch;
  }
  ul {
    margin: 0;
    padding-inline-start: 18px;
    display: grid;
    gap: 6px;
  }
  .item {
    line-height: 1.7;
    max-inline-size: 80ch;
  }
  .chip {
    display: inline-block;
    margin-inline-start: 6px;
    padding-inline: 8px;
    border-radius: 999px;
    background: var(--canvas);
    border: 1px solid var(--hairline);
    font-size: 12.5px;
  }
  .cite {
    margin-inline-start: 6px;
    padding: 0 6px;
    border: 0;
    border-radius: 6px;
    background: transparent;
    color: var(--brand);
    font: inherit;
    font-size: 12.5px;
    font-variant-numeric: tabular-nums;
    text-decoration: underline;
    text-underline-offset: 2px;
    cursor: pointer;
  }
  .cite:focus-visible {
    outline: 2px solid var(--brand);
  }
  .flag {
    margin-block-start: 2px;
    padding: 4px 10px;
    border-radius: 8px;
    background: var(--warn-bg);
    color: var(--warn-ink);
    font-size: 13.5px;
    max-inline-size: 80ch;
  }
  .error {
    padding: 8px 12px;
    border-radius: 10px;
    background: var(--error-bg);
    color: var(--error-ink);
  }
  .note {
    padding: 8px 12px;
    border-radius: 10px;
    background: var(--info-bg);
    color: var(--info-ink);
    font-size: 13.5px;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }
  .told {
    padding: 8px 12px;
    border-radius: 10px;
    background: var(--warn-bg);
    color: var(--warn-ink);
    font-size: 13.5px;
  }
  .consent {
    display: grid;
    gap: 8px;
    padding: 12px 16px;
    border: 1px solid var(--hairline);
    border-radius: 12px;
    background: var(--canvas);
  }
  pre {
    margin: 0;
    max-block-size: 260px;
    overflow: auto;
    padding: 10px 12px;
    font-size: 12px;
    white-space: pre-wrap;
    background: var(--surface);
    border: 1px solid var(--hairline);
    border-radius: 8px;
  }
  .check {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .visually-hidden {
    position: absolute;
    inline-size: 1px;
    block-size: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
</style>
