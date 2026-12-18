<script lang="ts">
  import { copyClip, editClip, getClipInfo, openClip, originalUrl, renameClip, showClip, videoUrl } from "../shared/api";
  import type { AudioPick, ClipInfo, Cut } from "../shared/api";
  import ConfirmRecycle from "../shared/ConfirmRecycle.svelte";
  import { formatTime, withoutExtension } from "../shared/format";
  import Icon from "../shared/Icon.svelte";
  import { attempt } from "../shared/store.svelte";
  import Switch from "../shared/Switch.svelte";
  import Timeline from "./Timeline.svelte";

  let { name, onclose, onopen }: { name: string; onclose: () => void; onopen: (name: string) => void } = $props();

  const MIN_LENGTH = 0.5;
  /** Diferença que não conta como mudança. */
  const SLACK = 0.05;
  // Cada clipe tem o seu editor (`{#key}` em App): o nome não muda durante a vida dele.
  // svelte-ignore state_referenced_locally
  const originalTitle = withoutExtension(name);

  let video = $state<HTMLVideoElement>();
  let info = $state.raw<ClipInfo>();
  let duration = $state(0);
  let current = $state(0);
  let start = $state(0);
  let end = $state(0);
  let playing = $state(false);
  let volume = $state(1);
  let apps = $state(true);
  let mic = $state(true);
  let title = $state(originalTitle);
  /** O que está salvo agora: comparar com ele diz se há o que salvar. */
  let saved = $state.raw<Cut>();
  let saving = $state(false);
  let message = $state("");
  let copied = $state("");
  let recycling = $state(false);

  const track = $derived<AudioPick>(!info?.separateAudio || apps === mic ? "mix" : apps ? "apps" : "mic");
  // Um corte mostra o original inteiro, com o que ficou de fora apagado na linha do tempo.
  const source = (audio: AudioPick) => (info?.edit ? originalUrl(info.edit.original, audio) : videoUrl(name, audio));
  const url = $derived(info ? source(track) : undefined);
  const cut = $derived<Cut>({ startSec: start, endSec: end, apps, mic });
  const whole = $derived(start <= SLACK && end >= duration - SLACK && (!info?.hasAudio || (apps && mic)));
  const changed = $derived(
    !!saved &&
      (Math.abs(start - saved.startSec) > SLACK ||
        Math.abs(end - saved.endSec) > SLACK ||
        (!!info?.hasAudio && (apps !== saved.apps || mic !== saved.mic))),
  );

  $effect(() => {
    attempt(() => getClipInfo(name)).then((found) => {
      if (!found) return;
      info = found;
      if (found.edit) ({ startSec: start, endSec: end, apps, mic } = found.edit);
    });
  });

  // Trocar de faixa (ou de arquivo, depois de salvar) troca o endereço do vídeo: volta para onde estava.
  let resume: { at: number; playing: boolean } | undefined;
  function pickAudio(next: { apps?: boolean; mic?: boolean }) {
    resume = { at: current, playing };
    apps = next.apps ?? apps;
    mic = next.mic ?? mic;
    clearMessages();
  }

  function loaded() {
    if (!video) return;
    if (!duration) {
      duration = video.duration;
      end = info?.edit ? Math.min(end, duration) : duration;
      saved = info?.edit ? { ...cut } : { startSec: 0, endSec: duration, apps: true, mic: true };
      seek(start);
    } else if (resume) {
      video.currentTime = resume.at;
      if (resume.playing) void video.play();
    }
    resume = undefined;
  }

  // Cursor suave, repetindo só o trecho escolhido.
  $effect(() => {
    if (!playing) return;
    let frame = requestAnimationFrame(function tick() {
      if (video && !video.seeking) {
        if (video.currentTime >= end) video.currentTime = start;
        current = video.currentTime;
      }
      frame = requestAnimationFrame(tick);
    });
    return () => cancelAnimationFrame(frame);
  });

  function seek(to: number) {
    current = Math.min(duration, Math.max(0, to));
    if (video) video.currentTime = current;
  }

  function togglePlay() {
    if (!video) return;
    if (!video.paused) return video.pause();
    if (current < start || current >= end - 0.05) seek(start);
    void video.play();
  }

  function clearMessages() {
    message = copied = "";
  }

  function setStart(to: number) {
    start = Math.max(0, Math.min(to, end - MIN_LENGTH));
    clearMessages();
    return start;
  }

  function setEnd(to: number) {
    end = Math.min(duration, Math.max(to, start + MIN_LENGTH));
    clearMessages();
    return end;
  }

  function keydown(e: KeyboardEvent) {
    const target = e.target as HTMLElement;
    if (recycling || e.ctrlKey || e.altKey || target.matches("input[type=text], dialog *")) return;
    const free = !target.matches("button, input, [role=slider]");
    if (e.key === "Escape") onclose();
    else if (e.key === " " && free) togglePlay();
    else if (e.key === "ArrowLeft" && free) seek(current - 1);
    else if (e.key === "ArrowRight" && free) seek(current + 1);
    else if (e.key.toLowerCase() === "i") setStart(current);
    else if (e.key.toLowerCase() === "o") setEnd(current);
    else return;
    e.preventDefault();
  }

  async function rename() {
    const wanted = title.trim();
    if (wanted && wanted !== originalTitle) {
      const renamed = await attempt(() => renameClip(name, wanted));
      if (renamed) return onopen(renamed);
    }
    title = originalTitle;
  }

  /** Troca o clipe pelo corte. O trecho inteiro com todo o som desfaz a edição. */
  async function save(next: Cut = cut) {
    video?.pause();
    saving = true;
    const undo = !!info?.edit && next.startSec <= SLACK && next.endSec >= duration - SLACK && next.apps && next.mic;
    const ok = await attempt(async () => (await editClip(name, next), true));
    // O arquivo do clipe mudou: o vídeo passa a vir do original guardado (ou de volta do clipe).
    const found = ok && (await attempt(() => getClipInfo(name)));
    if (found) {
      resume = { at: current, playing: false };
      ({ startSec: start, endSec: end, apps, mic } = next);
      info = found;
      saved = { ...next };
      message = undo ? "Corte desfeito: o clipe voltou a ser o original." : "Salvo. O clipe agora é este corte.";
    }
    saving = false;
  }

  async function copy() {
    video?.pause();
    saving = true;
    copied = (await attempt(() => copyClip(name, `${originalTitle} (corte)`, cut))) ?? "";
    message = "";
    saving = false;
  }
