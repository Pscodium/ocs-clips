<script lang="ts">
  import { getMicLevel, listAudioApps } from "../shared/api";
  import type { AudioApp, Settings, Status } from "../shared/api";
  import Slider from "../shared/Slider.svelte";
  import { update, whileVisible } from "../shared/store.svelte";
  import Switch from "../shared/Switch.svelte";

  let { settings, status }: { settings: Settings; status: Status } = $props();
  const rec = $derived(settings.recording);

  const FLOOR_DB = -70;
  let apps = $state.raw<AudioApp[]>();
  let level = $state(-100);
  const measuring = $derived(rec.mic && status.phase === "recording");
  const cut = $derived(rec.micGate && level < rec.micGateDb);

  $effect(() => {
    // Relê também quando a lista de silenciados muda.
    void rec.mutedApps;
    void rec.micReturn;
    if (rec.systemAudio) return whileVisible(async () => (apps = await listAudioApps()), 2000);
  });

  $effect(() => {
    if (measuring) return whileVisible(async () => (level = await getMicLevel()), 80);
    level = -100;
  });

  function mute(app: AudioApp, muted: boolean) {
    const others = rec.mutedApps.filter((exe) => exe.toLowerCase() !== app.exe.toLowerCase());
    update({ recording: { mutedApps: muted ? [...others, app.exe] : others } });
  }

  const position = (db: number) => `${Math.min(100, Math.max(0, (1 - db / FLOOR_DB) * 100))}%`;
  const signed = (db: number) => `${db > 0 ? "+" : db < 0 ? "−" : ""}${Math.abs(db)} dB`;
</script>

<div class="page">
  <h1>Áudio</h1>

  <section class="group">
    <h2>Programas</h2>
    <div class="card">
      <div class="row">
        <span>Som dos programas<small>Desligue abaixo o que não deve entrar no clipe</small></span>
        <Switch
          label="Som dos programas"
          checked={rec.systemAudio}
          onchange={(systemAudio) => update({ recording: { systemAudio } })}
        />
      </div>
      {#if rec.systemAudio && apps}
        {#each apps as app (app.exe)}
          <div class="row sub">
            <span>
              {app.name}
              <small class:playing={app.active && !app.muted}>
                {app.muted ? "Fora do clipe" : app.active ? "Tocando agora" : "Sem som no momento"}
              </small>
            </span>
            <Switch label="Gravar o som de {app.name}" checked={!app.muted} onchange={(on) => mute(app, !on)} />
          </div>
        {:else}
          <div class="row sub"><small>Os programas aparecem aqui quando tocam algum som.</small></div>
        {/each}
      {/if}
    </div>
  </section>

  <section class="group">
    <h2>Microfone</h2>
    <div class="card">
      <div class="row">
        <span>Gravar o microfone<small>Captado direto do microfone padrão do Windows</small></span>
        <Switch label="Gravar o microfone" checked={rec.mic} onchange={(mic) => update({ recording: { mic } })} />
      </div>
      {#if rec.mic}
        <div class="level">
          <div
            class="meter"
            role="meter"
            aria-label="Nível do microfone"
            aria-valuemin={FLOOR_DB}
            aria-valuemax={0}
            aria-valuenow={Math.max(FLOOR_DB, level)}
          >
            <i style:width={position(level)} class:cut></i>
            {#if rec.micGate}<em style:left={position(rec.micGateDb)}></em>{/if}
          </div>
          <small>
            {#if !measuring}Ligue a gravação para medir{:else if level <= FLOOR_DB}Silêncio{:else}{signed(level)}{cut
                ? ", cortado"
                : ""}{/if}
          </small>
        </div>
        <div class="row">
          <span>Volume</span>
          <Slider
            label="Volume do microfone"
            min={-20}
            max={20}
            value={rec.micGainDb}
            format={signed}
            onpick={(micGainDb) => update({ recording: { micGainDb } })}
          />
        </div>
        <div class="row">
          <span>Redução de ruído<small>Separa a voz de ventilador, teclado e chiado</small></span>
          <Switch
            label="Redução de ruído"
            checked={rec.micDenoise}
            onchange={(micDenoise) => update({ recording: { micDenoise } })}
          />
        </div>
        {#if rec.micDenoise}
          <div class="row sub">
            <span>Intensidade<small>Quanto o ruído abaixa. Menos soa mais natural</small></span>
            <Slider
              label="Intensidade da redução de ruído"
              min={6}
              max={60}
              value={rec.micDenoiseDb}
              format={(db) => signed(-db)}
              onpick={(micDenoiseDb) => update({ recording: { micDenoiseDb } })}
            />
          </div>
        {/if}
        <div class="row">
          <span>Cortar som baixo<small>Deixa o microfone mudo enquanto o nível estiver abaixo do limite</small></span>
          <Switch
            label="Cortar som baixo"
            checked={rec.micGate}
            onchange={(micGate) => update({ recording: { micGate } })}
          />
        </div>
        {#if rec.micGate}
          <div class="row sub">
            <span>Limite<small>Fique em silêncio e ponha um pouco acima do nível medido</small></span>
            <Slider
              label="Limite do corte"
              min={-70}
              max={-20}
              value={rec.micGateDb}
              format={signed}
              onpick={(micGateDb) => update({ recording: { micGateDb } })}
            />
          </div>
        {/if}
      {/if}
      <div class="row">
        <span>
          Retorno do microfone
          <small>Som que o NVIDIA Broadcast e parecidos tocam de volta. Ligado, a voz pode sair duplicada</small>
        </span>
        <Switch
          label="Retorno do microfone"
          checked={rec.micReturn}
          onchange={(micReturn) => update({ recording: { micReturn } })}
        />
      </div>
    </div>
  </section>
</div>

<style>
  .sub {
    padding-left: 32px;
  }

  .playing {
    color: var(--ok);
  }

  .level {
    display: grid;
    grid-template-columns: 1fr 160px;
    align-items: center;
    gap: 16px;
    padding: 0 16px 12px;
  }

  .level small {
    text-align: right;
    font-variant-numeric: tabular-nums;
  }

  .meter {
    position: relative;
    height: 8px;
    border-radius: 4px;
    background: var(--bg);
  }

  .meter i {
    display: block;
    height: 100%;
    border-radius: 4px;
    background: var(--ok);
    transition: width 80ms linear;
  }

  .meter i.cut {
    background: var(--muted);
  }

  .meter em {
    position: absolute;
    top: -4px;
    width: 2px;
    height: 16px;
    background: var(--fg);
  }
</style>
