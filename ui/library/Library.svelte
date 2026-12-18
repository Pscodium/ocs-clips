<script lang="ts">
  import { untrack } from "svelte";
  import { listClips, openFolder, showClip, thumbUrl } from "../shared/api";
  import type { Clip, Settings, Status } from "../shared/api";
  import ConfirmRecycle from "../shared/ConfirmRecycle.svelte";
  import { formatDate, formatSize, formatTime, withoutExtension } from "../shared/format";
  import Icon from "../shared/Icon.svelte";
  import { attempt, store, update } from "../shared/store.svelte";

  let { settings, status, onopen }: { settings: Settings; status: Status; onopen: (name: string) => void } = $props();

  let clips = $state.raw<Clip[]>();
  let search = $state("");
  let recycling = $state("");
  const found = $derived(clips?.filter((c) => c.name.toLowerCase().includes(search.trim().toLowerCase())) ?? []);
  const total = $derived(clips?.reduce((sum, c) => sum + c.size, 0) ?? 0);

  async function load() {
    try {
      clips = await listClips();
    } catch (e) {
      clips ??= [];
      store.error = String(e);
    }
  }

  // Recarrega ao abrir, ao salvar um clipe e ao trocar de pasta.
  $effect(() => {
    void store.saved;
    void settings.folder;
    untrack(load);
  });
</script>

<!-- Os arquivos podem mudar pelo Explorador enquanto a janela está atrás. -->
<svelte:window onfocus={load} />

<div class="library">
  <header>
    <div>
      <h1>Clipes</h1>
      <small>
        {#if clips?.length}
          {clips.length} {clips.length === 1 ? "clipe" : "clipes"}, {formatSize(total)}
        {:else}
          {settings.folder}
        {/if}
      </small>
    </div>
    <div class="tools">
      {#if clips && clips.length > 6}
        <input type="search" placeholder="Buscar" aria-label="Buscar clipe" bind:value={search} />
      {/if}
      <button class="btn" onclick={() => attempt(openFolder)}><Icon name="folder" size={16} />Abrir pasta</button>
    </div>
  </header>

  {#if clips?.length === 0}
    <div class="empty">
      <Icon name="film" size={36} />
      <h2>Nenhum clipe ainda</h2>
      {#if status.phase === "off"}
        <p>
          Com a gravação ligada, {settings.recording.shortcut} salva os últimos {settings.recording.durationSec} segundos.
        </p>
        <button class="btn primary" onclick={() => update({ recording: { enabled: true } })}>Ligar a gravação</button>
      {:else}
        <p>Aperte {settings.recording.shortcut} para salvar os últimos {settings.recording.durationSec} segundos.</p>
      {/if}
    </div>
  {:else if clips && found.length === 0}
    <div class="empty"><p>Nenhum clipe com “{search}”.</p></div>
  {/if}

  <ul>
    {#each found as clip (clip.name)}
      {@const title = withoutExtension(clip.name)}
      <li class="card">
        <button class="thumb" onclick={() => onopen(clip.name)} aria-label="Abrir {title}">
          <Icon name="film" size={30} />
          <img
            src={thumbUrl(clip)}
            alt=""
            loading="lazy"
            onerror={(e) => ((e.currentTarget as HTMLElement).hidden = true)}
          />
          <span class="play"><Icon name="play" size={22} /></span>
          {#if clip.durationSec !== null}<span class="time">{formatTime(clip.durationSec)}</span>{/if}
          {#if clip.name === store.saved}<span class="new">Novo</span>{/if}
        </button>
        <div class="info">
          <div class="text">
            <b {title}>{title}</b>
            <small>{formatDate(clip.createdMs)} · {formatSize(clip.size)}</small>
          </div>
          <button
            class="icon-btn"
            title="Mostrar na pasta"
            aria-label="Mostrar {title} na pasta"
            onclick={() => attempt(() => showClip(clip.name))}
          >
            <Icon name="folder" size={17} />
          </button>
          <button
            class="icon-btn"
            title="Mover para a lixeira"
            aria-label="Mover {title} para a lixeira"
            onclick={() => (recycling = clip.name)}
          >
            <Icon name="trash" size={17} />
          </button>
        </div>
      </li>
    {/each}
  </ul>
</div>

{#if recycling}
  <ConfirmRecycle name={recycling} onclose={() => (recycling = "")} ondone={load} />
{/if}

<style>
  .library {
    padding: 28px 32px 40px;
  }

  header,
  .tools {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }

  header {
    margin-bottom: 20px;
  }

  ul {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(240px, 1fr));
    gap: 16px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    overflow: hidden;
  }

  li:hover {
    border-color: color-mix(in srgb, var(--accent) 60%, var(--border));
  }

  .thumb {
    position: relative;
    display: grid;
    place-items: center;
    width: 100%;
    aspect-ratio: 16 / 9;
    padding: 0;
    border: 0;
    background: #0b0b0d;
    color: #6d7078;
  }

  .thumb:focus-visible {
    outline-offset: -3px;
  }

  img {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .play {
    position: absolute;
    display: grid;
    place-items: center;
    width: 48px;
    height: 48px;
    border-radius: 50%;
    background: #000a;
    color: #fff;
    opacity: 0;
    transition: opacity 120ms;
  }

  .thumb:hover .play,
  .thumb:focus-visible .play {
    opacity: 1;
  }

  .time,
  .new {
    position: absolute;
    bottom: 8px;
    padding: 1px 7px;
    border-radius: 5px;
    font-size: 12px;
    font-variant-numeric: tabular-nums;
  }

  .time {
    right: 8px;
    background: #000b;
    color: #fff;
  }

  .new {
    left: 8px;
    background: var(--accent);
    color: var(--on-accent);
    font-weight: 600;
  }

  .info {
    display: flex;
    align-items: center;
    padding: 10px 8px 10px 14px;
  }

  .text {
    flex: 1;
    min-width: 0;
  }

  .text b,
  .text small {
    display: block;
    overflow: hidden;
    font-weight: 500;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .empty {
    display: grid;
    justify-items: center;
    gap: 12px;
    padding: 72px 20px;
    color: var(--muted);
    text-align: center;
  }

  .empty h2 {
    color: var(--fg);
  }
</style>
