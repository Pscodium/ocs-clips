export const withoutExtension = (name: string) => name.replace(/\.mp4$/i, "");

export const formatSize = (bytes: number) =>
  bytes >= 1e6 ? `${(bytes / 1e6).toFixed(0)} MB` : `${Math.max(1, Math.round(bytes / 1e3))} KB`;

/** `1:05` ou, com décimos, `1:05.3`. */
export function formatTime(seconds: number, decimals = 0) {
  const scale = 10 ** decimals;
  const total = Math.round(Math.max(0, seconds) * scale) / scale;
  const minutes = Math.floor(total / 60);
  return `${minutes}:${(total - minutes * 60).toFixed(decimals).padStart(decimals ? 3 + decimals : 2, "0")}`;
}

export function formatDate(ms: number) {
  const date = new Date(ms);
  const time = date.toLocaleTimeString("pt-BR", { hour: "2-digit", minute: "2-digit" });
  const midnight = new Date().setHours(0, 0, 0, 0);
  if (ms >= midnight) return `Hoje, ${time}`;
  if (ms >= midnight - 86_400_000) return `Ontem, ${time}`;
  const year = date.getFullYear() === new Date().getFullYear() ? undefined : "numeric";
  return `${date.toLocaleDateString("pt-BR", { day: "numeric", month: "short", year })}, ${time}`;
}
