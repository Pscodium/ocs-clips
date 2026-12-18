<script lang="ts">
  import { openFolder, pickFolder } from "../shared/api";
  import type { Settings } from "../shared/api";
  import Options from "../shared/Options.svelte";
  import { attempt, update } from "../shared/store.svelte";
  import MonitorPicker from "./MonitorPicker.svelte";
  import ShortcutField from "./ShortcutField.svelte";

  let { settings }: { settings: Settings } = $props();
  const rec = $derived(settings.recording);
</script>

<div class="page">
  <h1>Gravação</h1>

  <section class="group">
    <h2>Tela</h2>
    <div class="card">
      <MonitorPicker value={rec.monitor} onpick={(monitor) => update({ recording: { monitor } })} />
    </div>
  </section>

  <section class="group">
    <h2>Clipe</h2>
    <div class="card">
      <ShortcutField value={rec.shortcut} onpick={(shortcut) => update({ recording: { shortcut } })} />
      <div class="row">
        <span>Duração</span>
        <Options
          label="Duração"
          value={rec.durationSec}
          options={[[15, "15 s"], [30, "30 s"], [60, "60 s"]]}
          onpick={(durationSec) => update({ recording: { durationSec } })}
        />
      </div>
      <div class="row">
        <span>Qualidade<small>Máxima gera arquivos até 70% maiores</small></span>
        <Options
          label="Qualidade"
          value={rec.quality}
          options={[["high", "Alta"], ["max", "Máxima"]]}
          onpick={(quality) => update({ recording: { quality } })}
        />
      </div>
      <div class="row">
        <span>Quadros por segundo</span>
        <Options
          label="Quadros por segundo"
          value={rec.fps}
          options={[[30, "30"], [60, "60"]]}
          onpick={(fps) => update({ recording: { fps } })}
        />
      </div>
    </div>
    <small>Trocar a tela, a qualidade ou os quadros por segundo recomeça a gravação do zero.</small>
  </section>

  <section class="group">
    <h2>Pasta</h2>
    <div class="card">
      <div class="row">
        <span class="path">{settings.folder}</span>
        <span class="buttons">
          <button class="btn" onclick={() => attempt(openFolder)}>Abrir</button>
          <button class="btn" onclick={() => attempt(pickFolder)}>Trocar</button>
        </span>
      </div>
    </div>
    <small>Ao trocar, os clipes já salvos continuam na pasta antiga.</small>
  </section>
</div>

<style>
  .path {
    overflow-wrap: anywhere;
    user-select: text;
  }

  .buttons {
    display: flex;
    gap: 8px;
  }
</style>
