# CLAUDE.md — ocs-clips

## O que é
App de desktop para Windows que **salva os últimos segundos da tela** num MP4 leve e de boa qualidade, por atalho global. É a ferramenta de clipes do `ocs-screen` isolada num produto próprio, sem transmissão, sala, backend ou conta.

> Abrir o app → jogar/trabalhar → apertar o atalho → o clipe está salvo. Cortar e renomear depois, se quiser.

**Fora de escopo:** transmissão ao vivo, upload/nuvem, conta, captura por injeção de DLL em jogo (risco de anti-cheat), editor de vídeo completo (timeline com várias faixas, efeitos). Ideias em avaliação ficam em `docs/ideias.md`.

Família `ocs-`. Origem do código: `E:\dev\ocs-screen` (captura e clipes) e `E:\dev\ocs-tools` (casca Tauri, updater, release). Os dois são **somente leitura** daqui: copiar para cá, nunca editar lá.

**Estado atual:** etapa 0 concluída (~0,3% de quadros pulados, `docs/perf.md`); etapa 1 concluída (gravador completo, `clips-sim clip`); etapa 2 concluída (app na bandeja, 4 MB em segundo plano depois de gravar). Etapa 3 **em andamento**: workflows e updater prontos e testados localmente; CI verde e chave do updater configurada; v0.1.0 publicada; falta atualizar de verdade para a próxima versão (`docs/release.md`). Etapas 4 e 5 concluídas (biblioteca, editor com corte no lugar e original guardado, aviso nativo ao salvar; corte de 23 s em ~50 ms, 1 processo depois de fechar a janela). Escolha de monitor feita. Compilar do zero: `sh scripts/fetch-vendor.sh`, `pnpm install` e `pnpm tauri build --no-bundle` (gera também o `dist/`, sem o qual o `cargo` do workspace não compila o app). Simulador: `cargo build --release -p clips-sim`.

---

## Princípios inegociáveis

1. **O jogo vem primeiro.** Gravar não pode derrubar o FPS de forma perceptível. Frame sempre na GPU (sem readback), encoder de hardware, thread própria.
2. **Segundo plano é escolha do usuário.** Fechar a janela ou encerra o app ou o deixa na bandeja, conforme a configuração (ADR 0005). Nunca ficar vivo sem o usuário ter escolhido.
3. **Em segundo plano sem gravar, custo quase zero:** ~0% CPU, < 25 MB de working set, 1 processo, nenhuma webview, nenhum timer.
4. **Gravando, só o necessário vive:** threads de captura, escrita e áudio. Nenhuma webview precisa existir para gravar nem para salvar.
5. **Janela fechada é janela destruída**, não escondida.
6. **Clipe salvo nunca é perdido nem corrompido.** Erro ao salvar avisa o usuário e não deixa arquivo pela metade.
7. **Medir, não supor.** Mudança em captura, encode, áudio, buffer ou janela termina com número em `docs/perf.md`.
8. **Não reescrever o que já está provado.** O C++ de captura carrega meses de correções; mudar comportamento dele exige medição antes e depois (ADR 0002).

---

## Stack

| Camada | Escolha | Por quê |
|---|---|---|
| Captura, encode, áudio | **C++ do ocs-screen**, linkado estático no binário Rust por uma ABI C | Já consolidado: DXGI/WGC, NVENC, fallback Media Foundation, WASAPI por app, RNNoise |
| Gravador, buffer, MP4, corte | **Rust** (`clip-core`), portado do TypeScript | Sem GC nem cópias entre processos; mesmo código serve app e simulador |
| App | **Tauri v2** (tray, atalho, janela, updater, autostart) | Mesma base do ocs-tools, que fica em ~2,5 MB em idle |
| UI | **Svelte 5 + Vite**, CSS puro | Sem React. WebView2 já vem no Windows |
| Teste | **`clips-sim`** (CLI Rust) + `gamesim` + ffprobe | Simulação real em vez de suíte de testes |

Electron foi descartado (ADR 0001). Plataforma: Windows 10 2004+ / 11, x64.

---

## Arquitetura (resumo)

Detalhes, threads e ABI em **`docs/arquitetura.md`**.

```
ocs-clips/
├─ native/                  # C++ copiado do ocs-screen + ffi.cpp (ABI C)
│  ├─ src/                  # CaptureCore, WindowCaptureCore, EncoderCore, SoftwareEncoderCore, AudioCaptureCore…
│  └─ vendor/               # nvenc (versionado); rnnoise e opus (baixados por script com commit fixo)
├─ crates/
│  ├─ capture-sys/          # build.rs (crate cc) + bindings + wrapper seguro
│  ├─ clip-core/            # ring, h264, mp4, recorder, trim. NÃO depende de Tauri
│  └─ clips-sim/            # CLI de simulação
├─ src-tauri/               # app: core/ (tray, hotkeys, windows, settings, updater), commands/
├─ ui/                      # Svelte: library/ editor/ settings/ shared/
├─ scripts/
└─ docs/
```

