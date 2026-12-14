<script lang="ts">
  import { api, type Notice } from "./api";

  let { notices, dismiss }: { notices: Notice[]; dismiss: (i: number) => void } = $props();
</script>

{#if notices.length}
  <div class="stack" role="status" aria-live="polite">
    {#each notices as n, i (i + n.message)}
      <div class="banner {n.level}">
        <p dir="auto">{n.message}</p>
        <div class="actions">
          {#if n.settings_url}
            <button class="btn" onclick={() => api.openSettings(n.settings_url!)}>Open System Settings</button>
          {/if}
          <button class="btn quiet" aria-label="Dismiss" onclick={() => dismiss(i)}>Dismiss</button>
        </div>
      </div>
    {/each}
  </div>
{/if}

<style>
  .stack {
    display: grid;
    gap: 8px;
    padding-inline: 24px;
    padding-block-end: 12px;
  }
  .banner {
    display: flex;
    gap: 12px;
    align-items: center;
    justify-content: space-between;
    padding: 12px 16px;
    border-radius: 12px;
  }
  .banner p {
    font-size: 14px;
  }
  .warning {
    background: var(--warn-bg);
    color: var(--warn-ink);
  }
  .error {
    background: var(--error-bg);
    color: var(--error-ink);
  }
  .info {
    background: var(--info-bg);
    color: var(--info-ink);
  }
  .actions {
    display: flex;
    gap: 4px;
    flex-shrink: 0;
  }
  .banner .btn.quiet {
    color: inherit;
  }
</style>
