export type Source = "youTube" | "soundCloud" | "local";
export type Input = { kind: "remote" | "local"; value: string };
export type Mode = "audio" | "video" | "both";
export type Format = "original" | "mp3" | "m4a" | "opus" | "flac" | "wav" | "mp4" | "mkv" | "webm";
export type AudioCodec = "auto" | "copy" | "mp3" | "aac" | "opus" | "flac" | "pcm";
export type VideoCodec = "copy" | "h264" | "h265" | "vp9" | "av1";
export type Phase = "queued" | "preparing" | "downloading" | "converting" | "saving" | "completed" | "failed" | "cancelled" | "interrupted";
export type Page = "downloader" | "queue" | "history" | "presets" | "settings";

export interface Metadata {
  title: string;
  artist: string;
  album: string;
  date: string;
  sourceUrl: string;
  artwork: string;
}

export interface MediaFormat {
  id: string;
  extension: string;
  description: string;
  width: number | null;
  height: number | null;
  audioCodec: string | null;
  videoCodec: string | null;
  audioBitrate: number | null;
  sampleRate: number | null;
  size: number | null;
}

export interface Media {
  input: Input;
  source: Source;
  metadata: Metadata;
  duration: number | null;
  formats: MediaFormat[];
}

export interface Inspection {
  title: string;
  playlist: boolean;
  items: Media[];
  unavailable: number;
}

export interface ResultDetails {
  media: Media;
  cover: number[] | null;
  cover_error: string | null;
}

export interface Output {
  mode: Mode;
  format: Format;
  audioCodec: AudioCodec;
  videoCodec: VideoCodec;
  bitrate: number | null;
  sampleRate: number | null;
  pcmBits: number;
  height: number | null;
  metadata: boolean;
  cover: boolean;
  destination: string;
  filename: string;
}

export interface TaskRequest {
  media: Media;
  output: Output;
  editedMetadata: Metadata | null;
}

export interface Job {
  id: string;
  title: string;
  artist: string;
  source: Source;
  format: Format;
  phase: Phase;
  percent: number | null;
  bytes: number | null;
  total: number | null;
  speed: number | null;
  eta: number | null;
  outputPath: string | null;
  message: string | null;
  warnings: string[];
  created: number;
  finished: number | null;
}

export interface Preset {
  id: string;
  name: string;
  description: string;
  builtin: boolean;
  output: Output;
}

export interface Settings {
  theme: "light" | "dark" | "system";
  parallel: number;
  clipboard: boolean;
  notifications: boolean;
  tray: boolean;
  automaticUpdates: boolean;
  destination: string;
  filename: string;
}

export interface Snapshot {
  queue: Job[];
  presets: Preset[];
  settings: Settings;
  dataPath: string;
  version: string;
}

export interface EngineStatus {
  ready: boolean;
  current: string;
  latest: string | null;
  rollback: boolean;
  detail: string | null;
}

export type QueueEvent =
  | { event: "job"; data: Job }
  | { event: "resultUpdated"; data: Job }
  | { event: "log"; data: string }
  | { event: "problem"; data: string };
