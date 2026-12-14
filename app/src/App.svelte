<script lang="ts">
  import { onMount } from "svelte";
  import {
    api,
    events,
    errorText,
    formatBytes,
    formatClock,
    type AppInfo,
    type Line,
    type MeetingDetail,
    type MeetingSummary,
    type ModelStatus,
    type Notice,
    type Progress,
    type Segment,
  } from "./lib/api";
  import Banners from "./lib/Banners.svelte";
  import MeetingList from "./lib/MeetingList.svelte";
  import Settings from "./lib/Settings.svelte";
  import Transcript from "./lib/Transcript.svelte";

  type Phase = "idle" | "starting" | "recording" | "stopping";

  let info = $state<AppInfo | null>(null);
  let model = $state<ModelStatus | null>(null);
  let progress = $state<Progress | null>(null);
  let meetings = $state<MeetingSummary[]>([]);
  let notices = $state<Notice[]>([]);
  let phase = $state<Phase>("idle");
  let showSettings = $state(false);
  let selected = $state<string | null>(null);
  let detail = $state<MeetingDetail | null>(null);
  let live = $state<Segment[]>([]);
  let startedAt = $state(0);
  let now = $state(Date.now());

  const recordingNow = $derived(phase === "recording" || phase === "stopping");

  const lines: Line[] = $derived(
    recordingNow || phase === "starting"
      ? live.map((s) => ({
          key: `${s.stream}-${s.id}`,
          time: formatClock(s.start_ms),
          speaker: s.stream === "you" ? "You" : "Others",
          text: s.text,
          interim: !s.is_final,
        }))
      : (detail?.lines ?? []).map((l, i) => ({ key: String(i), ...l })),
  );

  const elapsed = $derived(recordingNow ? formatClock(now - startedAt).slice(3) : "");

  function notify(n: Notice) {
    // Don't stack the same message twice.
    if (!notices.some((x) => x.message === n.message)) notices = [...notices, n];
  }

  function fail(e: unknown) {
    notify({ level: "error", message: errorText(e), settings_url: null });
  }

  function onSegment(s: Segment) {
    const i = live.findIndex((x) => x.id === s.id && x.stream === s.stream);
    if (s.is_final && !s.text) {
      // The speech turned out to be nothing: drop the interim line.
      if (i >= 0) live = live.filter((_, j) => j !== i);
      return;
    }
    if (i >= 0) {
      live[i] = s;
    } else {
      live = [...live, s].sort((a, b) => a.start_ms - b.start_ms);
    }
  }

  async function refreshMeetings() {
    meetings = await api.listMeetings();
  }

  async function select(id: string) {
    if (recordingNow) return;
    showSettings = false;
    selected = id;
    try {
      detail = await api.getMeeting(id);
    } catch (e) {
      fail(e);
    }
  }

  async function download() {
    progress = { bytes_done: (model?.total_bytes ?? 0) - (model?.remaining_bytes ?? 0), bytes_total: model?.total_bytes ?? 0 };
    try {
      await api.downloadModels();
    } catch (e) {
      fail(e);
    }
    progress = null;
    model = await api.modelStatus();
  }

  async function record() {
    phase = "starting";
    notices = notices.filter((n) => n.level === "error");
    live = [];
    detail = null;
    selected = null;
    showSettings = false;
    try {
      const started = await api.startRecording();
      started.notices.forEach(notify);
      startedAt = Date.now();
      phase = "recording";
      await refreshMeetings();
      selected = started.meeting_id;
    } catch (e) {
      phase = "idle";
      fail(e);
    }
  }

  async function stop() {
    phase = "stopping";
    try {
      const id = await api.stopRecording();
      await refreshMeetings();
      phase = "idle";
      await select(id);
    } catch (e) {
      phase = "idle";
      fail(e);
    }
  }

  onMount(() => {
    const unlisten = [
      events.transcript(onSegment),
      events.notice(notify),
      events.modelProgress((p) => (progress = p)),
    ];
    const clock = setInterval(() => (now = Date.now()), 500);
    (async () => {
      try {
        [info, model] = await Promise.all([api.appInfo(), api.modelStatus()]);
        await refreshMeetings();
        const mem = await api.memoryCheck();
        if (mem.warning) notify({ level: "warning", message: mem.warning, settings_url: null });
      } catch (e) {
        fail(e);
      }
    })();
    return () => {
      clearInterval(clock);
      unlisten.forEach((u) => u.then((f) => f()));
    };
  });
