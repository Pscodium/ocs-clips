// Sincronia A/V de um clipe gravado com `av-clock.html` na tela: compara cada flash com o bipe dele.
// Uso: node sync.mjs <clipe.mp4> [x y]   (x y = um ponto dentro da janela do av-clock, padrão 400 400)
// Positivo = áudio atrasado em relação ao vídeo. Passa com todos dentro de ±60 ms.
import { execFileSync } from "node:child_process";

const [file, x = "400", y = "400"] = process.argv.slice(2);
const run = (exe, args) => execFileSync(exe, args, { maxBuffer: 1 << 28, stdio: ["ignore", "pipe", "ignore"] });

// Ignora o `pts_time` de quadro sem apresentação e usa os mesmos tempos que um player usaria.
const times = run("ffprobe", ["-v", "error", "-select_streams", "v", "-show_entries", "frame=pts_time", "-of", "csv=p=0", file])
  .toString()
  .split(/\s+/)
  .map((t) => parseFloat(t))
  .filter(Number.isFinite);
const luma = run("ffmpeg", ["-v", "error", "-i", file, "-vf", `crop=32:32:${x}:${y},scale=1:1,format=gray`, "-fps_mode", "passthrough", "-enc_time_base:v", "demux", "-f", "rawvideo", "-"]);
const flashes = times.filter((_, i) => i > 0 && luma[i] > 150 && luma[i - 1] < 100);

// `first_pts=0` preenche com silêncio o que faltar no começo; sem isso um atraso sumiria da medida.
const RATE = 48000;
const pcm = run("ffmpeg", ["-v", "error", "-i", file, "-vn", "-af", `aresample=${RATE}:async=1:first_pts=0`, "-ac", "1", "-f", "s16le", "-"]);
const samples = new Int16Array(pcm.buffer, pcm.byteOffset, pcm.length >> 1);
// Força do tom de 1 kHz em janelas de 10 ms, a cada 1 ms: outro som tocando no PC não confunde.
const WINDOW = RATE / 100;
const tone = [];
for (let start = 0; start + WINDOW <= samples.length; start += RATE / 1000) {
  let re = 0;
  let im = 0;
  for (let i = 0; i < WINDOW; i++) {
    const angle = (2 * Math.PI * 1000 * i) / RATE;
    re += samples[start + i] * Math.cos(angle);
    im += samples[start + i] * Math.sin(angle);
  }
  tone.push(Math.hypot(re, im));
}
// Metade da força = bipe cobrindo metade da janela: começou 5 ms depois do início dela.
const half = tone.toSorted((a, b) => b - a)[Math.min(200, tone.length - 1)] / 2;
const beeps = [];
for (let ms = 1; ms < tone.length; ms++) {
  if (tone[ms] > half && tone[ms - 1] <= half) {
    beeps.push((ms + 5) / 1000);
    ms += 500; // o bipe dura 80 ms e o próximo vem em 1 s
  }
}

const offsets = flashes
  .map((flash) => beeps.map((beep) => (beep - flash) * 1000).sort((a, b) => Math.abs(a) - Math.abs(b))[0])
  .filter((ms) => ms !== undefined && Math.abs(ms) < 400);
const worst = Math.max(...offsets.map(Math.abs));
const average = offsets.reduce((a, b) => a + b, 0) / offsets.length;
const pass = offsets.length >= 3 && worst <= 60;
console.log(JSON.stringify({ flashes: flashes.length, beeps: beeps.length, offsets_ms: offsets.map((ms) => +ms.toFixed(1)), average_ms: +average.toFixed(1), worst_ms: +worst.toFixed(1), pass }));
process.exit(pass ? 0 : 1);
