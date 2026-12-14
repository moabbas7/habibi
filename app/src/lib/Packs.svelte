<script lang="ts">
  import { formatBytes, type Component, type Pack, type Packs, type Progress } from "./api";

  let {
    packs,
    progress,
    download,
    cancel,
    remove,
  }: {
    packs: Packs;
    progress: Progress | null;
    download: (ids: string[]) => void;
    cancel: () => void;
    remove: (id: string) => void;
  } = $props();

  // Ticked components per pack (for packs whose parts are chosen one by one).
  let picked = $state<Record<string, string[]>>({});

  function chosen(p: Pack): Component[] {
    if (!p.pick_components) return p.components.filter((c) => !c.installed);
    const ids = picked[p.id] ?? [];
    return p.components.filter((c) => ids.includes(c.model_id) && !c.installed);
  }

  function toggle(p: Pack, id: string, on: boolean) {
    const ids = new Set(picked[p.id] ?? []);
    if (on) ids.add(id);
    else ids.delete(id);
    picked = { ...picked, [p.id]: [...ids] };
  }

  // Bytes still to fetch for a choice, counting a shared file once and the
  // voice-activity model if it is missing.
  function needed(p: Pack, cs: Component[]): number {
    const seen = new Map<string, number>();
    for (const c of cs) seen.set(c.model_id, c.remaining_bytes);
    let total = [...seen.values()].reduce((a, b) => a + b, 0);
    // Notes models don't need the voice-activity model.
    if (!packs.vad_installed && total > 0 && p.id !== "notes") total += packs.vad_bytes;
    return total;
  }

  function fits(bytes: number): boolean {
    return packs.free_bytes == null || packs.free_bytes >= bytes + packs.disk_margin_bytes;
  }

  function licenceText(c: Component): string {
    return c.conversion && c.conversion.licence !== c.licence
      ? `${c.licence} (model) · ${c.conversion.licence} (conversion by ${c.conversion.by})`
      : c.licence;
  }

  const busy = $derived(progress !== null || packs.downloading);
</script>

{#if progress}
  <div class="progress" role="status">
    <div class="track"><div class="fill" style:inline-size="{(100 * progress.bytes_done) / Math.max(1, progress.bytes_total)}%"></div></div>
    <span class="meta">{formatBytes(progress.bytes_done)} of {formatBytes(progress.bytes_total)}</span>
    <button class="btn quiet" onclick={cancel}>Cancel</button>
  </div>
{/if}

<div class="packs">
  {#each packs.packs as p (p.id)}
    {@const sel = chosen(p)}
    {@const bytes = needed(p, sel)}
    <section class="pack">
      <header>
        <h3>{p.name}</h3>
        <p class="muted">{p.description}</p>
      </header>
      <ul>
        {#each p.components as c (c.model_id + c.label)}
          <li>
            <div class="row">
              {#if p.pick_components && !c.installed}
                <label class="pick">
                  <input
                    type="checkbox"
                    disabled={busy}
                    checked={(picked[p.id] ?? []).includes(c.model_id)}
                    onchange={(e) => toggle(p, c.model_id, e.currentTarget.checked)}
                  />
                  <span dir="auto">{c.label}</span>
                </label>
              {:else}
                <span class="name" dir="auto">{c.label}</span>
              {/if}
              <span class="meta size">
                {#if c.installed}
                  Downloaded · {formatBytes(c.size_bytes)}
                {:else if c.remaining_bytes < c.size_bytes}
                  {formatBytes(c.remaining_bytes)} left of {formatBytes(c.size_bytes)}
                {:else}
                  {formatBytes(c.size_bytes)}
                {/if}
              </span>
              {#if c.installed}
                <button class="btn quiet" disabled={busy} onclick={() => remove(c.model_id)}>Remove</button>
              {/if}
            </div>
            <p class="meta credit">Licence: {licenceText(c)}. {c.credit}</p>
          </li>
        {/each}
      </ul>
      {#if sel.length > 0 || p.pick_components}
        <div class="actions">
          <button class="btn primary" disabled={busy || sel.length === 0 || !fits(bytes)} onclick={() => download(sel.map((c) => c.model_id))}>
            {sel.some((c) => c.remaining_bytes < c.size_bytes) ? "Resume download" : "Download"}
            {#if bytes > 0}({formatBytes(bytes)}){/if}
          </button>
          {#if bytes > 0 && !fits(bytes)}
            <span class="meta warn">
              Not enough free disk space: this needs {formatBytes(bytes)} plus {formatBytes(packs.disk_margin_bytes)} to spare, and
              {formatBytes(packs.free_bytes ?? 0)} is free.
            </span>
          {:else if bytes > 0 && !packs.vad_installed && p.id !== "notes"}
            <span class="meta">Includes voice activity detection ({formatBytes(packs.vad_bytes)}), needed once for every language.</span>
          {/if}
        </div>
      {/if}
    </section>
  {/each}
</div>

<style>
  .packs {
    display: grid;
    gap: 16px;
  }
  .pack {
    padding: 16px 20px;
    background: var(--surface);
    border: 1px solid var(--hairline);
    border-radius: 14px;
    display: grid;
    gap: 10px;
  }
  h3 {
    font-size: 15px;
    font-weight: 600;
  }
  .muted {
    color: var(--ink-muted);
  }
  ul {
    list-style: none;
    padding: 0;
    margin: 0;
    display: grid;
    gap: 8px;
    max-block-size: 360px;
    overflow-y: auto;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .pick,
  .name {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .size {
    white-space: nowrap;
  }
  .credit {
    margin-block-start: 2px;
    padding-inline-start: 24px;
  }
  .actions {
    display: flex;
    align-items: center;
    gap: 12px;
    flex-wrap: wrap;
  }
  .warn {
    color: var(--warn-ink);
  }
  .progress {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-block-end: 12px;
  }
  .track {
    flex: 1;
    block-size: 6px;
    border-radius: 3px;
    background: var(--hairline);
    overflow: hidden;
  }
  .fill {
    block-size: 100%;
    background: var(--accent);
    transition: inline-size 0.2s linear;
  }
</style>
