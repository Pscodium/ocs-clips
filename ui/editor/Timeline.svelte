<script lang="ts">
  import { untrack } from "svelte";
  import { formatTime } from "../shared/format";

  let { src, duration, current, start, end, onseek, onstart, onend, onhold }: {
    /** Vídeo de onde saem as miniaturas. */
    src: string;
    duration: number;
    current: number;
    start: number;
    end: number;
    onseek: (to: number) => void;
    /** Devolvem o valor que valeu, já limitado. */
    onstart: (to: number) => number;
    onend: (to: number) => number;
    onhold: () => void;
  } = $props();

  type Part = "start" | "end" | "playhead";
  const FRAMES = 12;
  const GRAB_PX = 14;
  const STEP = 0.1;

  let bar: HTMLDivElement;
  let dragging = $state<Part>();
  const percent = (at: number) => `${(at / duration) * 100}%`;

  // Tira de miniaturas: um vídeo à parte pula pelos pontos e desenha cada um.
  $effect(() => untrack(drawFrames));
  function drawFrames() {
    const probe = document.createElement("video");
    const canvases = bar.querySelectorAll("canvas");
    let next = 0;
    const seekNext = () => (probe.currentTime = ((next + 0.5) / FRAMES) * duration);
    // Solta o decodificador sem esperar o coletor de lixo.
    const release = () => {
      probe.onseeked = probe.onloadeddata = null;
      probe.removeAttribute("src");
      probe.load();
    };
    probe.onloadeddata = seekNext;
    probe.onseeked = () => {
      const canvas = canvases[next++];
      const width = (canvas.height * probe.videoWidth) / Math.max(1, probe.videoHeight);
      canvas.getContext("2d")?.drawImage(probe, (canvas.width - width) / 2, 0, width, canvas.height);
      if (next < FRAMES) seekNext();
      else release();
    };
    probe.muted = true;
    probe.preload = "auto";
    probe.crossOrigin = "anonymous";
    probe.src = src;
    return release;
  }

  function move(part: Part, to: number) {
    onseek(part === "start" ? onstart(to) : part === "end" ? onend(to) : to);
  }

  function timeAt(x: number) {
    const box = bar.getBoundingClientRect();
    return Math.min(1, Math.max(0, (x - box.left) / box.width)) * duration;
  }

  function down(e: PointerEvent) {
    const box = bar.getBoundingClientRect();
    const distance = (at: number) => Math.abs(e.clientX - box.left - (at / duration) * box.width);
    const [toStart, toEnd] = [distance(start), distance(end)];
    dragging = Math.min(toStart, toEnd) > GRAB_PX ? "playhead" : toStart <= toEnd ? "start" : "end";
    bar.setPointerCapture(e.pointerId);
    onhold();
    move(dragging, timeAt(e.clientX));
  }

  function keydown(part: Part, at: number, e: KeyboardEvent) {
    const step = { ArrowLeft: -STEP, ArrowRight: STEP }[e.key];
    if (!step) return;
    e.preventDefault();
    onhold();
    move(part, at + step);
  }
</script>

{#snippet handle(part: "start" | "end", label: string, at: number)}
  <div
    class="handle {part}"
    style:left={percent(at)}
    role="slider"
    tabindex="0"
    aria-label={label}
    aria-valuemin={0}
    aria-valuemax={duration}
    aria-valuenow={at}
    aria-valuetext={formatTime(at, 1)}
    onkeydown={(e) => keydown(part, at, e)}
  ></div>
{/snippet}

<!-- O arrasto é do mouse; pelo teclado, cada alça recebe foco e setas. -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="timeline"
  class:dragging
  bind:this={bar}
  onpointerdown={down}
  onpointermove={(e) => dragging && move(dragging, timeAt(e.clientX))}
  onpointerup={() => (dragging = undefined)}
  onpointercancel={() => (dragging = undefined)}
>
  <div class="frames">
    {#each { length: FRAMES } as _, i (i)}<canvas width="160" height="90"></canvas>{/each}
  </div>
  <div class="off" style:left="0" style:width={percent(start)}></div>
  <div class="off" style:left={percent(end)} style:right="0"></div>
  <div class="kept" style:left={percent(start)} style:width={percent(end - start)}></div>
  {@render handle("start", "Início do corte", start)}
  {@render handle("end", "Fim do corte", end)}
  <div class="playhead" style:left={percent(current)}></div>
</div>

<style>
  .timeline {
    position: relative;
    height: 60px;
    margin: 0 12px;
    cursor: pointer;
    touch-action: none;
  }

  .dragging {
    cursor: ew-resize;
  }

  .frames {
    display: flex;
    height: 100%;
    background: #000;
    overflow: hidden;
  }

  canvas {
    flex: 1;
    min-width: 0;
    height: 100%;
    object-fit: cover;
  }

  .off,
  .kept,
  .playhead,
  .handle {
    position: absolute;
    top: 0;
    bottom: 0;
  }

  .off {
    background: color-mix(in srgb, var(--bg) 78%, transparent);
  }

  .kept {
    border-block: 3px solid var(--accent);
    pointer-events: none;
  }

  .handle {
    width: 12px;
    background: var(--accent);
    cursor: ew-resize;
  }

  .handle::after {
    content: "";
    position: absolute;
    inset: 20px 5px;
    background: var(--on-accent);
  }

  .start {
    border-radius: 6px 0 0 6px;
    transform: translateX(-100%);
  }

  .end {
    border-radius: 0 6px 6px 0;
  }

  .playhead {
    width: 2px;
    margin-left: -1px;
    background: #fff;
    box-shadow: 0 0 0 1px #0008;
    pointer-events: none;
  }
</style>
