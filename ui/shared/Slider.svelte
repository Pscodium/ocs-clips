<script lang="ts">
  let { value, min, max, label, format, onpick }: {
    value: number;
    min: number;
    max: number;
    label: string;
    format: (value: number) => string;
    onpick: (value: number) => void;
  } = $props();

  // Durante o arrasto só o número muda; a configuração é gravada ao soltar.
  let current = $derived(value);
</script>

<div>
  <input
    type="range"
    {min}
    {max}
    aria-label={label}
    aria-valuetext={format(current)}
    bind:value={current}
    onchange={() => onpick(current)}
  />
  <output>{format(current)}</output>
</div>

<style>
  div {
    display: flex;
    align-items: center;
    flex: none;
    gap: 12px;
  }

  input {
    width: 190px;
  }

  output {
    width: 58px;
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
</style>
