// The showcase: Habibi's real interface with a mocked backend and fictional
// sample data, for the README images and video. Development only: it is a
// separate Vite entry (vite.showcase.config.ts) and never part of the app.

import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import type { InvokeArgs } from "@tauri-apps/api/core";
import type { Segment, Started } from "../src/lib/api";
import * as data from "./data";

const params = new URLSearchParams(location.search);
const remind = params.get("remind") === "1";
const withImported = params.get("imported") === "1";

let recording = false;

function handler(cmd: string, payload?: InvokeArgs): unknown {
  const args = payload as Record<string, unknown> | undefined;
  switch (cmd) {
    case "app_info":
      return data.appInfo;
    case "packs":
      return data.packs;
    case "get_languages":
      return data.languages;
    case "notes_settings":
      return data.notesSettings;
    case "general_settings":
      return data.generalSettings(remind);
    case "memory_check":
      return { status: { available_bytes: 3.1e9, total_bytes: 8.6e9, pressure: "normal" }, warning: null };
    case "list_meetings":
      return [
        ...(recording ? [data.liveMeeting] : []),
        ...Object.values(data.meetings).map((m) => m.summary),
        ...(withImported ? [data.importedMeeting.summary] : []),
      ];
    case "get_meeting":
      return String(args?.id) === data.importedMeeting.summary.id ? data.importedMeeting : data.meetings[String(args?.id)];
    case "start_recording": {
      recording = true;
      const started: Started = { meeting_id: data.liveMeeting.id, notices: [], mic: true, system_audio: true };
      return started;
    }
    case "is_recording":
      return recording;
    case "consent_message":
    case "copy_consent": {
      const language = String(args?.language ?? "en") as keyof typeof data.consentTexts;
      return { language, text: data.consentTexts[language], custom: false, promises_no_upload: false };
    }
    default:
      // Everything else (set_language, open_folder, …) does nothing here.
      return null;
  }
}

mockWindows("main");
mockIPC(handler, { shouldMockEvents: true });

const { emit } = await import("@tauri-apps/api/event");

// Live transcript playback: what has been said by `ms` into the recording.
// A line grows a word at a time as an interim (grey) line, then turns final.
const WORD_MS = 190;
const sent = new Map<number, string>();
async function liveAt(ms: number) {
  for (const [i, l] of data.liveScript.entries()) {
    if (ms < l.start) continue;
    const words = l.text.split(" ");
    const shown = Math.min(words.length, 1 + Math.floor((ms - l.start) / WORD_MS));
    const final = ms >= l.start + words.length * WORD_MS + 500;
    const text = words.slice(0, shown).join(" ");
    const key = `${text}|${final}`;
    if (sent.get(i) === key) continue;
    sent.set(i, key);
    const seg: Segment = { id: i, stream: l.stream, start_ms: l.start, end_ms: l.start + words.length * WORD_MS, text, is_final: final };
    await emit("transcript", seg);
  }
}

declare global {
  interface Window {
    showcase: { emit: typeof emit; liveAt: typeof liveAt; meetings: typeof data.MEETING; ready: boolean };
  }
}
window.showcase = { emit, liveAt, meetings: data.MEETING, ready: false };

await import("../src/fonts");
await import("../src/styles.css");
const { applyLocale } = await import("../src/lib/locale");
const { mount } = await import("svelte");
const { default: App } = await import("../src/App.svelte");

applyLocale();
const target = document.getElementById("app");
if (!target) throw new Error("missing #app");
mount(App, { target });
await document.fonts.ready;
window.showcase.ready = true;
