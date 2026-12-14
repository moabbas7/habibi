<script lang="ts">
  import { api, errorText, type ConsentLanguage, type ConsentMessage } from "./api";

  let {
    initial,
    close,
  }: {
    initial: ConsentLanguage;
    close: () => void;
  } = $props();

  const tabs: { id: ConsentLanguage; name: string }[] = [
    { id: "en", name: "English" },
    { id: "ar", name: "العربية" },
    { id: "hi", name: "हिन्दी" },
  ];

  let lang = $state<ConsentLanguage>("en");
  let message = $state<ConsentMessage | null>(null);
  let copied = $state(false);
  let error = $state<string | null>(null);

  $effect(() => {
    lang = initial;
  });

  $effect(() => {
    const l = lang;
    copied = false;
    api
      .consentMessage(l)
      .then((m) => (message = m))
      .catch((e) => (error = errorText(e)));
  });

  async function copy() {
    error = null;
    try {
      message = await api.copyConsent(lang);
      copied = true;
    } catch (e) {
      error = errorText(e);
    }
  }
</script>

<section class="panel" aria-label="Let people know">
  <div class="head">
    <h2>Let people know</h2>
    <button class="btn quiet" onclick={close}>Close</button>
  </div>
  <p class="meta">Copy this and paste it in the meeting chat. Habibi never sends it anywhere itself.</p>
  <div class="tabs" role="tablist">
    {#each tabs as t (t.id)}
      <button
        role="tab"
        class="btn"
        class:selected={lang === t.id}
        aria-selected={lang === t.id}
        lang={t.id}
        onclick={() => (lang = t.id)}>{t.name}</button
      >
    {/each}
  </div>
  {#if message}
    <p class="message" dir="auto" lang={message.language}>{message.text}</p>
  {/if}
  <div class="row">
    <button class="btn primary" onclick={copy} disabled={!message}>Copy</button>
    {#if copied}<span class="meta" role="status">Copied. Paste it in the chat.</span>{/if}
  </div>
  {#if error}<p class="error" role="alert">{error}</p>{/if}
</section>

<style>
  .panel {
    margin-inline: 24px;
    margin-block-end: 12px;
    padding: 12px 16px;
    border: 1px solid var(--hairline);
    border-radius: 12px;
    background: var(--surface);
    display: grid;
    gap: 8px;
    max-inline-size: 640px;
  }
  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  h2 {
    font-size: 15px;
    font-weight: 600;
  }
  .tabs {
    display: flex;
    gap: 6px;
  }
  .tabs .selected {
    border-color: var(--brand);
    color: var(--brand);
  }
  .message {
    padding: 10px 12px;
    border-radius: 10px;
    background: var(--canvas);
    line-height: 1.6;
  }
  .row {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .error {
    padding: 8px 12px;
    border-radius: 10px;
    background: var(--error-bg);
    color: var(--error-ink);
  }
</style>
