import { listen } from "@tauri-apps/api/event";
import { getSettings, getStatus, updateSettings } from "./api";
import type { Patch, Settings, Status } from "./api";

/** Espelho do que o app está usando. Quem manda é o Rust: aqui só se lê e se pede mudança. */
export const store = $state({
  settings: undefined as Settings | undefined,
  status: undefined as Status | undefined,
  error: "",
  /** Último clipe salvo com a janela aberta. */
  saved: "",
  /** Último aviso de salvamento, para o balão da janela. Muda a cada salvamento, mesmo repetido. */
  notice: undefined as { ok: boolean; text: string; at: number } | undefined,
});

async function load() {
  store.settings = await getSettings();
}

/** Liga os eventos e devolve como desligar. */
export function connect() {
  const listeners = [
    listen("settings-changed", load),
    listen<Status>("recorder-state", (e) => (store.status = e.payload)),
    listen<string>("clip-saved", (e) => {
      store.saved = e.payload;
      store.notice = { ok: true, text: e.payload, at: Date.now() };
    }),
    listen<string>("clip-failed", (e) => (store.notice = { ok: false, text: e.payload, at: Date.now() })),
  ];
  // Só lê depois de estar ouvindo, para não perder uma mudança no meio.
  Promise.all(listeners).then(async () => {
    store.status = await getStatus();
    await load();
  });
  return () => listeners.forEach((l) => l.then((stop) => stop()));
}

/** Mostra o erro no topo da janela em vez de lançar. */
export async function attempt<T>(action: () => Promise<T>): Promise<T | undefined> {
  store.error = "";
  try {
    return await action();
  } catch (e) {
    store.error = String(e);
  }
}

export const update = (patch: Patch) => attempt(() => updateSettings(patch));

/** Repete enquanto a janela está visível, sem acumular chamadas. Devolve como parar. */
export function whileVisible(action: () => Promise<unknown>, everyMs: number) {
  let timer = 0;
  let stopped = false;
  async function run() {
    clearTimeout(timer);
    if (stopped || document.hidden) return;
    await action().catch(() => {});
    clearTimeout(timer);
    if (!stopped) timer = window.setTimeout(run, everyMs);
  }
  document.addEventListener("visibilitychange", run);
  run();
  return () => {
    stopped = true;
    clearTimeout(timer);
    document.removeEventListener("visibilitychange", run);
  };
}
