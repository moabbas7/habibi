// Typed wrappers for the Rust commands and events (app/src-tauri/src/lib.rs).

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export type StreamKind = "you" | "others";
export type Permission = "granted" | "denied" | "not_determined" | "restricted" | "unknown";

export interface Segment {
  id: number;
  stream: StreamKind;
  start_ms: number;
  end_ms: number;
  text: string;
  is_final: boolean;
}

export interface Notice {
  level: "error" | "warning" | "info";
  message: string;
  settings_url: string | null;
}

export interface Conversion {
  by: string;
  licence: string;
  url: string;
  commit: string;
}

export interface Credit {
  name: string;
  licence: string;
  credit: string;
  source_url: string;
  conversion: Conversion | null;
}

export interface AppInfo {
  version: string;
  meetings_dir: string;
  models_dir: string;
  credits: Credit[];
}

export interface Component {
  model_id: string;
  label: string;
  size_bytes: number;
  remaining_bytes: number;
  installed: boolean;
  licence: string;
  credit: string;
  conversion: Conversion | null;
}

export interface Pack {
  id: string;
  name: string;
  description: string;
  pick_components: boolean;
  components: Component[];
}

export interface Packs {
  packs: Pack[];
  vad_installed: boolean;
  vad_bytes: number;
  downloading: boolean;
  free_bytes: number | null;
  disk_margin_bytes: number;
}

export type Accuracy = "good" | "improving" | "not_measured";

export interface Language {
  id: string;
  name: string;
  native_name: string;
  pack: "en" | "indian" | "arabic";
  model_id: string;
  accuracy: Accuracy;
  text_lang: string;
  rtl: boolean;
  installed: boolean;
}

export interface Languages {
  languages: Language[];
  detect_available: boolean;
  detectable: string[];
  /** A language id, or "auto". */
  selected: string;
  output_script: string;
  vad_installed: boolean;
}

export interface LanguageChanged {
  id: string;
  detected: boolean;
}

export interface Progress {
  bytes_done: number;
  bytes_total: number;
}

export interface MemoryCheck {
  status: { available_bytes: number; total_bytes: number; pressure: string };
  warning: string | null;
}

export interface Started {
  meeting_id: string;
  notices: Notice[];
  mic: boolean;
  system_audio: boolean;
}

export interface MeetingSummary {
  id: string;
  title: string;
  started: string;
  duration_s: number | null;
  language: string;
  path: string;
}

export interface TranscriptLine {
  time: string;
  speaker: string;
  text: string;
}

export interface MeetingDetail {
  summary: MeetingSummary;
  lines: TranscriptLine[];
}

export const api = {
  appInfo: () => invoke<AppInfo>("app_info"),
  packs: () => invoke<Packs>("packs"),
  download: (modelIds: string[]) => invoke<void>("download", { modelIds }),
  removeModel: (modelId: string) => invoke<void>("remove_model", { modelId }),
  cancelDownload: () => invoke<void>("cancel_download"),
  languages: () => invoke<Languages>("get_languages"),
  setLanguage: (language: string) => invoke<void>("set_language", { language }),
  changeLanguage: (language: string) => invoke<void>("change_language", { language }),
  memoryCheck: () => invoke<MemoryCheck>("memory_check"),
  startRecording: (language: string) => invoke<Started>("start_recording", { language }),
  stopRecording: () => invoke<string>("stop_recording"),
  isRecording: () => invoke<boolean>("is_recording"),
  listMeetings: () => invoke<MeetingSummary[]>("list_meetings"),
  getMeeting: (id: string) => invoke<MeetingDetail>("get_meeting", { id }),
  openFolder: (id?: string) => invoke<void>("open_folder", { id: id ?? null }),
  openSettings: (url: string) => invoke<void>("open_settings", { url }),
};

export const events = {
  transcript: (f: (s: Segment) => void): Promise<UnlistenFn> =>
    listen<Segment>("transcript", (e) => f(e.payload)),
  notice: (f: (n: Notice) => void): Promise<UnlistenFn> =>
    listen<Notice>("notice", (e) => f(e.payload)),
  modelProgress: (f: (p: Progress) => void): Promise<UnlistenFn> =>
    listen<Progress>("model-progress", (e) => f(e.payload)),
  language: (f: (l: LanguageChanged) => void): Promise<UnlistenFn> =>
    listen<LanguageChanged>("language", (e) => f(e.payload)),
};

/** The short note shown when a language is selected whose accuracy is weak or unknown. */
export function accuracyNote(a: Accuracy): string | null {
  if (a === "improving") return "Accuracy is still improving for this language. Expect to correct parts of the transcript.";
  if (a === "not_measured") return "Accuracy for this language hasn't been measured yet.";
  return null;
}

export function formatBytes(n: number): string {
  return n >= 100_000_000 ? `${(n / 1e9).toFixed(1)} GB` : `${Math.round(n / 1e6)} MB`;
}

export function formatClock(ms: number): string {
  const s = Math.floor(ms / 1000);
  const hh = String(Math.floor(s / 3600)).padStart(2, "0");
  const mm = String(Math.floor((s / 60) % 60)).padStart(2, "0");
  const ss = String(s % 60).padStart(2, "0");
  return `${hh}:${mm}:${ss}`;
}

export function formatDuration(s: number | null): string {
  if (s == null) return "unfinished";
  if (s < 60) return `${s} s`;
  const m = Math.round(s / 60);
  return m < 60 ? `${m} min` : `${Math.floor(m / 60)} h ${m % 60} min`;
}

export function errorText(e: unknown): string {
  return typeof e === "string" ? e : e instanceof Error ? e.message : JSON.stringify(e);
}

/** A transcript line as the UI shows it, live or saved. */
export interface Line {
  key: string;
  time: string;
  speaker: string;
  text: string;
  interim?: boolean;
}

/** `lang` and direction for transcript text in a meeting language. */
export function textLang(languages: Language[], id: string | undefined): { lang: string; rtl: boolean } {
  const l = languages.find((x) => x.id === id);
  return l ? { lang: l.text_lang, rtl: l.rtl } : { lang: "", rtl: false };
}
