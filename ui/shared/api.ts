import { invoke } from "@tauri-apps/api/core";

export interface Settings {
  recording: {
    enabled: boolean;
    shortcut: string;
    durationSec: 15 | 30 | 60;
    quality: "high" | "max";
    fps: 30 | 60;
    /** `null` = o principal do Windows. */
    monitor: string | null;
    systemAudio: boolean;
    mutedApps: string[];
    mic: boolean;
    micReturn: boolean;
    micGainDb: number;
    micDenoise: boolean;
    micDenoiseDb: number;
    micGate: boolean;
    micGateDb: number;
  };
  app: { runInBackground: boolean | null; autostart: boolean; savePopup: boolean };
  folder: string;
}

export interface Status {
  phase: "off" | "starting" | "recording" | "recovering" | "failed";
  detail: string | null;
  width: number;
  height: number;
  encoder: string | null;
  audioFailed: boolean;
  shortcutError: string | null;
}

export type Patch = {
  recording?: Partial<Settings["recording"]>;
  app?: Partial<Settings["app"]>;
};

export interface Monitor {
  id: string;
  name: string;
  x: number;
  y: number;
  width: number;
  height: number;
  primary: boolean;
}

export interface AudioApp {
  exe: string;
  name: string;
  active: boolean;
  muted: boolean;
}

export interface Clip {
  name: string;
  size: number;
  /** Quando foi salvo; um corte mantém a do clipe. */
  createdMs: number;
  modifiedMs: number;
  durationSec: number | null;
}

/** Do que o editor mostra: o original, se o clipe já for um corte. */
export interface ClipInfo {
  width: number;
  height: number;
  hasAudio: boolean;
  separateAudio: boolean;
  /** `null` = o clipe não é um corte. */
  edit: (Cut & { original: string }) | null;
}

/** Trecho do original e som que fica. */
export interface Cut {
  startSec: number;
  endSec: number;
  apps: boolean;
  mic: boolean;
}

export interface UpdateInfo {
  version: string;
  current: string;
  notes: string;
}

export const getSettings = () => invoke<Settings>("settings_get");
export const updateSettings = (patch: Patch) => invoke<void>("settings_update", { patch });
export const getStatus = () => invoke<Status>("recorder_status");
export const saveClip = () => invoke<void>("recorder_save");
export const getMicLevel = () => invoke<number>("mic_level");
export const listMonitors = () => invoke<Monitor[]>("monitors_list");
export const listAudioApps = () => invoke<AudioApp[]>("audio_apps_list");
export const pickFolder = () => invoke<void>("folder_pick");
export const openFolder = () => invoke<void>("folder_open");
export const listClips = () => invoke<Clip[]>("clips_list");
export const getClipInfo = (name: string) => invoke<ClipInfo>("clip_info", { name });
export const renameClip = (name: string, newName: string) => invoke<string>("clip_rename", { name, newName });
export const recycleClip = (name: string) => invoke<void>("clip_recycle", { name });
export const showClip = (name: string) => invoke<void>("clip_show", { name });
export const openClip = (name: string) => invoke<void>("clip_open", { name });
/** Troca o clipe pelo corte e guarda o original; o clipe inteiro com todo o som desfaz. */
export const editClip = (name: string, cut: Cut) => invoke<void>("clip_edit", { name, cut });
export const copyClip = (name: string, newName: string, cut: Cut) =>
  invoke<string>("clip_copy", { name, newName, cut });
export const pendingUpdate = () => invoke<UpdateInfo | null>("update_pending");
export const checkUpdate = () => invoke<UpdateInfo | null>("update_check");
export const installUpdate = () => invoke<void>("update_install");

/** Endereços servidos por `src-tauri/src/core/media.rs`. */
const MEDIA = "http://clip.localhost";
export type AudioPick = "mix" | "apps" | "mic";
export const videoUrl = (name: string, audio: AudioPick = "mix") =>
  `${MEDIA}/video/${encodeURIComponent(name)}?audio=${audio}`;
/** Original guardado de um clipe editado (`ClipInfo.edit.original`). */
export const originalUrl = (original: string, audio: AudioPick = "mix") =>
  `${MEDIA}/original/${encodeURIComponent(original)}?audio=${audio}`;
export const thumbUrl = (clip: Clip) => `${MEDIA}/thumb/${encodeURIComponent(clip.name)}?v=${clip.modifiedMs}`;
