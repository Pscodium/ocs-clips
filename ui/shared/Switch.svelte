<script lang="ts">
  // Botão em vez de checkbox: mostra sempre o que está valendo, mesmo se a mudança for recusada.
  let { checked, label, onchange }: {
    checked: boolean;
    label: string;
    onchange: (checked: boolean) => void;
  } = $props();
</script>

<button role="switch" aria-checked={checked} aria-label={label} onclick={() => onchange(!checked)}>
  <span></span>
</button>

<style>
  button {
    flex: none;
    width: 42px;
    height: 24px;
    padding: 3px;
    border: 0;
    border-radius: 12px;
    background: color-mix(in srgb, var(--muted) 45%, transparent);
    transition: background 120ms;
  }

  span {
    display: block;
    width: 18px;
    height: 18px;
    border-radius: 50%;
    background: #fff;
    transition: transform 120ms;
  }

  button[aria-checked="true"] {
    background: var(--accent);
  }

  button[aria-checked="true"] span {
    transform: translateX(18px);
  }
</style>
