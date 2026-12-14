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
  /** The original file name, for an imported meeting. */
  imported_from: string | null;
  disk_bytes: number;
  told_no_upload: boolean;
}

export interface TranscriptLine {
  time: string;
  speaker: string;
  text: string;
}

export type NotesLanguage = "english" | "meeting";

export interface NoteItem {
  text: string;
  owner?: string | null;
  due?: string | null;
  /** Indexes of the cited transcript lines (0-based). */
  lines: number[];
  /** The cited lines' timestamps. */
  times: string[];
  /** What the fact check removed or could not verify. */
  flags: string[];
}

export interface Notes {
  summary: string;
  summary_flags: string[];
  decisions: NoteItem[];
  action_items: NoteItem[];
  meta: { engine: string; on_device: boolean; language: NotesLanguage; text_lang: string; generated: string };
}

export interface MeetingDetail {
  summary: MeetingSummary;
  lines: TranscriptLine[];
  notes: Notes | null;
}

export type Provider = "anthropic" | "openai";

export interface CloudConfig {
  provider: Provider;
  base_url: string;
  model: string;
}

export interface NotesSettings {
  language: NotesLanguage;
  local_model: string;
  auto_after_recording: boolean;
  cloud: CloudConfig | null;
  cloud_trusted: string[];
}

export interface NotesSettingsView {
  settings: NotesSettings;
  has_key: boolean;
  models: { id: string; name: string; installed: boolean }[];
  anthropic_default: CloudConfig;
  openai_default_base: string;
  running: string | null;
}

export interface Preview {
  service_id: string;
  service_name: string;
  url: string;
  model: string;
  /** The request body exactly as it will be sent. */
  body: string;
  bytes: number;
  token: string;
  /** The user told this meeting's participants nothing would be uploaded. */
  told_no_upload: boolean;
}

export interface FileInfo {
  file_name: string;
  duration_s: number | null;
}

export interface ImportProgress {
  done_s: number;
  total_s: number | null;
}

export interface ImportDone {
  meeting_id: string | null;
  error: string | null;
  cancelled: boolean;
}

export type AudioStorage = "compressed" | "wav" | "delete";
export type ConsentLanguage = "en" | "ar" | "hi";

export interface ConsentSettings {
  remind_on_start: boolean;
  language: ConsentLanguage;
  custom: Partial<Record<ConsentLanguage, string>>;
}

export interface GeneralSettings {
  consent: ConsentSettings;
  audio_storage: AudioStorage;
  cloud_ready: boolean;
  defaults: { language: ConsentLanguage; name: string; text: string }[];
}

export interface ConsentMessage {
  language: ConsentLanguage;
  text: string;
  custom: boolean;
  promises_no_upload: boolean;
}

export type NotesStage =
  | { stage: "unloading" }
  | { stage: "loading" }
  | { stage: "writing"; part: number; parts: number; tokens: number }
  | { stage: "combining" }
  | { stage: "checking" };

export type NotesProgress = NotesStage & { meeting_id: string };

export interface NotesDone {
  meeting_id: string;
  error: string | null;
  cancelled: boolean;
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
  notesSettings: () => invoke<NotesSettingsView>("notes_settings"),
  setNotesSettings: (settings: NotesSettings) => invoke<NotesSettingsView>("set_notes_settings", { settings }),
  setCloudKey: (key: string) => invoke<NotesSettingsView>("set_cloud_key", { key }),
  removeCloudKey: () => invoke<NotesSettingsView>("remove_cloud_key"),
  notesPreview: (meetingId: string, language: NotesLanguage) =>
    invoke<Preview>("notes_preview", { meetingId, language }),
  generateNotes: (
    meetingId: string,
    engine: "local" | "cloud",
    language: NotesLanguage,
    consentToken: string | null = null,
    dontAskAgain = false,
  ) => invoke<void>("generate_notes", { meetingId, engine, language, consentToken, dontAskAgain }),
  cancelNotes: () => invoke<void>("cancel_notes"),
  chooseImportFile: () => invoke<string | null>("choose_import_file"),
  inspectImport: (path: string) => invoke<FileInfo>("inspect_import", { path }),
  startImport: (path: string, language: string) => invoke<void>("start_import", { path, language }),
  cancelImport: () => invoke<void>("cancel_import"),
  generalSettings: () => invoke<GeneralSettings>("general_settings"),
  setGeneralSettings: (consent: ConsentSettings, audioStorage: AudioStorage) =>
    invoke<GeneralSettings>("set_general_settings", { consent, audioStorage }),
  consentMessage: (language: ConsentLanguage) => invoke<ConsentMessage>("consent_message", { language }),
  copyConsent: (language: ConsentLanguage) => invoke<ConsentMessage>("copy_consent", { language }),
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
  notesProgress: (f: (p: NotesProgress) => void): Promise<UnlistenFn> =>
    listen<NotesProgress>("notes-progress", (e) => f(e.payload)),
  notesDone: (f: (d: NotesDone) => void): Promise<UnlistenFn> =>
    listen<NotesDone>("notes-done", (e) => f(e.payload)),
  importProgress: (f: (p: ImportProgress) => void): Promise<UnlistenFn> =>
    listen<ImportProgress>("import-progress", (e) => f(e.payload)),
  importDone: (f: (d: ImportDone) => void): Promise<UnlistenFn> =>
    listen<ImportDone>("import-done", (e) => f(e.payload)),
  menuImport: (f: () => void): Promise<UnlistenFn> => listen("menu-import", () => f()),
  meetingsChanged: (f: () => void): Promise<UnlistenFn> => listen("meetings-changed", () => f()),
};

/** "1:23" or "1:02:03". */
export function formatSeconds(s: number): string {
  const t = Math.floor(s);
  const h = Math.floor(t / 3600);
  const m = Math.floor((t / 60) % 60);
  const ss = String(t % 60).padStart(2, "0");
  return h ? `${h}:${String(m).padStart(2, "0")}:${ss}` : `${m}:${ss}`;
}

/** Disk use, down to kilobytes for small meetings. */
export function formatDisk(n: number): string {
  if (n < 1_000_000) return `${Math.max(1, Math.round(n / 1000))} KB`;
  return n >= 1e9 ? `${(n / 1e9).toFixed(1)} GB` : `${(n / 1e6).toFixed(1)} MB`;
}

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
