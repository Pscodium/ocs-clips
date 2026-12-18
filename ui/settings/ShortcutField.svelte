<script lang="ts">
  let { value, onpick }: { value: string; onpick: (shortcut: string) => void } = $props();
  let capturing = $state(false);

  const MODIFIERS = ["Control", "Alt", "Shift", "Meta"];

  function keydown(e: KeyboardEvent) {
    if (!capturing) return;
    if (e.key === "Tab") {
      capturing = false;
      return;
    }
    e.preventDefault();
    if (MODIFIERS.includes(e.key)) return;
    capturing = false;
    if (e.key === "Escape") return;
    const modifiers = [e.ctrlKey && "Ctrl", e.altKey && "Alt", e.shiftKey && "Shift", e.metaKey && "Super"];
    // `code` é a tecla física: Shift+1 continua sendo 1 em qualquer layout.
    const key = e.code.replace(/^(Key|Digit)/, "");
    onpick([...modifiers.filter(Boolean), key].join("+"));
  }
</script>

<div class="row">
  <span id="shortcut-label">Atalho para salvar<small>Vale em qualquer programa, com a gravação ligada</small></span>
  <button
    class="btn"
    aria-describedby="shortcut-label"
    onclick={() => (capturing = true)}
    onkeydown={keydown}
    onblur={() => (capturing = false)}
  >
    {capturing ? "Pressione a combinação…" : value}
  </button>
</div>
