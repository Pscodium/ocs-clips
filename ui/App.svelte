<script lang="ts">
  import { saveClip } from "./shared/api";
  import type { Status } from "./shared/api";
  import { withoutExtension } from "./shared/format";
  import Icon from "./shared/Icon.svelte";
  import type { IconName } from "./shared/Icon.svelte";
  import { connect, store, update } from "./shared/store.svelte";
  import Switch from "./shared/Switch.svelte";
  import TitleBar from "./shared/TitleBar.svelte";
  import UpdateDialog from "./shared/UpdateDialog.svelte";
  import { connectUpdates } from "./shared/updates.svelte";
  import Editor from "./editor/Editor.svelte";
  import Library from "./library/Library.svelte";
  import Audio from "./settings/Audio.svelte";
  import General from "./settings/General.svelte";
  import Recording from "./settings/Recording.svelte";

  type Page = "library" | "recording" | "audio" | "general";
  const PAGES: [Page, string, IconName][] = [
    ["library", "Clipes", "film"],
    ["recording", "Gravação", "record"],
    ["audio", "Áudio", "volume"],
    ["general", "Aplicativo", "sliders"],
  ];
  const TITLES: Record<Status["phase"], string> = {
    off: "Desligado",
    starting: "Iniciando",
    recording: "Gravando",
    recovering: "Tentando voltar",
    failed: "A gravação parou",
  };

  let page = $state<Page>("library");
  let editing = $state("");
  let toast = $state<{ ok: boolean; text: string }>();

  $effect(connect);
  $effect(connectUpdates);

  $effect(() => {
    if (!store.notice) return;
    toast = store.notice;
    const timer = setTimeout(() => (toast = undefined), store.notice.ok ? 6000 : 10000);
    return () => clearTimeout(timer);
  });

  function go(next: Page) {
    page = next;
    editing = "";
    store.error = "";
  }

  function edit(name: string) {
    page = "library";
    editing = name;
    toast = undefined;
  }

  function detail(status: Status, seconds: number) {
    if (status.phase === "recording") return `Últimos ${seconds} s, em ${status.width}×${status.height}`;
    if (status.phase === "off") return "Ligue para poder salvar clipes";
    return status.detail ?? "";
  }
</script>

{#if store.settings && store.status}
  {@const settings = store.settings}
  {@const status = store.status}
  <div class="shell">
    <aside>
      <strong class="brand" data-tauri-drag-region>OCS Clips</strong>
      <nav>
        {#each PAGES as [id, label, icon] (id)}
          <button aria-current={page === id ? "page" : undefined} onclick={() => go(id)}>
            <Icon name={icon} />{label}
          </button>
        {/each}
      </nav>
      <div class="card status" data-phase={status.phase}>
        <div class="line">
          <div role="status">
            <b><i></i>{TITLES[status.phase]}</b>
            <small>{detail(status, settings.recording.durationSec)}</small>
          </div>
          <Switch
            label="Gravar"
            checked={settings.recording.enabled}
            onchange={(enabled) => update({ recording: { enabled } })}
          />
        </div>
        <button class="btn primary" disabled={status.phase !== "recording"} onclick={saveClip}>
          <Icon name="save" size={16} />Salvar clipe
        </button>
        <small class="shortcut">ou aperte {settings.recording.shortcut}</small>
      </div>
    </aside>

    <main>
      <TitleBar />
      {#if store.error}
        <div class="banner" role="alert">
          {store.error}
          <button class="icon-btn" aria-label="Fechar aviso" onclick={() => (store.error = "")}>
            <Icon name="close" size={16} />
          </button>
        </div>
      {/if}
      {#if status.shortcutError}<p class="banner">{status.shortcutError}</p>{/if}
      {#if status.audioFailed}<p class="banner">O áudio não abriu. A gravação segue sem som.</p>{/if}
      {#if status.encoder === "CPU"}
        <p class="banner">Sem encoder na placa de vídeo: a gravação usa o processador e pesa mais.</p>
      {/if}

      <div class="content">
        {#if page === "recording"}
          <Recording {settings} />
        {:else if page === "audio"}
          <Audio {settings} {status} />
        {:else if page === "general"}
          <General {settings} />
        {:else if editing}
          {#key editing}
            <Editor name={editing} onclose={() => (editing = "")} onopen={edit} />
          {/key}
        {:else}
          <Library {settings} {status} onopen={edit} />
        {/if}
      </div>

      {#if toast}
        {@const { ok, text } = toast}
        <div class="toast card" role={ok ? "status" : "alert"}>
          <span class={ok ? "ok" : "bad"}><Icon name={ok ? "check" : "alert"} /></span>
          <span class="name">
            <b>{ok ? "Clipe salvo" : "O clipe não foi salvo"}</b>
            <small>{ok ? withoutExtension(text) : text}</small>
          </span>
          {#if ok}<button class="btn" onclick={() => edit(text)}>Abrir</button>{/if}
          <button class="icon-btn" aria-label="Fechar aviso" onclick={() => (toast = undefined)}>
            <Icon name="close" size={16} />
          </button>
        </div>
      {/if}
    </main>
  </div>
  <UpdateDialog />
{/if}

<style>
  .shell {
    display: grid;
    grid-template-columns: 236px minmax(0, 1fr);
    height: 100%;
  }

  aside {
    display: flex;
    flex-direction: column;
    gap: 16px;
    padding: 0 12px 12px;
    background: var(--side);
  }

  /* Faz parte da barra de título: arrasta a janela. */
  .brand {
    display: flex;
    align-items: center;
    height: 52px;
    margin: 0 -12px -8px;
    padding: 0 24px;
    font-size: 16px;
  }

  nav {
    display: grid;
    gap: 2px;
  }

  nav button {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 40px;
    padding: 0 12px;
    border: 0;
    border-radius: 8px;
    background: transparent;
    color: var(--muted);
    text-align: left;
  }

  nav button:hover {
    background: var(--hover);
    color: var(--fg);
  }

  nav button[aria-current] {
    background: var(--accent-soft);
    color: var(--accent);
    font-weight: 600;
  }

  .status {
    display: grid;
    gap: 10px;
    margin-top: auto;
    padding: 14px;
  }

  .line {
    display: flex;
    align-items: start;
    justify-content: space-between;
    gap: 8px;
    min-height: 58px;
    overflow-wrap: anywhere;
  }

  .status i {
    display: inline-block;
    width: 9px;
    height: 9px;
    margin-right: 8px;
    border-radius: 50%;
    background: var(--muted);
  }

  .status[data-phase="recording"] i {
    background: #ff4d4d;
  }

  .status[data-phase="failed"] b {
    color: var(--danger);
  }

  .shortcut {
    text-align: center;
  }

  main {
    position: relative;
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }

  .content {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
  }

  .banner {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    min-height: 42px;
    padding: 4px 8px 4px 20px;
    background: var(--danger-soft);
    color: var(--danger);
  }

  .toast {
    position: absolute;
    right: 20px;
    bottom: 20px;
    display: flex;
    align-items: center;
    gap: 12px;
    max-width: 400px;
    padding: 12px 14px;
    box-shadow: 0 8px 28px #0006;
  }

  .ok {
    color: var(--ok);
  }

  .bad {
    color: var(--danger);
  }

  .name {
    flex: 1;
    min-width: 0;
  }

  .name small {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .toast:has(.bad) small {
    white-space: normal;
  }
</style>
