<script lang="ts">
  import { api, formatDisk, formatDuration, type MeetingSummary } from "./api";

  let {
    meetings,
    selected,
    select,
    importFile,
  }: {
    meetings: MeetingSummary[];
    selected: string | null;
    select: (id: string) => void;
    importFile: () => void;
  } = $props();

  const date = new Intl.DateTimeFormat(undefined, { dateStyle: "medium", timeStyle: "short" });
</script>

<aside class="sidebar">
  <div class="head">
    <h2>Meetings</h2>
    <button class="btn quiet" onclick={() => api.openFolder()} title="Show the meetings folder in Finder">
      Open folder
    </button>
  </div>
  <div class="import">
    <button class="btn" onclick={importFile} title="Or drop a file on the window (⌘O)">Import audio…</button>
  </div>
  {#if meetings.length === 0}
    <p class="empty">Recorded and imported meetings appear here. They are saved on this Mac only.</p>
  {:else}
    <ul>
      {#each meetings as m (m.id)}
        <li>
          <button class:selected={m.id === selected} onclick={() => select(m.id)}>
            <span class="title" dir="auto">{m.title}</span>
            <span class="meta">
              {date.format(new Date(m.started))} · {formatDuration(m.duration_s)} · {formatDisk(m.disk_bytes)}
            </span>
            {#if m.imported_from}<span class="meta tag">Imported</span>{/if}
          </button>
        </li>
      {/each}
    </ul>
  {/if}
</aside>

<style>
  .sidebar {
    inline-size: var(--sidebar);
    flex-shrink: 0;
    border-inline-end: 1px solid var(--hairline);
    background: var(--surface);
    display: flex;
    flex-direction: column;
    min-block-size: 0;
  }
  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 20px 16px 8px;
  }
  h2 {
    font-size: 15px;
    font-weight: 600;
  }
  .empty {
    padding: 8px 16px;
    color: var(--ink-muted);
    font-size: 13.5px;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 4px 8px 16px;
    overflow-y: auto;
  }
  li button {
    display: grid;
    gap: 2px;
    inline-size: 100%;
    text-align: start;
    padding: 8px 12px;
    border: 0;
    border-radius: var(--radius);
    border-inline-start: 3px solid transparent;
    background: transparent;
    color: var(--ink);
  }
  li button:hover {
    background: var(--canvas);
  }
  li button.selected {
    background: var(--canvas);
    border-inline-start-color: var(--brand);
  }
  .import {
    padding: 0 16px 8px;
  }
  .import .btn {
    inline-size: 100%;
  }
  .tag {
    color: var(--brand);
  }
  .title {
    font-size: 14px;
    font-weight: 500;
  }
</style>
