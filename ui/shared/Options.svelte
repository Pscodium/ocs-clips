<script lang="ts" generics="T extends string | number">
  let { value, options, label, onpick }: {
    value: T;
    options: [T, string][];
    label: string;
    onpick: (value: T) => void;
  } = $props();
</script>

<div role="group" aria-label={label}>
  {#each options as [option, name] (option)}
    <button aria-pressed={option === value} onclick={() => option !== value && onpick(option)}>{name}</button>
  {/each}
</div>

<style>
  div {
    display: flex;
    flex: none;
    gap: 2px;
    padding: 3px;
    border-radius: 9px;
    background: var(--bg);
  }

  button {
    min-height: 28px;
    padding: 0 14px;
    border: 0;
    border-radius: 7px;
    background: transparent;
    color: var(--muted);
  }

  button:hover {
    color: var(--fg);
  }

  button[aria-pressed="true"] {
    background: var(--accent-soft);
    color: var(--accent);
    font-weight: 600;
  }
</style>
