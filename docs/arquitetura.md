# Arquitetura

Ao implementar, corrigir aqui o que divergir.

## Fluxo

```
 monitor/janela                                            apps + microfone
      │ DXGI / WGC                                               │ WASAPI
      ▼                                                          ▼
┌─ thread de captura ─────────────┐              ┌─ threads de áudio (C++) ─┐
│ acquire (textura na GPU)        │              │ mixer 48 kHz → Opus 10ms │
│ compõe cursor                   │              └────────────┬─────────────┘
│ NVENC / MFT (H.264 Annex-B)     │◄──── comandos ────┐       │ poll na thread
└────────────┬────────────────────┘                   │       │ de captura
             │ pacotes + pts QPC  ◄───────────────────┼───────┘
             ▼ canal limitado                         │
┌─ thread de escrita ─────────────┐                   │
│ Annex-B → AVCC, SPS/PPS         │          ┌────────┴─────────┐
│ anel de vídeo em arquivo temp   │          │ thread principal │ bandeja, atalho,
│ fila de áudio + índice em RAM   │◄─ save ──┤ (loop do Tauri)  │ janela, settings
└────────────┬────────────────────┘          └────────┬─────────┘
             │ snapshot do índice                     │ só com janela aberta
             ▼                                        ▼
   thread de salvamento → MP4                   WebView2 (Svelte)
```

## Módulos

### `native/` (C++)
Cópia dos núcleos do ocs-screen, sem N-API, transporte, tiers ou Microsoft Store. `ffi.cpp` substitui o `addon.cpp`. `Displays` lista os monitores sem criar device, `Shell` dá miniatura e lixeira do Windows, `AppName` o nome dos programas.

### `crates/capture-sys`
`build.rs` compila `native/` com a crate `cc`. Expõe `NativeRecorder`, criado **dentro** da thread de captura e marcado `!Send`/`!Sync`: o compilador impede o uso em outra thread.

### `crates/clip-core`
| Módulo | Responsabilidade |
|---|---|
| `profile` | Qualidade → bits por pixel → bitrate. **Única** fonte desses números |
| `h264` | Divide Annex-B, extrai SPS/PPS, monta `avcC` |
| `ring` | Anel de bytes em arquivo temporário, com detecção de sobrescrita |
| `timeline` | Índice de amostras de vídeo e áudio, corte por duração, snapshot |
| `mp4`, `reader` | Escrever e ler H.264 + Opus com edit list |
| `save` | Snapshot → `.part` → `.mp4`, nome do clipe |
| `recorder` | Máquina de estados, threads, recuperação |
| `trim` | Corte e escolha de faixa de áudio, sem recodificar |
| `library` | Listar, resolver nome → caminho e renomear clipes |

### `src-tauri`
| Módulo | Responsabilidade |
|---|---|
| `core/control` | Thread `controle`: dona do gravador e única que muda configurações, atalho e autostart |
| `core/settings` | `settings.json`: leitura tolerante, validação campo a campo, escrita atômica |
| `core/tray`, `core/windows`, `core/hotkeys` | Bandeja, janela sob demanda, atalho global |
| `core/updater` | Checagem ~30 s depois de abrir e pela bandeja, em thread de vida curta |
| `core/sound`, `core/log` | Som de clipe salvo, log em arquivo com rotação |
| `core/media` | Protocolo `clip:`: vídeo com `Range` e miniatura para a janela |
| `commands` | Casca fina para a janela |
| `platform` | Win32 pontual: trim de memória, som, tema |

## ABI C

Pequena, estável e sem tipos de C++. Definição completa e comentada em `native/src/ocs_capture.h`, espelhada em `crates/capture-sys/src/sys.rs`.

