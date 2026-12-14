<script lang="ts">
  import { tick } from "svelte";
  import type { Line } from "./api";

  let { lines, empty }: { lines: Line[]; empty: string } = $props();

  let sheet: HTMLElement | undefined = $state();
  let follow = true;

  function onScroll() {
    if (!sheet) return;
    follow = sheet.scrollHeight - sheet.scrollTop - sheet.clientHeight < 48;
  }

  // Keep the newest line in view unless the user has scrolled up to read.
  $effect(() => {
    void lines.length;
    void lines.at(-1)?.text;
    if (follow) tick().then(() => sheet?.scrollTo({ top: sheet.scrollHeight }));
  });
</script>

<section class="sheet" bind:this={sheet} onscroll={onScroll} aria-label="Transcript">
  {#if lines.length === 0}
    <p class="empty">{empty}</p>
  {:else}
    {#each lines as l (l.key)}
      <div class="line" class:interim={l.interim}>
        <div class="who">
          <span class="speaker {l.speaker.toLowerCase()}">{l.speaker}</span>
          <span class="meta">{l.time}</span>
        </div>
        <p dir="auto">{l.text}</p>
      </div>
    {/each}
  {/if}
</section>

<style>
  .sheet {
    flex: 1;
    min-block-size: 0;
    overflow-y: auto;
    margin-inline: 24px;
    margin-block-end: 24px;
    padding: 24px 32px;
    background: var(--surface);
    border: 1px solid var(--hairline);
    border-radius: 14px;
    box-shadow: 0 1px 2px rgb(0 0 0 / 0.06);
  }
  .empty {
    color: var(--ink-muted);
    max-inline-size: 48ch;
  }
  .line {
    display: grid;
    grid-template-columns: 110px 1fr;
    gap: 16px;
    padding-block: 8px;
  }
  .who {
    display: flex;
    flex-direction: column;
    gap: 0;
    padding-block-start: 3px;
  }
  .speaker {
    font-size: 12.5px;
    font-weight: 600;
  }
  .speaker.you {
    color: var(--brand);
  }
  .speaker.others {
    color: var(--accent);
  }
  p {
    font-size: 16px;
    line-height: 1.7;
    max-inline-size: 72ch;
    unicode-bidi: plaintext;
  }
  .interim p {
    color: var(--ink-muted);
    font-style: italic;
  }
</style>
