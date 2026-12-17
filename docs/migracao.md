# Migração do ocs-screen

Origem lida em 2026-12-17, versão 1.10.0 (commit `309a887`). Se o ocs-screen corrigir algo nos arquivos abaixo, trazer a correção para cá também.

## C++: copiar

De `desktop/native/capture-core/` para `native/`:

| Arquivo | Ação |
|---|---|
| `src/CaptureCore.{h,cpp}` | ✅ Copiado, sem o `AcquireFrame` com readback e sem a textura de staging |
| `src/WindowCaptureCore.{h,cpp}` | ✅ Copiado. Já usado pelo simulador; no app, etapa 6 |
| `src/EncoderCore.{h,cpp}` | ✅ Copiado. `SetBitrate` sem uso aqui |
| `src/SoftwareEncoderCore.{h,cpp}`, `src/CodecApiHelper.{h,cpp}` | ✅ Copiado, com checagem de `mfplat.dll` antes do uso |
| `src/AudioCaptureCore.{h,cpp}` | ✅ Copiado. Usamos `InitializeForClip` |
| `src/FramePacer.h`, `src/QpcClock.h` | ✅ Copiado |
| `../transport-core/src/VideoCodecType.h` | ✅ Copiado (só este arquivo do transporte) |
| `vendor/nvenc/` | ✅ Copiado sem alteração |
| `scripts/fetch-rnnoise.sh` | ✅ Virou `scripts/fetch-vendor.sh`, que também baixa o Opus e confere SHA-256 |

Do `addon.cpp`, reescrever em `ffi.cpp` só a lógica útil: prioridade de GPU do processo (`SetProcessGpuPriorityClass`), nome amigável do app (`ExeDescription`, `GetWindowAppName`), tela cheia exclusiva (`IsExclusiveFullscreenActive`), lista de janelas (`ListTopLevelWindows`), reencode de tela parada (`EncodePendingKeyframe`) e recuperação de device (`ResetCaptureDevice`).

**Não trazer:** N-API, `TransportCore`/libdatachannel, tiers high/low/compat, `StoreUpdate.cpp`, miniaturas DWM, `g_d3dMutex`.

Todos os `fprintf(stderr, …)` viraram `OcsLog` (`native/src/Log.h`). Do `addon.cpp` já vieram prioridade de GPU, tela cheia exclusiva e keyframe com tela parada; o nome amigável do app está em `AppName.cpp`; falta a lista de janelas (etapa 6).

## TypeScript: portar para Rust

| Origem (`desktop/src/`) | Destino | Observações |
|---|---|---|
| `main/clipDiskRing.ts` | `clip-core/ring` | Mesma lógica de volta/posição |
| `main/clipRecorder.ts` — `splitAnnexB`, `parseSpsSize`, `buildAvcC` | `clip-core/h264` | Remover zeros finais do NAL e bytes de escape do SPS |
| `main/clipRecorder.ts` — `pushVideo`, `trim`, `dropOverwritten` | `clip-core/timeline` | Trocar array com `splice` por `VecDeque` |
| `main/clipRecorder.ts` — `writeMp4` + lib `mp4-muxer` | `clip-core/mp4` | Escritor próprio (ADR 0004) |
| `main/clipRecorder.ts` — nome e caminho do arquivo | `clip-core/recorder` | `<app> - AAAA-MM-DD HH-MM-SS.mp4`; nome repetido ganha ` (2)` |
| `main/clipRecorder.ts` — `serveClip` | `src-tauri` (protocolo) | Responder `Range` com 206/416 |
| `main/clipStandby.ts` | `clip-core/recorder` | O laço da worker vira a thread de captura. Passagem standby ↔ transmissão some |
| `preload/clipTypes.ts` | `clip-core/profile` + settings | O perfil "standard" sai: dependia do bitrate da transmissão |
| `renderer/src/services/clipEditor.ts` + `mp4box` | `clip-core/trim` | Corte passa a ser no Rust; a UI só manda início e fim |
| `renderer/src/components/ClipEditor.tsx`, `ClipsBrowser.tsx`, `ClipSettings.tsx` | `ui/` em Svelte | Redesenhar; aproveitar atalhos I/O e alças |

## Valores a preservar

| Constante | Valor |
|---|---|
| Keyframe | 2 s |
| Bits por pixel | Alta 0,12 · Máxima 0,20 |
| Limites de bitrate | 6 a 80 Mbps |
| Capacidade do anel | 2 × duração no bitrate nominal + 32 MiB |
| Opus | 48 kHz, estéreo, 10 ms, pre-skip 312 |

Referência em 1080p60: Alta ≈ 15 Mbps, Máxima ≈ 25 Mbps de teto médio. Tela parada gasta muito menos (VBR).

## Melhorar ao portar

Limitações do original que a arquitetura nova permite resolver. Cada uma precisa de medição.

1. **Salvar era síncrono** (130–270 ms). Aqui há thread própria e snapshot.
2. **Fim do clipe com tela parada.** Sem quadro novo, só entra keyframe a cada 2 s, e o clipe termina no último quadro de vídeo. O final pode ficar até ~2 s antes do atalho, cortando áudio. Pedir um quadro de fechamento ao salvar.
3. **Perda de acesso apagava o buffer.** Um UAC joga fora os segundos anteriores. Se a resolução não mudou, recriar só a duplicação e manter encoder e buffer.
4. **Anel órfão após crash** era apagado na abertura seguinte. Abrir com `DELETE_ON_CLOSE` resolve pelo sistema.
5. **Arquivo parcial:** escrever em `.part` e renomear.
6. **Microfone padrão trocado** no meio da gravação não era seguido.

## Compatibilidade

Clipes feitos pelo ocs-screen devem abrir e ser cortados aqui: H.264 + Opus, `moov` no fim, edit list em todas as faixas quando já cortados. Usar um de cada como entrada em `clips-sim trim`.

## Corte sem recodificar

Copiar os pacotes a partir do keyframe anterior ao início e esconder o excesso com edit list (`edts/elst`) em **todas** as faixas, com o mesmo deslocamento. Só no vídeo, player que ignora edit list dessincroniza em até 2 s. Recodificar perdia detalhe visível (SSIM 0,95 contra 1,0).