</script>

<svelte:window onkeydown={keydown} />

<div class="editor">
  <header>
    <button class="icon-btn" title="Voltar (Esc)" aria-label="Voltar para os clipes" onclick={onclose}>
      <Icon name="back" />
    </button>
    <input
      class="title"
      type="text"
      aria-label="Nome do clipe"
      title="Clique para renomear"
      maxlength="120"
      spellcheck="false"
      bind:value={title}
      onblur={rename}
      onkeydown={(e) => {
        if (e.key === "Escape") title = originalTitle;
        if (e.key === "Escape" || e.key === "Enter") e.currentTarget.blur();
      }}
    />
    <button
      class="icon-btn"
      title="Abrir no player do Windows"
      aria-label="Abrir no player do Windows"
      onclick={() => attempt(() => openClip(name))}
    >
      <Icon name="external" />
    </button>
    <button
      class="icon-btn"
      title="Mostrar na pasta"
      aria-label="Mostrar na pasta"
      onclick={() => attempt(() => showClip(name))}
    >
      <Icon name="folder" />
    </button>
    <button
      class="icon-btn"
      title="Mover para a lixeira"
      aria-label="Mover para a lixeira"
      onclick={() => (recycling = true)}
    >
      <Icon name="trash" />
    </button>
  </header>

  <!-- Com o mouse é um atalho; pelo teclado há o botão e a barra de espaço. -->
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="stage" onclick={togglePlay}>
    {#if url}
      <!-- svelte-ignore a11y_media_has_caption -->
      <video
        bind:this={video}
        src={url}
        preload="auto"
        muted={!apps && !mic}
        bind:volume
        onloadedmetadata={loaded}
        onplay={() => (playing = true)}
        onpause={() => (playing = false)}
        onended={() => {
          seek(start);
          void video?.play();
        }}
      ></video>
    {/if}
    {#if !playing}<span class="big"><Icon name="play" size={30} /></span>{/if}
  </div>

  <div class="controls">
    <button
      class="icon-btn"
      title="Tocar ou pausar (espaço)"
      aria-label={playing ? "Pausar" : "Tocar"}
      onclick={togglePlay}
    >
      <Icon name={playing ? "pause" : "play"} />
    </button>
    <span>{formatTime(current, 1)} / {formatTime(duration, 1)}</span>
    <span class="volume" title="Só muda a prévia">
      <Icon name="volume" size={16} />
      <input type="range" min="0" max="1" step="0.01" aria-label="Volume da prévia" bind:value={volume} />
    </span>
    <span class="range">
      <Icon name="scissors" size={16} />
      {formatTime(start, 1)} a {formatTime(end, 1)} <b>({formatTime(end - start, 1)})</b>
    </span>
  </div>

  <div class="strip">
    {#if duration}
      <Timeline
        src={source("mix")}
        {duration}
        {current}
        {start}
        {end}
        onseek={seek}
        onstart={setStart}
        onend={setEnd}
        onhold={() => video?.pause()}
      />
    {/if}
  </div>

  <div class="bottom">
    <section class="card tracks" aria-label="Som do clipe">
      {#if info?.separateAudio}
        <div>
          <Icon name="volume" /><span>Programas</span>
          <Switch label="Som dos programas no clipe" checked={apps} onchange={(on) => pickAudio({ apps: on })} />
        </div>
        <div>
          <Icon name="mic" /><span>Microfone</span>
          <Switch label="Microfone no clipe" checked={mic} onchange={(on) => pickAudio({ mic: on })} />
        </div>
      {:else if info?.hasAudio}
        <div>
          <Icon name="volume" /><span>Som<small>Este clipe tem uma faixa só</small></span>
          <Switch label="Som no clipe" checked={apps} onchange={(on) => pickAudio({ apps: on, mic: on })} />
        </div>
      {:else if info}
        <div><Icon name="volume" /><span>Este clipe não tem som</span></div>
      {/if}
    </section>

    <section class="save">
      <div class="buttons">
        {#if info?.edit}
          <button
            class="btn"
            title="O clipe volta a ser o original inteiro"
            disabled={saving}
            onclick={() => save({ startSec: 0, endSec: duration, apps: true, mic: true })}
          >
            <Icon name="undo" size={16} />Desfazer corte
          </button>
        {/if}
        <button
          class="btn"
          title="Salva o trecho como outro clipe; este fica como está"
          disabled={!duration || saving || whole}
          onclick={copy}
        >
          <Icon name="copy" size={16} />Salvar cópia
        </button>
        <button class="btn primary" disabled={!duration || saving || !changed} onclick={() => save()}>
          {saving ? "Salvando…" : "Salvar"}
        </button>
      </div>
      <small role="status">
        {#if copied}
          Cópia salva como {withoutExtension(copied)}.
          <button class="link" onclick={() => onopen(copied)}>Abrir</button>
          <button class="link" onclick={() => attempt(() => showClip(copied))}>Mostrar na pasta</button>
        {:else if message}
          {message}
        {:else if info?.edit}
          Este clipe é um corte: o original aparece inteiro e o que ficou de fora está apagado. Ajuste as pontas
          e salve de novo, ou desfaça o corte.
        {:else}
          Arraste as pontas para cortar ou desligue um som. Salvar troca o clipe pelo corte; o original fica
          guardado, e dá para ajustar ou desfazer depois. Teclas I e O marcam início e fim.
        {/if}
      </small>
    </section>
  </div>
</div>

{#if recycling}
  <ConfirmRecycle {name} onclose={() => (recycling = false)} ondone={onclose} />
{/if}

<style>
  .editor {
    display: flex;
    flex-direction: column;
    gap: 12px;
    height: 100%;
    min-height: 480px;
    padding: 14px 20px 20px;
  }

  header {
    display: flex;
    align-items: center;
    gap: 4px;
  }

  .title {
    flex: 1;
    min-width: 0;
    border-color: transparent;
    background: transparent;
    font-size: 16px;
    font-weight: 600;
    text-overflow: ellipsis;
  }

  .title:hover,
  .title:focus {
    border-color: var(--border);
    background: var(--surface);
  }

  .stage {
    position: relative;
    display: grid;
    place-items: center;
    flex: 1;
    min-height: 120px;
    border-radius: var(--radius);
    background: #000;
    overflow: hidden;
  }

  video {
    position: absolute;
    width: 100%;
    height: 100%;
    object-fit: contain;
  }

  .big {
    position: relative;
    display: grid;
    place-items: center;
    width: 68px;
    height: 68px;
    border-radius: 50%;
    background: #000a;
    color: #fff;
  }

  .controls,
  .volume,
  .range {
    display: flex;
    align-items: center;
    gap: 10px;
    font-variant-numeric: tabular-nums;
  }

  .volume input {
    width: 90px;
  }

  .range {
    margin-left: auto;
    color: var(--muted);
  }

  .range b {
    color: var(--fg);
  }

  .strip {
    flex: none;
    height: 60px;
  }

  .bottom {
    display: grid;
    grid-template-columns: minmax(220px, 1fr) 2fr;
    gap: 16px;
  }

  .tracks {
    display: grid;
    align-content: center;
    min-height: 94px;
    padding: 4px 14px;
  }

  .tracks div {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 42px;
  }

  .tracks span {
    flex: 1;
  }

  .save {
    display: grid;
    align-content: center;
    gap: 8px;
  }

  .buttons {
    display: flex;
    justify-content: flex-end;
    flex-wrap: wrap;
    gap: 8px;
  }

  .save small {
    min-height: 36px;
    overflow-wrap: anywhere;
  }

  .link {
    padding: 0 4px;
    border: 0;
    background: none;
    color: var(--accent);
    text-decoration: underline;
  }
</style>
