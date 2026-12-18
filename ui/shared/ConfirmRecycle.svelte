<script lang="ts">
  import { recycleClip } from "./api";
  import { withoutExtension } from "./format";
  import { attempt } from "./store.svelte";

  let { name, onclose, ondone }: { name: string; onclose: () => void; ondone: () => void } = $props();
  let dialog: HTMLDialogElement;

  $effect(() => dialog.showModal());

  async function recycle() {
    const [clip, done] = [name, ondone];
    onclose();
    const recycled = await attempt(async () => {
      await recycleClip(clip);
      return true;
    });
    if (recycled) done();
  }
</script>

<dialog bind:this={dialog} {onclose} aria-labelledby="recycle-title">
  <h2 id="recycle-title">Mover para a lixeira?</h2>
  <p>{withoutExtension(name)}</p>
  <div>
    <button class="btn" onclick={onclose}>Cancelar</button>
    <button class="btn danger" onclick={recycle}>Mover para a lixeira</button>
  </div>
</dialog>

<style>
  dialog {
    width: min(420px, 90vw);
    padding: 20px;
    border: 1px solid var(--border);
    border-radius: 12px;
    background: var(--surface);
    color: var(--fg);
  }

  dialog::backdrop {
    background: #0009;
  }

  p {
    margin: 8px 0 20px;
    color: var(--muted);
    overflow-wrap: anywhere;
  }

  div {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
