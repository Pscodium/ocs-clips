<script lang="ts">
  import { store } from "./store.svelte";
  import { install, updates } from "./updates.svelte";

  let dialog: HTMLDialogElement;

  $effect(() => {
    if (updates.open && !dialog.open) dialog.showModal();
    if (!updates.open && dialog.open) dialog.close();
  });

  const recording = $derived(store.status?.phase === "recording");
</script>

<dialog
  bind:this={dialog}
  aria-labelledby="update-title"
  onclose={() => (updates.open = false)}
  oncancel={(e) => updates.phase === "downloading" && e.preventDefault()}
>
  {#if updates.info}
    <h2 id="update-title">Nova versão disponível</h2>
    <p class="versions">v{updates.info.current} → <b>v{updates.info.version}</b></p>

    {#if updates.info.notes}<div class="notes">{updates.info.notes}</div>{/if}

    {#if updates.phase === "downloading"}
      <div class="progress" role="progressbar" aria-valuemin={0} aria-valuemax={100} aria-valuenow={updates.percent}>
        <i style:width="{updates.percent}%"></i>
      </div>
      <small>Baixando… {updates.percent}%. O app fecha e abre de novo sozinho no fim.</small>
    {:else}
      {#if updates.error}<p class="error" role="alert">{updates.error}</p>{/if}
      <small>
        O app fecha, instala e abre de novo em poucos segundos.
        {#if recording}A gravação para nesse meio tempo: salve antes o que quiser guardar.{/if}
      </small>
      <div class="actions">
        <button class="btn" onclick={() => (updates.open = false)}>Agora não</button>
        <button class="btn primary" onclick={install}>{updates.error ? "Tentar de novo" : "Atualizar"}</button>
      </div>
    {/if}
  {/if}
</dialog>

<style>
  dialog {
    width: min(460px, calc(100vw - 48px));
    padding: 22px;
    border: 1px solid var(--border);
    border-radius: 14px;
    background: var(--surface);
    color: var(--fg);
    box-shadow: 0 16px 48px #0008;
  }

  dialog::backdrop {
    background: #0007;
  }

  .versions {
    margin: 4px 0 14px;
    color: var(--muted);
  }

  .versions b {
    color: var(--ok);
  }

  .notes {
    max-height: 240px;
    margin-bottom: 14px;
    padding: 12px 14px;
    border-radius: 8px;
    background: var(--bg);
    overflow-y: auto;
    white-space: pre-wrap;
    user-select: text;
  }

  .error {
    margin-bottom: 10px;
    color: var(--danger);
  }

  .progress {
    height: 6px;
    margin-bottom: 10px;
    border-radius: 3px;
    background: var(--hover);
    overflow: hidden;
  }

  .progress i {
    display: block;
    height: 100%;
    background: var(--ok);
    transition: width 200ms;
  }

  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 18px;
  }
</style>
