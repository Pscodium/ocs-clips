<script lang="ts">
  import { listMonitors } from "../shared/api";
  import type { Monitor } from "../shared/api";

  let { value, onpick }: { value: string | null; onpick: (id: string) => void } = $props();

  let monitors = $state.raw<Monitor[]>([]);
  const missing = $derived(value !== null && monitors.length > 0 && !monitors.some((m) => m.id === value));
  const selected = (m: Monitor) => (value === null || missing ? m.primary : m.id === value);

  // Desenha os monitores na posição em que estão na mesa.
  const area = $derived.by(() => {
    const left = Math.min(...monitors.map((m) => m.x));
    const top = Math.min(...monitors.map((m) => m.y));
    const width = Math.max(...monitors.map((m) => m.x + m.width)) - left;
    const height = Math.max(...monitors.map((m) => m.y + m.height)) - top;
    return { left, top, width, height };
  });
  const percent = (part: number, whole: number) => `${(part / whole) * 100}%`;

  async function load() {
    monitors = await listMonitors();
  }

  $effect(() => void load());
</script>

<svelte:window onfocus={load} />

<div class="picker">
  <div>Tela gravada<small>O que aparece nela vai para o clipe, seja qual for o programa aberto</small></div>
  {#if monitors.length}
    <div class="desk" style:aspect-ratio="{area.width} / {area.height}" style:--ratio={area.width / area.height}>
      {#each monitors as m (m.id)}
        <button
          aria-pressed={selected(m)}
          onclick={() => onpick(m.id)}
          style:left={percent(m.x - area.left, area.width)}
          style:top={percent(m.y - area.top, area.height)}
          style:width={percent(m.width, area.width)}
          style:height={percent(m.height, area.height)}
        >
          <span>
            <b>{m.name}</b>
            <small>{m.width}×{m.height}{m.primary ? ", principal" : ""}</small>
          </span>
        </button>
      {/each}
    </div>
  {/if}
  {#if missing}<small>O monitor escolhido está desconectado. Enquanto isso, o principal é gravado.</small>{/if}
</div>

<style>
  .picker {
    display: grid;
    gap: 14px;
    padding: 14px 16px 18px;
  }

  .desk {
    position: relative;
    justify-self: center;
    /* Cabe em 170 px de altura sem passar da largura da página. */
    width: min(100%, 170px * var(--ratio));
  }

  button {
    position: absolute;
    display: grid;
    place-items: center;
    padding: 4px;
    border: 3px solid transparent;
    border-radius: 10px;
    background: var(--bg) padding-box;
    overflow: hidden;
    font-size: 13px;
  }

  button:hover {
    background-color: var(--hover);
  }

  button[aria-pressed="true"] {
    background-color: var(--accent-soft);
    box-shadow: inset 0 0 0 2px var(--accent);
  }

  span b {
    display: block;
    font-weight: 600;
  }
</style>