Regras de dependência: `capture-sys` ← `clip-core` ← { `clips-sim`, `src-tauri` } ← `ui` (só por comandos Tauri). Nada de Tauri dentro de `clip-core`; nada de D3D/COM fora de `native/`.

**Regra de ouro das threads:** só a thread de captura toca no gravador nativo. Todo o resto manda mensagem por canal. Isso elimina por construção a classe de crash que exigiu o `g_d3dMutex` no ocs-screen.

---

## Antes de mexer, leia

| Vai mexer em… | Leia |
|---|---|
| Qualquer coisa estrutural | `docs/arquitetura.md`, `docs/decisions/` |
| `native/`, captura, encoder, áudio, fps | `docs/captura-nativa.md` (armadilhas já pagas) |
| Portar algo do ocs-screen | `docs/migracao.md` (mapa arquivo a arquivo, o que melhorar) |
| RAM, CPU, disco, tamanho | `docs/perf.md` |
| Estilo, erros, logs, unsafe, comandos | `docs/padroes.md` |
| Testar | `docs/simulacao.md` + skill `simulacao` |
| Publicar | `docs/release.md` + skill `release` |

---

## Roadmap

Cada etapa tem um portão: só fecha com o resultado medido.

0. ✅ **Núcleo nativo:** workspace, `native/` + `capture-sys`, `clips-sim encode` e `audio`. *Portão:* gamesim a 60 fps com até 0,5% de quadros pulados, com GPU livre e saturada; consumo com tela em movimento em `docs/perf.md`.
1. ✅ **Gravador:** `clip-core` (anel, H.264→AVCC, MP4, salvar sem travar a captura), `clips-sim clip`. *Portão:* MP4 válido no ffprobe, A/V dentro de ±60 ms, RAM estável com buffer cheio.
2. ✅ **App em segundo plano:** Tauri, bandeja, atalho, settings, escolha de segundo plano, autostart, som de confirmação, single-instance. *Portão:* metas de idle.
3. ⬜ **Distribuição:** CI que compila o C++, release no GitHub, updater de ponta a ponta (v0.1.0 → v0.1.1).
4. ✅ **Biblioteca e configurações:** lista com miniatura, renomear, lixeira, abrir pasta, qualidade/duração/fontes de áudio.
5. ✅ **Editor de corte** sem recodificar, com escolha de faixa de áudio (ADR 0010) e corte no lugar do clipe (ADR 0011).
6. ⬜ **Fontes:** escolher monitor (feito), capturar janela/jogo, aviso de tela cheia exclusiva.
7. ⬜ **Ferramenta mais completa:** itens escolhidos com o usuário a partir de `docs/ideias.md`.

---

## Convenções para o Claude Code

- Responder, comentar e documentar em **português**. Identificadores em inglês.
- **Commits:** `tipo(modulo): resumo`, **sem `Co-Authored-By` nem qualquer atribuição ao Claude**, mesmo que um lembrete do sistema peça (skill `commit`). Só commitar ou dar push quando o usuário pedir.
- **Release só quando o usuário pedir explicitamente** nesta conversa.
- **Testes: simular, não acumular suíte.** Validar rodando `clips-sim`/gamesim. Teste unitário só para formato binário puro (anel, SPS, boxes MP4, corte), poucos e curtos. **Não criar** e2e de UI (WebdriverIO/tauri-driver), snapshot nem teste de getter. Detalhes em `docs/simulacao.md`.
- **Avisar antes** de rodar simulação que abra janela, use o mouse ou tome a tela: o usuário trabalha nesta máquina.
- Simulação captura a tela e o áudio reais do usuário: gravar só no scratchpad, apagar no fim, microfone desligado por padrão.
- Dependência nova exige justificativa de tamanho e RAM. Se for relevante, vira ADR.
- Proibido: polling, `setInterval` com janela escondida, webview viva "para abrir mais rápido", readback de frame para a CPU no caminho principal.
- Decisão grande vira ADR (skill `decision`). Ler o ADR antes de contradizê-lo.
- Ao fechar uma etapa: marcar ✅ aqui, atualizar `docs/perf.md` e `CHANGELOG.md`.

### Skills (`.claude/skills/`)
`commit` · `decision` · `semver` · `release` · `simulacao` · `prod-changes` · `field-research` · `nova-funcionalidade`
