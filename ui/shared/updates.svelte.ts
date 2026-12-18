import { listen } from "@tauri-apps/api/event";
import { checkUpdate, installUpdate, pendingUpdate } from "./api";
import type { UpdateInfo } from "./api";

type Phase = "idle" | "checking" | "latest" | "failed" | "available" | "downloading";

/** Versão nova: o Rust procura (no início e quando pedem); aqui só se mostra e se pede para instalar. */
export const updates = $state({
  phase: "idle" as Phase,
  info: undefined as UpdateInfo | undefined,
  percent: 0,
  error: "",
  /** Janela com as novidades e o botão de atualizar. */
  open: false,
});

let latestTimer = 0;

/** Liga os eventos e devolve como desligar. */
export function connectUpdates() {
  const listeners = [
    listen<UpdateInfo>("update-available", (e) => found(e.payload, true)),
    listen<number>("update-progress", (e) => (updates.percent = e.payload)),
  ];
  // Achada antes de a janela abrir: só acende o botão.
  Promise.all(listeners).then(async () => {
    const info = await pendingUpdate().catch(() => null);
    if (info && updates.phase === "idle") found(info, false);
  });
  return () => listeners.forEach((l) => l.then((stop) => stop()));
}

function found(info: UpdateInfo, show: boolean) {
  if (updates.phase === "downloading") return;
  updates.info = info;
  updates.phase = "available";
  updates.error = "";
  if (show) updates.open = true;
}

/** Botão da barra: com versão nova, mostra; sem, procura agora. */
export async function checkNow() {
  if (updates.phase === "available" || updates.phase === "downloading") {
    updates.open = true;
    return;
  }
  if (updates.phase === "checking") return;
  clearTimeout(latestTimer);
  updates.phase = "checking";
  try {
    const info = await checkUpdate();
    if (info) return found(info, true);
    updates.phase = "latest";
    // O "já está na mais recente" fica um tempo no botão e volta ao normal.
    latestTimer = window.setTimeout(() => updates.phase === "latest" && (updates.phase = "idle"), 5000);
  } catch (e) {
    updates.phase = "failed";
    updates.error = String(e);
  }
}

export async function install() {
  updates.phase = "downloading";
  updates.percent = 0;
  updates.error = "";
  try {
    // Se der certo, o app fecha aqui e o instalador abre a versão nova.
    await installUpdate();
  } catch (e) {
    updates.phase = "available";
    updates.error = String(e);
  }
}