</script>

<div class="shell">
  <MeetingList {meetings} {selected} select={(id) => select(id)} />

  <main>
    {#if showSettings}
      <Settings {info} close={() => (showSettings = false)} />
    {:else}
      <header>
        <div class="title">
          {#if recordingNow || phase === "starting"}
            <h1>New meeting</h1>
            <p class="meta">English · saved to your Documents folder as you go</p>
          {:else if detail}
            <h1 dir="auto">{detail.summary.title}</h1>
            <button class="btn quiet" onclick={() => api.openFolder(detail!.summary.id)}>Show in Finder</button>
          {:else}
            <h1>Habibi</h1>
            <p class="meta">Offline meeting transcription. Nothing leaves this Mac.</p>
          {/if}
        </div>
        <div class="controls">
          {#if recordingNow}
            <span class="timer meta" aria-live="off">{elapsed}</span>
            <button class="btn rec stop" onclick={stop} disabled={phase === "stopping"}>
              <span class="square" aria-hidden="true"></span>
              {phase === "stopping" ? "Saving…" : "Stop"}
            </button>
          {:else}
            <button
              class="btn primary rec"
              onclick={record}
              disabled={phase === "starting" || !model?.installed || progress !== null}
            >
              <span class="dot" aria-hidden="true"></span>
              {phase === "starting" ? "Loading model…" : "Record"}
            </button>
          {/if}
          <button class="btn quiet" onclick={() => (showSettings = true)} disabled={phase === "starting"}>Settings</button>
        </div>
      </header>

      <Banners {notices} dismiss={(i) => (notices = notices.filter((_, j) => j !== i))} />

      {#if model && !model.installed}
        <section class="setup">
          <h2>Download the English speech model</h2>
          <p>
            Habibi transcribes on this Mac, so it needs its speech model once ({formatBytes(model.total_bytes)}).
            It is checked after download and kept in Habibi's own folder.
          </p>
          {#if progress}
            <div class="progress">
              <div class="track"><div class="fill" style:inline-size="{(100 * progress.bytes_done) / Math.max(1, progress.bytes_total)}%"></div></div>
              <span class="meta">{formatBytes(progress.bytes_done)} of {formatBytes(progress.bytes_total)}</span>
              <button class="btn quiet" onclick={() => api.cancelDownload()}>Cancel</button>
            </div>
          {:else}
            <button class="btn primary" onclick={download}>
              {model.remaining_bytes < model.total_bytes ? "Resume download" : "Download"}
              ({formatBytes(model.remaining_bytes)})
            </button>
          {/if}
        </section>
      {:else}
        <Transcript
          {lines}
          empty={recordingNow || phase === "starting"
            ? "Listening… Text appears here as people speak."
            : "Press Record to transcribe a meeting. Your microphone is labelled “You” and your Mac's sound (the other people in the call) “Others”."}
        />
      {/if}
    {/if}
  </main>
</div>

<style>
  .shell {
    display: flex;
    block-size: 100%;
  }
  main {
    flex: 1;
    min-inline-size: 0;
    display: flex;
    flex-direction: column;
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    padding: 20px 24px 16px;
  }
  .title {
    min-inline-size: 0;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
  }
  h1 {
    font-size: 20px;
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    max-inline-size: 100%;
  }
  .title .btn.quiet {
    padding-inline: 0;
    block-size: 24px;
  }
  .controls {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .rec {
    block-size: 44px;
    border-radius: 999px;
    padding-inline: 20px;
  }
  .stop {
    background: var(--record);
    border-color: var(--record);
    color: #fff;
  }
  .dot {
    inline-size: 10px;
    block-size: 10px;
    border-radius: 50%;
    background: var(--on-brand);
  }
  .square {
    inline-size: 10px;
    block-size: 10px;
    border-radius: 2px;
    background: #fff;
  }
  .timer {
    font-size: 15px;
    min-inline-size: 3.5em;
    text-align: end;
  }
  .setup {
    margin: 0 24px 24px;
    padding: 24px 32px;
    background: var(--surface);
    border: 1px solid var(--hairline);
    border-radius: 14px;
    display: grid;
    gap: 12px;
    justify-items: start;
    max-inline-size: 640px;
  }
  .setup h2 {
    font-size: 15px;
    font-weight: 600;
  }
  .progress {
    display: flex;
    align-items: center;
    gap: 12px;
    inline-size: 100%;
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
