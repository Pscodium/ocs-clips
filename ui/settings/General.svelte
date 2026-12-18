<script lang="ts">
  import { getVersion } from "@tauri-apps/api/app";
  import type { Settings } from "../shared/api";
  import Icon from "../shared/Icon.svelte";
  import { update } from "../shared/store.svelte";
  import Switch from "../shared/Switch.svelte";
  import { checkNow, updates } from "../shared/updates.svelte";

  let { settings }: { settings: Settings } = $props();

  let version = $state("");
  $effect(() => void getVersion().then((v) => (version = v)));

  const updateText = $derived(
    {
      idle: "Procura sozinho ao abrir o app",
      checking: "Procurando…",
      latest: "Você está na versão mais recente",
      failed: updates.error,
      available: `Versão ${updates.info?.version} disponível`,
      downloading: `Baixando… ${updates.percent}%`,
    }[updates.phase],
  );
</script>

<div class="page">
  <h1>Aplicativo</h1>
  <div class="card">
    <div class="row">
      <span>Aviso na tela ao salvar<small>Um balão no canto, por cima do jogo, sem tirar o foco</small></span>
      <Switch
        label="Aviso na tela ao salvar"
        checked={settings.app.savePopup}
        onchange={(savePopup) => update({ app: { savePopup } })}
      />
    </div>
    <div class="row">
      <span>Continuar em segundo plano ao fechar<small>Fica na bandeja, ao lado do relógio</small></span>
      <Switch
        label="Continuar em segundo plano ao fechar"
        checked={settings.app.runInBackground ?? false}
        onchange={(runInBackground) => update({ app: { runInBackground } })}
      />
    </div>
    <div class="row">
      <span>Iniciar com o Windows<small>Abre direto na bandeja</small></span>
      <Switch
        label="Iniciar com o Windows"
        checked={settings.app.autostart}
        onchange={(autostart) => update({ app: { autostart } })}
      />
    </div>
  </div>
  <div class="card">
    <div class="row">
      <span>OCS Clips {version}<small role="status">{updateText}</small></span>
      <button class="btn" class:primary={updates.phase === "available"} disabled={updates.phase === "checking"} onclick={checkNow}>
        <Icon name={updates.phase === "available" ? "save" : "refresh"} size={16} />
        {updates.phase === "available" ? "Atualizar" : "Procurar atualizações"}
      </button>
    </div>
  </div>
</div>
