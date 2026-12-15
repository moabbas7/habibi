<script lang="ts">
  import { tick, type Snippet } from "svelte";
  import type { Line } from "./api";

  let {
    lines,
    empty,
    lang = "",
    rtl = false,
    live = false,
    highlight = [],
    before,
  }: {
    lines: Line[];
    empty: string;
    lang?: string;
    rtl?: boolean;
    /** A recording in progress: keep the newest line in view. */
    live?: boolean;
    /** Saved line indexes to highlight (a citation was clicked). */
    highlight?: number[];
    /** Shown above the lines, scrolling with them (the meeting's notes). */
    before?: Snippet;
  } = $props();

  // A recording has two streams, each with its own colour. Imported audio is one
  // stream labelled "Speaker" (IMPORT_SPEAKER in crates/habibi-core/src/meeting.rs),
  // shown in grey, as is any other label.
  const SPEAKER_CLASS: Record<string, "you" | "others"> = { You: "you", Others: "others" };
  const speakerClass = (label: string): "you" | "others" | "imported" => SPEAKER_CLASS[label] ?? "imported";

  // Arabic-script and Hebrew letters (incl. presentation forms).
  const RTL_CHAR = /[\u0590-\u08FF\uFB1D-\uFDFF\uFE70-\uFEFF]/;

  // In a right-to-left meeting, a line holding any Arabic-script text reads
  // right to left even when it starts with an English word ("Zoom بكرة …");
  // English runs inside it keep their own order. Otherwise the browser picks
  // the direction from the first strong letter.
  function lineDir(text: string): "rtl" | "auto" {
    return rtl && RTL_CHAR.test(text) ? "rtl" : "auto";
  }

  let sheet: HTMLElement | undefined = $state();
  let follow = true;

  function onScroll() {
    if (!sheet) return;
    follow = sheet.scrollHeight - sheet.scrollTop - sheet.clientHeight < 48;
  }

  // While recording, keep the newest line in view unless the user has
  // scrolled up to read. A saved meeting opens at the top, with its notes.
  $effect(() => {
    void lines.length;
    void lines.at(-1)?.text;
    if (live && follow) tick().then(() => sheet?.scrollTo({ top: sheet.scrollHeight }));
  });
</script>

<section class="sheet" bind:this={sheet} onscroll={onScroll} aria-label="Transcript">
  {@render before?.()}
  {#if lines.length === 0}
    <p class="empty">{empty}</p>
  {:else}
    {#each lines as l (l.key)}
      <div
        class="line"
        class:interim={l.interim}
        class:hit={!live && highlight.includes(Number(l.key))}
        id={live ? undefined : `line-${l.key}`}
      >
        <div class="who">
          <span class="speaker {speakerClass(l.speaker)}">{l.speaker}</span>
          <span class="meta">{l.time}</span>
        </div>
        <!-- lang only on the model's text: the labels around it are interface English. -->
        <p dir={lineDir(l.text)} lang={lang || undefined}>{l.text}</p>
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
  /* Imported audio: one stream, so no You/Others colour. */
  .speaker.imported {
    color: var(--ink-muted);
  }
  p {
    font-size: 16px;
    line-height: 1.7;
    max-inline-size: 72ch;
    unicode-bidi: isolate;
  }
  .line.hit {
    background: var(--warn-bg);
    border-radius: 10px;
    margin-inline: -8px;
    padding-inline: 8px;
    transition: background-color 0.3s;
  }
  .interim p {
    color: var(--ink-muted);
    font-style: italic;
  }
</style>