```c
OcsRecorder* ocs_recorder_new(void);
int32_t ocs_recorder_open_source(r, const OcsSourceConfig*, int32_t* width, int32_t* height);
int32_t ocs_recorder_start_encoder(r, const OcsEncoderConfig*, int32_t* kind);
int32_t ocs_recorder_start_audio(r, const OcsAudioConfig*);
void    ocs_recorder_update_audio(r, const OcsAudioConfig*);
int32_t ocs_recorder_tick(r, uint32_t timeout_ms, void* user, OcsPacketFn video, OcsAudioPacketFn audio, OcsTickInfo*);
void    ocs_recorder_free(r);

int32_t ocs_list_displays(OcsDisplay*, int32_t capacity);
int32_t ocs_list_audio_apps(OcsAudioApp*, int32_t capacity);
int32_t ocs_thumbnail(path, int32_t* width, int32_t* height, uint8_t* out, int32_t capacity);
int32_t ocs_recycle(path);
```

Fonte, encoder e áudio são passos separados de propósito:
- o bitrate depende do tamanho da fonte e a fórmula mora no Rust (`profile`);
- reabrir a fonte depois de um UAC mantém o encoder, se o tamanho não mudou;
- ligar ou desligar microfone, programas e redução de ruído reinicia só o áudio; exclusões e valores em dB valem na hora (`update_audio`).

`ocs_recorder_new` também inicializa COM, MMCSS e prioridade de GPU na thread que chama, e `free` desfaz. Por isso os dois rodam na thread de captura.

Regras, todas obrigatórias:
1. Toda função exportada tem `try { … } catch (...)`. Exceção C++ nunca cruza a fronteira.
2. Callback só é chamado dentro de `tick`, na própria thread. O ponteiro de dados vale só durante a chamada: copiar.
3. Retorno é código de erro; detalhe vai pelo logger. Nada de `fprintf(stderr)`: app sem console perde a mensagem.
4. Struct de configuração começa com `uint32_t size` para evoluir sem quebrar.
5. Callback Rust não pode entrar em pânico (release usa `panic = "abort"`).

O pacote de vídeo sai numa volta seguinte, com o timestamp do próprio quadro (ADR 0009).

`tick` devolve: quadro novo, tempo esgotado, acesso perdido, dispositivo perdido, janela fechada, redimensionado, erro. Em `redimensionado` o quadro não é codificado: recriar o encoder antes do próximo. Quadro recusado pela cota de fps não se perde: sai no próximo ou quando a tela parar (ADR 0008).

## Threads

| Thread | Vive | Prioridade | Pode bloquear em |
|---|---|---|---|
| Principal (Tauri) | sempre | normal | nada: só envia comandos |
| Controle | sempre, parada num canal | normal | ligar/desligar o gravador, atalho, registro |
| Captura | gravando | MMCSS "Capture" | `AcquireNextFrame` (≤ 1 quadro) e NVENC |
| Áudio e varredura de fontes (C++) | gravando | MMCSS "Pro Audio" / normal | WASAPI |
| Escrita | gravando | normal | disco |
| Salvamento | durante um salvamento | normal | disco |

- Canal captura → escrita é limitado. Se encher, descartar até o próximo keyframe e registrar; **nunca** bloquear a captura por causa do disco.
- Parar: comando `Stop` → captura sai do laço e libera o nativo **na própria thread** → escrita drena e fecha → `join`. Nunca destruir o encoder de fora.
- A thread principal **nunca espera** a de controle, e as do gravador nunca esperam a principal: só mandam mensagem. Encerrar é pedido à de controle, que solta o gravador (terminando o salvamento em andamento) e só então chama `exit`. Esperar em qualquer dos dois sentidos seria deadlock.
- Keyframe a cada 2 s é contado no laço de captura, sem timer.

## Estados do gravador

```
Off ──ligar──► Starting ──► Recording ──comando/fonte──► Starting
                  │              │
                  │              ├─ acesso perdido ─► Recovering ─► Recording
                  │              └─ device perdido ─► Recovering (device novo)
                  └─ falhou ─► Failed(motivo) ─► nova tentativa com espera crescente
```

