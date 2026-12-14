<script lang="ts">
  import { onMount, tick } from "svelte";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import {
    api,
    events,
    errorText,
    formatClock,
    accuracyNote,
    textLang,
    type AppInfo,
    type FileInfo,
    type GeneralSettings,
    type ImportProgress,
    type Languages,
    type Line,
    type MeetingDetail,
    type MeetingSummary,
    type Notice,
    type NotesSettingsView,
    type NotesStage,
    type Packs as PacksData,
    type Progress,
    type Segment,
  } from "./lib/api";
  import Banners from "./lib/Banners.svelte";
  import Consent from "./lib/Consent.svelte";
  import Import from "./lib/Import.svelte";
  import Packs from "./lib/Packs.svelte";
  import MeetingList from "./lib/MeetingList.svelte";
  import Notes from "./lib/Notes.svelte";
  import Settings from "./lib/Settings.svelte";
  import Transcript from "./lib/Transcript.svelte";

  type Phase = "idle" | "starting" | "recording" | "stopping";

  let info = $state<AppInfo | null>(null);
  let packs = $state<PacksData | null>(null);
  let langs = $state<Languages | null>(null);
  /** The meeting language chosen in the picker: a language id or "auto". */
  let language = $state("en");
  /** While recording: the language in use (null while detecting). */
  let current = $state<string | null>(null);
  let detected = $state(false);
  let switching = $state(false);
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
  let notesView = $state<NotesSettingsView | null>(null);
  /** The meeting whose notes are being written, and how far along. */
  let notesRunning = $state<string | null>(null);
  let notesStage = $state<NotesStage | null>(null);
  /** The last notes failure per meeting. */
  let notesErrors = $state<Record<string, string>>({});
  /** Transcript lines to highlight after a citation is clicked. */
  let highlight = $state<number[]>([]);
  let highlightTimer: ReturnType<typeof setTimeout> | undefined;
  /** Consent message and audio storage settings. */
  let general = $state<GeneralSettings | null>(null);
  /** A file chosen or dropped for import, and the import's progress. */
  let importFile = $state<{ path: string; info: FileInfo } | null>(null);
  let importing = $state(false);
  let importProgress = $state<ImportProgress | null>(null);
  /** A file is being dragged over the window. */
  let dragging = $state(false);
  /** The "Let people know" panel, and the reminder shown when recording starts. */
  let showConsent = $state(false);
  let reminder = $state(false);
  let reminderCopied = $state(false);

  const recordingNow = $derived(phase === "recording" || phase === "stopping");
  const live_or_starting = $derived(recordingNow || phase === "starting");

  const installedLangs = $derived((langs?.languages ?? []).filter((l) => l.installed));
  const ready = $derived(!!langs && langs.vad_installed && installedLangs.length > 0);
  const nameOf = (id: string | null) => langs?.languages.find((l) => l.id === id)?.name ?? "";

  // The language whose accuracy note applies: the one in use, else the one picked.
  const noteLang = $derived(langs?.languages.find((l) => l.id === (live_or_starting ? current : language)));
  const note = $derived(noteLang ? accuracyNote(noteLang.accuracy) : null);

  // lang and direction for the transcript text.
  const text = $derived(
    textLang(langs?.languages ?? [], live_or_starting ? (current ?? undefined) : detail?.summary.language),
  );

  const groups = $derived([
    { label: "English", items: (langs?.languages ?? []).filter((l) => l.pack === "en") },
    { label: "Indian languages", items: (langs?.languages ?? []).filter((l) => l.pack === "indian") },
    { label: "Arabic", items: (langs?.languages ?? []).filter((l) => l.pack === "arabic") },
  ]);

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
    if (recordingNow || importing) return;
    importFile = null;
    showSettings = false;
    selected = id;
    try {
      detail = await api.getMeeting(id);
    } catch (e) {
      fail(e);
    }
  }

  async function refreshModels() {
    [packs, langs, notesView] = await Promise.all([api.packs(), api.languages(), api.notesSettings()]);
    // Keep the picked language usable: fall back to an installed one.
    const usable = (id: string) =>
      id === "auto" ? langs!.detect_available : langs!.languages.some((l) => l.id === id && l.installed);
    if (!usable(language)) {
      const fallback = usable(langs.selected) ? langs.selected : installedLangs[0]?.id;
      if (fallback) language = fallback;
    }
  }

  async function download(ids: string[]) {
    progress = { bytes_done: 0, bytes_total: 0 };
    try {
      await api.download(ids);
    } catch (e) {
      fail(e);
    }
    progress = null;
    await refreshModels();
  }

  async function remove(id: string) {
    try {
      await api.removeModel(id);
    } catch (e) {
      fail(e);
    }
    await refreshModels();
  }

  async function pick(id: string) {
    language = id;
    try {
      await api.setLanguage(id);
    } catch (e) {
      fail(e);
    }
  }

  async function changeLanguage(id: string) {
    if (!id || id === current) return;
    switching = true;
    try {
      await api.changeLanguage(id);
    } catch (e) {
      switching = false;
      fail(e);
    }
  }

  async function record() {
    if (importing) return;
    importFile = null;
    phase = "starting";
    notices = notices.filter((n) => n.level === "error");
    live = [];
    detail = null;
    selected = null;
    showSettings = false;
    current = language === "auto" ? null : language;
    detected = false;
    switching = false;
    try {
      const started = await api.startRecording(language);
      started.notices.forEach(notify);
      startedAt = Date.now();
      phase = "recording";
      reminderCopied = false;
      reminder = !!general?.consent.remind_on_start;
      await refreshMeetings();
      selected = started.meeting_id;
    } catch (e) {
      phase = "idle";
      fail(e);
    }
  }

  async function stop() {
    phase = "stopping";
    reminder = false;
    showConsent = false;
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

  /** Check a chosen or dropped file, then ask for its language. */
  async function openImport(path: string) {
    if (live_or_starting) {
      fail("Stop the recording before importing a file.");
      return;
    }
    if (importing) {
      fail("A file is already being imported. Wait for it to finish, or cancel it.");
      return;
    }
    try {
      const info = await api.inspectImport(path);
      showSettings = false;
      selected = null;
      detail = null;
      importProgress = null;
      importFile = { path, info };
    } catch (e) {
      fail(e);
    }
  }

  async function chooseImport() {
    if (live_or_starting || importing) return;
    try {
      const path = await api.chooseImportFile();
      if (path) await openImport(path);
    } catch (e) {
      fail(e);
    }
  }

  async function startImport() {
    if (!importFile) return;
    importing = true;
    importProgress = null;
    try {
      await api.startImport(importFile.path, language);
    } catch (e) {
      importing = false;
      fail(e);
    }
  }

  async function onImportDone(id: string | null, error: string | null, cancelled: boolean) {
    importing = false;
    importProgress = null;
    importFile = null;
    if (cancelled) notify({ level: "info", message: "The import was cancelled. Nothing was saved.", settings_url: null });
    if (error) fail(error);
    await refreshMeetings();
    if (id) await select(id);
  }

  async function copyReminder() {
    try {
      await api.copyConsent(general?.consent.language ?? "en");
      reminderCopied = true;
    } catch (e) {
      fail(e);
    }
  }

  /** Scroll to a cited line and highlight it for a moment. */
  async function jump(idx: number[]) {
    highlight = idx;
    await tick();
    const reduce = matchMedia("(prefers-reduced-motion: reduce)").matches;
    document
      .getElementById(`line-${idx[0]}`)
      ?.scrollIntoView({ block: "center", behavior: reduce ? "auto" : "smooth" });
    clearTimeout(highlightTimer);
    highlightTimer = setTimeout(() => (highlight = []), 2500);
  }

  async function onNotesDone(id: string, error: string | null, cancelled: boolean) {
    notesRunning = null;
    notesStage = null;
    const { [id]: _, ...rest } = notesErrors;
    notesErrors = error ? { ...rest, [id]: error } : rest;
    if (!error && !cancelled && selected === id && !recordingNow) {
      try {
        detail = await api.getMeeting(id);
      } catch (e) {
        fail(e);
      }
    }
  }

  onMount(() => {
    const unlisten = [
      events.notesProgress((p) => {
        notesRunning = p.meeting_id;
        notesStage = p;
      }),
      events.notesDone((d) => onNotesDone(d.meeting_id, d.error, d.cancelled)),
      events.transcript(onSegment),
      events.notice(notify),
      events.modelProgress((p) => (progress = p)),
      events.importProgress((p) => (importProgress = p)),
      events.importDone((d) => onImportDone(d.meeting_id, d.error, d.cancelled)),
      events.menuImport(chooseImport),
      events.meetingsChanged(async () => {
        await refreshMeetings();
        if (selected && !recordingNow) detail = await api.getMeeting(selected).catch(() => detail);
      }),
      getCurrentWebview().onDragDropEvent((e) => {
        const p = e.payload;
        if (p.type === "enter" || p.type === "over") dragging = true;
        else if (p.type === "leave") dragging = false;
        else if (p.type === "drop") {
          dragging = false;
          if (p.paths.length !== 1) {
            fail("Drop one file at a time.");
          } else {
            openImport(p.paths[0]);
          }
        }
      }),
      events.language((l) => {
        current = l.id;
        detected = l.detected;
        switching = false;
      }),
    ];
    const clock = setInterval(() => (now = Date.now()), 500);
    (async () => {
      try {
        info = await api.appInfo();
        language = (await api.languages()).selected;
        await refreshModels();
        general = await api.generalSettings();
        notesRunning = notesView?.running ?? null;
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

{#snippet notesBlock()}
  {#if detail}
    <Notes
      meetingId={detail.summary.id}
      meetingLanguage={detail.summary.language}
      meetingLanguageName={nameOf(detail.summary.language) || "the meeting's language"}
      notes={detail.notes}
      view={notesView}
      running={notesRunning}
      stage={notesStage}
      error={notesErrors[detail.summary.id] ?? null}
      recording={live_or_starting}
      {jump}
      openSettings={() => (showSettings = true)}
    />
  {/if}
{/snippet}

<div class="shell">
  <MeetingList {meetings} {selected} select={(id) => select(id)} importFile={chooseImport} />

  {#if dragging && !live_or_starting && !importing}
    <div class="drop" aria-hidden="true"><p>Drop to import</p></div>
  {/if}

  <main>
    {#if showSettings}
      <Settings
        {info}
        {packs}
        {progress}
        outputScript={langs?.output_script ?? "native"}
        notes={notesView}
        setNotes={(v) => {
          notesView = v;
          // The consent defaults depend on whether cloud notes are set up.
          api.generalSettings().then((g) => (general = g));
        }}
        {general}
        setGeneral={(v) => (general = v)}
        {download}
        cancel={() => api.cancelDownload()}
        {remove}
        close={() => (showSettings = false)}
      />
    {:else}
      <header>
        <div class="title">
          {#if live_or_starting}
            <h1>New meeting</h1>
            <p class="meta" dir="auto">
              {#if current}
                {detected ? `Detected: ${nameOf(current)}` : nameOf(current)}{switching ? " · switching…" : ""}
              {:else}
                Detecting the language…
              {/if}
              · saved to your Documents folder as you go
            </p>
          {:else if importFile}
            <h1>Import an audio file</h1>
            <p class="meta">Transcribed on this Mac. Drop another file, or choose one with ⌘O.</p>
          {:else if detail}
            <h1 dir="auto">{detail.summary.title}</h1>
            {#if detail.summary.imported_from}
              <p class="meta" dir="auto">Imported from {detail.summary.imported_from}</p>
            {/if}
            <button class="btn quiet" onclick={() => api.openFolder(detail!.summary.id)}>Show in Finder</button>
          {:else if notesRunning}
            <h1>Habibi</h1>
            <p class="meta" role="status">Writing notes for the last meeting…</p>
          {:else}
            <h1>Habibi</h1>
            <p class="meta">Offline meeting transcription. Nothing leaves this Mac.</p>
          {/if}
        </div>
        <div class="controls">
          {#if recordingNow}
            <label class="picker">
              <span class="visually-hidden">Change language</span>
              <select
                aria-label="Change language"
                disabled={phase === "stopping" || switching}
                value=""
                onchange={(e) => {
                  changeLanguage(e.currentTarget.value);
                  e.currentTarget.value = "";
                }}
              >
                <option value="" disabled>Change language…</option>
                {#each groups as g (g.label)}
                  {#if g.items.some((l) => l.installed)}
                    <optgroup label={g.label}>
                      {#each g.items.filter((l) => l.installed) as l (l.id)}
                        <option value={l.id}>{l.name} · {l.native_name}</option>
                      {/each}
                    </optgroup>
                  {/if}
                {/each}
              </select>
            </label>
            <button class="btn" onclick={() => (showConsent = !showConsent)} aria-expanded={showConsent}>
              Let people know
            </button>
            <span class="timer meta" aria-live="off">{elapsed}</span>
            <button class="btn rec stop" onclick={stop} disabled={phase === "stopping"}>
              <span class="square" aria-hidden="true"></span>
              {phase === "stopping" ? "Saving…" : "Stop"}
            </button>
          {:else}
            {#if ready}
              <label class="picker">
                <span class="visually-hidden">Meeting language</span>
                <select
                  aria-label="Meeting language"
                  disabled={phase === "starting" || progress !== null}
                  value={language}
                  onchange={(e) => pick(e.currentTarget.value)}
                >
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
            {/if}
            <button
              class="btn primary rec"
              onclick={record}
              disabled={phase === "starting" || !ready || progress !== null || importing}
            >
              <span class="dot" aria-hidden="true"></span>
              {phase === "starting" ? "Loading model…" : "Record"}
            </button>
          {/if}
          <button class="btn quiet" onclick={() => (showSettings = true)} disabled={phase === "starting"}>Settings</button>
        </div>
      </header>

      <Banners {notices} dismiss={(i) => (notices = notices.filter((_, j) => j !== i))} />

      {#if reminder && recordingNow && !showConsent}
        <div class="reminder" role="note">
          <p>Let people know Habibi is transcribing this meeting.</p>
          <div class="actions">
            {#if reminderCopied}
              <span class="meta" role="status">Copied. Paste it in the chat.</span>
            {:else}
              <button class="btn" onclick={copyReminder}>Copy message</button>
            {/if}
            <button class="btn quiet" onclick={() => (showConsent = true)}>Other languages…</button>
            <button class="btn quiet" onclick={() => (reminder = false)}>Dismiss</button>
          </div>
        </div>
      {/if}
      {#if showConsent && recordingNow}
        <Consent initial={general?.consent.language ?? "en"} close={() => (showConsent = false)} />
      {/if}

      {#if note && (live_or_starting || (!detail && ready))}
        <div class="note" role="note"><p>{note}</p></div>
      {/if}

      {#if langs && packs && !ready}
        <section class="setup">
          <h2>Download a language pack</h2>
          <p>
            Habibi transcribes on this Mac, so it needs a speech model for each language you use, downloaded once.
            Each file is checked after download and kept in Habibi's own folder. English is a good place to start.
          </p>
          <Packs {packs} {progress} {download} cancel={() => api.cancelDownload()} {remove} />
        </section>
      {:else if importFile}
        <Import
          file={importFile.info}
          {langs}
          {groups}
          {language}
          {pick}
          running={importing}
          progress={importProgress}
          start={startImport}
          cancel={() => api.cancelImport().catch(fail)}
          close={() => (importFile = null)}
        />
      {:else}
        {#key detail?.summary.id}
        <Transcript
          {lines}
          lang={text.lang}
          rtl={text.rtl}
          live={live_or_starting}
          {highlight}
          before={detail && !live_or_starting ? notesBlock : undefined}
          empty={live_or_starting
            ? current && langs?.languages.find((l) => l.id === current)?.model_id.startsWith("whisper")
              ? "Listening… With this language, text appears after each pause."
              : "Listening… Text appears here as people speak."
            : "Choose the meeting language, then press Record. Your microphone is labelled “You” and your Mac's sound (the other people in the call) “Others”. To transcribe a voice note or another recording, drop it here or choose Import audio."}
        />
        {/key}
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
  .drop {
    position: fixed;
    inset: 12px;
    z-index: 10;
    display: grid;
    place-items: center;
    border: 2px dashed var(--brand);
    border-radius: 14px;
    background: color-mix(in srgb, var(--canvas) 85%, transparent);
    pointer-events: none;
  }
  .drop p {
    font-size: 15px;
    font-weight: 600;
    color: var(--brand);
  }
  .reminder {
    margin-inline: 24px;
    margin-block-end: 12px;
    padding: 10px 16px;
    border-radius: 12px;
    background: var(--info-bg);
    color: var(--info-ink);
    display: flex;
    gap: 12px;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
  }
  .reminder .actions {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .setup {
    margin: 0 24px 24px;
    padding: 24px 32px;
    background: var(--surface);
    border: 1px solid var(--hairline);
    border-radius: 14px;
    display: grid;
    gap: 12px;
    max-inline-size: 760px;
    overflow-y: auto;
  }
  .note {
    margin-inline: 24px;
    margin-block-end: 12px;
    padding: 10px 16px;
    border-radius: 12px;
    background: var(--info-bg);
    color: var(--info-ink);
  }
  .visually-hidden {
    position: absolute;
    inline-size: 1px;
    block-size: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
  .setup h2 {
    font-size: 15px;
    font-weight: 600;
  }
</style>
