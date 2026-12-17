import { invoke } from "@tauri-apps/api/core";

export interface Settings {
  recording: {
    enabled: boolean;
    shortcut: string;
    durationSec: 15 | 30 | 60;
    quality: "high" | "max";
    fps: 30 | 60;
    systemAudio: boolean;
    mic: boolean;
    micDenoise: boolean;
  };
  app: { runInBackground: boolean | null; autostart: boolean };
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

export const getSettings = () => invoke<Settings>("settings_get");
export const updateSettings = (patch: Patch) => invoke<void>("settings_update", { patch });
export const getStatus = () => invoke<Status>("recorder_status");
export const saveClip = () => invoke<void>("recorder_save");
