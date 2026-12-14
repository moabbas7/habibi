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

export interface Credit {
  name: string;
  licence: string;
  credit: string;
}

export interface AppInfo {
  version: string;
  meetings_dir: string;
  models_dir: string;
  credits: Credit[];
}

export interface ModelStatus {
  installed: boolean;
  remaining_bytes: number;
  total_bytes: number;
  downloading: boolean;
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
  modelStatus: () => invoke<ModelStatus>("model_status"),
  downloadModels: () => invoke<void>("download_models"),
  cancelDownload: () => invoke<void>("cancel_download"),
  memoryCheck: () => invoke<MemoryCheck>("memory_check"),
  startRecording: () => invoke<Started>("start_recording"),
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
};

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
