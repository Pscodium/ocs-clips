---
name: simulacao
description: Valida e mede o ocs-clips de verdade, sem suíte de testes — captura, NVENC e fallbacks, áudio, MP4 salvo, sincronia A/V, memória, crash e corte, usando clips-sim, o jogo sintético gamesim e ffprobe. Usar ao investigar stutter, quadro perdido, dessincronia, crash, arquivo inválido ou consumo, e depois de mexer em native/, crates/ ou na gravação em src-tauri/.
---

# Simulação

Política e critérios em `docs/simulacao.md`. Armadilhas nativas em `docs/captura-nativa.md`.

**Não criar suíte de testes.** Surgiu um bug de captura, áudio ou arquivo? Reproduzir com uma simulação, corrigir, rodar de novo.

> `clips-sim` já tem `encode`, `audio`, `clip`, `chaos` e `count`. Falta `trim` (etapa 5). Se o subcomando necessário faltar, criá-lo faz parte da tarefa.

## Antes de rodar
1. **Avisar o usuário** o que vai abrir na tela, se faz som e quanto dura. Esperar o ok quando abrir janela ou tomar a tela.
2. Saída só no scratchpad. Ela contém a tela e o áudio reais: não abrir quadros fora da área do gamesim e **apagar no fim**.
3. Microfone desligado, a não ser que o usuário peça.
4. Não medir desempenho com outra simulação ou compilação rodando junto.

## Ferramentas
```sh
S=.claude/skills/simulacao
cmd //c "$(cygpath -w $S/gamesim/build.cmd)"        # uma vez; gera gamesim.exe (ignorado no git)
sh scripts/fetch-vendor.sh                          # uma vez; RNNoise e Opus
cargo build --release -p clips-sim                  # erro de C++: `rtk proxy cargo build … -vv`
```

### Captura com fonte conhecida
Abre e fecha o gamesim sozinho, mede o FPS dele antes e durante, conta quadros pulados e apaga o vídeo:
```sh
G=$S/gamesim/gamesim.exe; SIM=target/release/clips-sim.exe
$SIM encode --gamesim $G --source window               # GPU livre
$SIM encode --gamesim $G --source window --load 12000  # GPU saturada
$SIM encode --gamesim $G --source monitor              # o caminho padrão do app
$SIM audio
$SIM chaos --gamesim $G                                # alterna monitor e janela
```
Cada `encode` leva ~16 s. Pela janela, o vídeo só contém o gamesim.

### gamesim: fonte conhecida
```sh
$S/gamesim/gamesim.exe --fps 60 --load 4000 --seconds 12
```
Imprime `gamesim fps=N` por segundo e desenha o número do quadro em binário.
- `--load`: 0 leve · 4000 pesado · 12000 satura uma RTX 3060 (~33 fps).
- `--fullscreen --width 1920 --height 1080`: tela cheia exclusiva, que **não** é capturável. Serve para testar o aviso.
- `--draws 1` é patológico e não representa jogo.

### Quadros perdidos em um arquivo
```sh
$SIM count <scratch>/out.mp4 <x> <y>
```
`x y` = canto da área cliente do gamesim dentro do vídeo. Capturando o monitor: posição na tela. Capturando a janela: `1 31`. Perfeito: `skipped 0`, `duplicates 0`, `encoded_frames == game_frames_in_span`.

### Sincronia
Abrir `.claude/skills/simulacao/scripts/av-clock.html` num Chrome separado, com `--autoplay-policy=no-user-gesture-required --disable-backgrounding-occluded-windows --disable-renderer-backgrounding` e `--user-data-dir` no scratchpad. Gravar ~10 s e comparar flash (`ffmpeg -vf signalstats`, brilho por quadro) com bipe (`-af silencedetect`). Meta: ±60 ms, estável. Faz som: avisar.

### Arquivo
```sh
ffprobe -v error -show_streams -show_format -of json out.mp4
ffmpeg -v error -i out.mp4 -f null -                # sem saída = decodifica inteiro
ffprobe -v error -select_streams v -show_entries frame=pict_type -of csv=p=0 out.mp4 | sort | uniq -c
```
Esperado: 1º quadro `I`, nenhum `B`, cor `bt709`, áudio Opus 48 kHz estéreo.

## Cenários

| Mexeu em | Rodar |
|---|---|
| Captura, encoder, cadência | `encode --gamesim` com `--load 0` e `12000`, janela e monitor |
| Fallback | `OCS_FORCE_MF=1 …` e `OCS_FORCE_MF=1 OCS_NO_HW_MFT=1 …` |
| Áudio | `audio` e sincronia |
| Anel, MP4, salvar | `clip` (já confere o arquivo e os quadros durante o salvamento) e `sync.mjs` |
| Threads, estados, troca de qualidade | `chaos` |
| Corte | `trim` com clipe do app, do ocs-screen e um já cortado |
| Suspeita de vazamento | `clip` com `--seconds` bem maior que `--duration` |

Contar o que sobrou depois de `chaos`: threads, arquivos do anel em `%TEMP%` e memória.

## Referências (RTX 3060, do ocs-screen)
- Janela 720p60: 302/302 quadros com GPU livre; 33/33 com GPU saturada.
- Por quadro em 1080p: NVENC 3,2 ms · MFT de hardware 3,8 ms · CPU 7,7 ms.
- Jogo com GPU a ~98%: gravar custa 3 a 5% de FPS.

## Relatar
Comando, JSON, comparação com a referência e **o que não foi validado** (AMD, Intel, híbrido, HDR, jogo real). Número que muda meta ou conclusão vai para `docs/perf.md`. Encerrar só os processos que a simulação abriu, pelo PID.