- Configurações que recriam o encoder: qualidade, fps, resolução da fonte, monitor.
- Que reiniciam só o áudio: microfone, redução de ruído, áudio do sistema.
- Que mudam o áudio sem interrupção: programas silenciados, retorno do microfone e valores em dB.
- Que não tocam no nativo: duração, atalho, pasta.
- A UI recebe o estado por evento. Bandeja e UI mostram a mesma fonte de verdade.

## Salvar um clipe

1. Atalho → comando para a captura, que espera 120 ms (últimos quadros ainda no encoder, ADR 0009) e repassa à escrita. Ela tira um **snapshot** do índice, do keyframe que cobre a duração pedida até o instante do atalho. Com a tela parada, o último quadro é esticado até esse instante.
2. A thread de salvamento lê as amostras do anel e escreve `<nome>.mp4.part`.
3. Depois de ler cada quadro, confere se ele não foi sobrescrito. O anel tem 2× a duração + 32 MB, então a folga é da ordem da própria duração.
4. Grava o `moov`, fecha, renomeia para `.mp4`, toca o som e emite `clip-saved`.
5. Falhou: apaga o `.part` e avisa por notificação nativa.

A gravação continua durante todo o processo. No ocs-screen o salvamento é síncrono.

## Janela e segundo plano

- Uma janela (`main`) com biblioteca, editor e configurações. Criada sob demanda e destruída ao fechar.
- O atalho global só fica registrado com a gravação ligada, para não tomar a combinação de outro programa à toa.
- `runInBackground = true`: fechar destrói a janela e o app segue na bandeja. `false`: fechar encerra o app, parando a gravação com ordem.
- Na última janela destruída, chamar o trim de working set (mesma técnica do ocs-tools, ADR 0004 de lá).
- `--background` (usado pelo autostart) sobe sem janela.
- Segunda execução abre a janela da instância existente.

## Configurações

`settings.json` em `app_config_dir`, com `schema` numérico e migração explícita. Escrita atômica (arquivo temporário + rename). Valor inválido volta ao padrão daquele campo, sem descartar o resto.

| Campo | Padrão | Notas |
|---|---|---|
| `recording.enabled` | `false` | Grava o buffer enquanto o app roda |
| `recording.shortcut` | `Alt+Shift+C` | Igual ao ocs-screen; se os dois brigarem, mostrar o conflito |
| `recording.durationSec` | `30` | 15, 30, 60 |
| `recording.quality` | `high` | `high`, `max` |
| `recording.fps` | `60` | 30, 60 |
| `recording.monitor` | `null` | `null` = principal. Caminho do dispositivo; ausente, grava o principal |
| `recording.systemAudio` / `mic` / `micDenoise` | `true` / `true` / `true` | |
| `recording.mutedApps` | `[]` | Executáveis fora do clipe |
| `recording.micReturn` | `false` | Som do NVIDIA Broadcast, Voicemeeter e parecidos, que repetiria a voz |
| `recording.micGainDb` | `0` | −20 a 20 |
| `recording.micDenoiseDb` | `40` | 6 a 60: quanto o ruído é atenuado |
| `recording.micGate` / `micGateDb` | `false` / `-50` | Mudo abaixo do limite, −70 a −20 |
| `output.folder` | `null` | `null` = `Vídeos\OCS Clips` |
| `app.runInBackground` | `null` | `null` = perguntar ao fechar pela 1ª vez (ADR 0005) |
| `app.autostart` | `false` | |

## Segurança

- Comandos que recebem clipe recebem o **nome**, nunca caminho. O Rust resolve dentro da pasta, recusa separador, `..` e extensão diferente de `.mp4`.
- Vídeo chega ao `<video>` por protocolo próprio com suporte a `Range`, limitado à pasta de clipes.
- Cada janela só tem as permissões Tauri que usa. CSP sem origem remota.
- O app não faz rede, exceto a checagem de atualização.
- A gravação captura tudo que aparece na tela: a bandeja sempre mostra se está gravando.
