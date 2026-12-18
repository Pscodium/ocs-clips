<script lang="ts">
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import Icon from "./Icon.svelte";
  import { checkNow, updates } from "./updates.svelte";

  // A janela não tem a barra do Windows (`src-tauri/src/core/windows.rs`): esta faz o papel dela, na cor
  // do app. As áreas com `data-tauri-drag-region` arrastam e maximizam com clique duplo.
  const win = getCurrentWindow();
  let maximized = $state(false);

  $effect(() => {
    const sync = async () => (maximized = await win.isMaximized());
    void sync();
    const stop = win.onResized(sync);
    return () => void stop.then((off) => off());
  });

  const button = $derived.by(() => {
    switch (updates.phase) {
      case "available":
        return { icon: "save", label: `v${updates.info?.version}`, title: "Versão nova disponível", tone: "new" } as const;
      case "downloading":
        return { icon: "save", label: `${updates.percent}%`, title: "Baixando a atualização", tone: "new" } as const;
      case "checking":
        return { icon: "refresh", label: "", title: "Procurando atualizações…", tone: "busy" } as const;
      case "latest":
        return { icon: "check", label: "", title: "Você está na versão mais recente", tone: "ok" } as const;
      case "failed":
        return { icon: "alert", label: "", title: `${updates.error} Clique para tentar de novo.`, tone: "bad" } as const;
      default:
        return { icon: "refresh", label: "", title: "Procurar atualizações", tone: "" } as const;
    }
  });
</script>

<header class="titlebar" data-tauri-drag-region>
  <button
    class="update {button.tone}"
    title={button.title}
    aria-label={button.label ? `${button.title}: ${button.label}` : button.title}
    onclick={checkNow}
  >
    <span class:spin={updates.phase === "checking"}><Icon name={button.icon} size={15} /></span>
    {#if button.label}<span>{button.label}</span>{/if}
  </button>
  <div class="controls">
    <button title="Minimizar" aria-label="Minimizar" onclick={() => win.minimize()}>
      <Icon name="minimize" size={14} />
    </button>
    <button
      title={maximized ? "Restaurar" : "Maximizar"}
      aria-label={maximized ? "Restaurar" : "Maximizar"}
      onclick={() => win.toggleMaximize()}
    >
      <Icon name={maximized ? "restore" : "maximize"} size={14} />
    </button>
    <button class="close" title="Fechar" aria-label="Fechar" onclick={() => win.close()}>
      <Icon name="close" size={15} />
    </button>
  </div>
</header>

<style>
  .titlebar {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 8px;
    flex: none;
    height: 40px;
  }

  .update {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 28px;
    min-width: 28px;
    padding: 0 7px;
    border: 0;
    border-radius: 7px;
    background: transparent;
    color: var(--muted);
    font-size: 12px;
    font-weight: 600;
  }

  .update:hover {
    background: var(--hover);
    color: var(--fg);
  }

  .update.new {
    padding: 0 10px;
    background: color-mix(in srgb, var(--ok) 18%, transparent);
    color: var(--ok);
  }

  .update.ok {
    color: var(--ok);
  }

  .update.bad {
    color: var(--danger);
  }

  .spin {
    animation: spin 0.9s linear infinite;
  }

  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }

  .controls {
    display: flex;
    align-self: stretch;
  }

  .controls button {
    display: grid;
    place-items: center;
    width: 46px;
    border: 0;
    background: transparent;
    color: var(--muted);
  }

  .controls button:hover {
    background: var(--hover);
    color: var(--fg);
  }

  .controls .close:hover {
    background: #c42b1c;
    color: #fff;
  }

  .controls button:focus-visible {
    outline-offset: -2px;
  }
</style>
