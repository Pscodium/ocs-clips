<script lang="ts">
  import { listen } from "@tauri-apps/api/event";
  import { getSettings, getStatus, saveClip, updateSettings } from "../shared/api";
  import type { Patch, Settings, Status } from "../shared/api";
  import ShortcutField from "./ShortcutField.svelte";

  let settings = $state<Settings>();
  let status = $state<Status>();
  let error = $state("");
  let saved = $state("");

  async function load() {
    settings = await getSettings();
  }

  $effect(() => {
    const listeners = [
      listen("settings-changed", load),
      listen<Status>("recorder-state", (e) => (status = e.payload)),
      listen<string>("clip-saved", (e) => (saved = e.payload)),
    ];
    // Só lê depois de estar ouvindo, para não perder uma mudança no meio.
    Promise.all(listeners).then(async () => {
      status = await getStatus();
      await load();
    });
    return () => listeners.forEach((l) => l.then((stop) => stop()));
  });

  async function update(patch: Patch) {
    error = "";
    try {
      await updateSettings(patch);
    } catch (e) {
      error = String(e);
      // Recusado: o controle volta a mostrar o que está valendo.
      settings = undefined;
    }
    await load();
  }

  function describe(s: Status): string {
    switch (s.phase) {
      case "off":
        return "Gravação desligada";
      case "starting":
        return "Iniciando a gravação";
      case "recording":
        return `Gravando em ${s.width}×${s.height}`;
      case "recovering":
        return `Tentando voltar a gravar: ${s.detail}`;
      case "failed":
        return `A gravação parou: ${s.detail}`;
    }
  }
</script>

{#snippet text(label: string, hint: string)}
  <span>{label}{#if hint}<small>{hint}</small>{/if}</span>
{/snippet}

{#snippet toggle(label: string, checked: boolean, patch: (value: boolean) => Patch, hint = "")}
  <label class="row">
    {@render text(label, hint)}
    <input type="checkbox" {checked} onchange={(e) => update(patch(e.currentTarget.checked))} />
  </label>
{/snippet}

{#snippet choice(label: string, value: string, options: string[][], patch: (value: string) => Patch, hint = "")}
  <label class="row">
    {@render text(label, hint)}
    <select {value} onchange={(e) => update(patch(e.currentTarget.value))}>
      {#each options as [option, name] (option)}<option value={option}>{name}</option>{/each}
    </select>
  </label>
{/snippet}

{#if settings && status}
  {@const rec = settings.recording}
  <main>
    <header>
      <p class="status" class:live={status.phase === "recording"} class:bad={status.phase === "failed"} role="status">
        {describe(status)}
      </p>
      <button disabled={status.phase !== "recording"} onclick={saveClip}>Salvar clipe</button>
    </header>
    {#if error}<p class="bad" role="alert">{error}</p>{/if}
    {#if status.shortcutError}<p class="bad">{status.shortcutError}</p>{/if}
    {#if status.audioFailed}<p class="bad">O áudio não abriu. A gravação segue sem som.</p>{/if}
    {#if status.encoder === "CPU"}
      <p class="bad">Sem encoder na placa de vídeo: a gravação usa o processador e pesa mais.</p>
    {/if}
    {#if saved}<p class="note">Salvo: {saved}</p>{/if}

    <section>
      <h2>Gravação</h2>
      {@render toggle("Gravar os últimos segundos", rec.enabled, (enabled) => ({ recording: { enabled } }))}
      <ShortcutField value={rec.shortcut} onpick={(shortcut) => update({ recording: { shortcut } })} />
      {@render choice(
        "Duração do clipe",
        String(rec.durationSec),
        [["15", "15 s"], ["30", "30 s"], ["60", "60 s"]],
        (v) => ({ recording: { durationSec: Number(v) as 15 | 30 | 60 } }),
      )}
      {@render choice(
        "Qualidade",
        rec.quality,
        [["high", "Alta"], ["max", "Máxima"]],
        (v) => ({ recording: { quality: v as "high" | "max" } }),
        "Máxima gera arquivos até 70% maiores",
      )}
      {@render choice(
        "Quadros por segundo",
        String(rec.fps),
        [["30", "30"], ["60", "60"]],
        (v) => ({ recording: { fps: Number(v) as 30 | 60 } }),
      )}
      <div class="row"><span>Pasta dos clipes<small class="path">{settings.folder}</small></span></div>
    </section>

    <section>
      <h2>Áudio</h2>
      {@render toggle("Som dos programas", rec.systemAudio, (systemAudio) => ({ recording: { systemAudio } }))}
      {@render toggle("Microfone", rec.mic, (mic) => ({ recording: { mic } }))}
      {@render toggle("Reduzir ruído do microfone", rec.micDenoise, (micDenoise) => ({ recording: { micDenoise } }))}
    </section>

    <section>
      <h2>Aplicativo</h2>
      {@render toggle(
        "Continuar em segundo plano ao fechar",
        settings.app.runInBackground ?? false,
        (runInBackground) => ({ app: { runInBackground } }),
        "Fica na bandeja, ao lado do relógio",
      )}
      {@render toggle("Iniciar com o Windows", settings.app.autostart, (autostart) => ({ app: { autostart } }))}
    </section>
  </main>
{/if}

<style>
  main {
    max-width: 640px;
    margin: 0 auto;
    padding: 20px 24px 32px;
  }

  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    margin-bottom: 12px;
  }

  .status {
    margin: 0;
    font-size: 16px;
    font-weight: 600;
  }

  .live::before {
    content: "";
    display: inline-block;
    width: 10px;
    height: 10px;
    margin-right: 8px;
    border-radius: 50%;
    background: var(--danger);
  }

  .bad {
    color: var(--danger);
  }

  .note {
    color: var(--fg-muted);
    overflow-wrap: anywhere;
  }

  section {
    margin-top: 24px;
  }

  h2 {
    margin: 0 0 4px;
    font-size: 14px;
    font-weight: 600;
  }

  /* Global: o campo de atalho usa a mesma linha. */
  main :global(.row) {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    min-height: 44px;
    padding: 6px 0;
    border-bottom: 1px solid var(--border);
  }

  main :global(small) {
    display: block;
    color: var(--fg-muted);
    font-size: 12px;
  }

  .path {
    overflow-wrap: anywhere;
    user-select: text;
  }

  input {
    flex: none;
    width: 18px;
    height: 18px;
  }

  main :global(button),
  select {
    flex: none;
    min-height: 32px;
    padding: 4px 12px;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--surface);
    color: var(--fg);
  }

  main :global(button:disabled) {
    color: var(--fg-muted);
  }
</style>
