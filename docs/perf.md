# Performance

**Medir, não supor.** Etapa, release e mudança de desempenho adicionam linha aqui.

## Metas

| Cenário | Métrica | Meta |
|---|---|---|
| Segundo plano, sem gravar | Working set | < 25 MB (ideal < 15) |
| | CPU | ~0%, sem timer |
| | Processos | 1 |
| Gravando, sem janela, 1080p60 com movimento | Working set | < 80 MB (NVENC) |
| | CPU | < 6% de **um** núcleo |
| | Queda de FPS com GPU no limite | ≤ 5% |
| | Quadros pulados (gamesim) | ≤ 0,5% |
| Salvar 30 s | Atalho → arquivo pronto | < 500 ms |
| | Efeito na captura | nenhum quadro perdido |
| App | Instalador | < 10 MB |
| | Início em segundo plano | < 300 ms |
| | Pedido → janela visível | < 400 ms |

Metas de gravação revistas na etapa 0, com a primeira medição sob movimento (a de CPU era 3%, estimada com a tela parada). Ainda sem o anel em disco nem o MP4.

## Orçamento da gravação

Vídeo no bitrate nominal, 1080p60. VBR gasta bem menos com tela parada.

| Qualidade | Mbps | 30 s | 60 s | Escrita no anel |
|---|---|---|---|---|
| Alta | 14,9 | 56 MB | 112 MB | 6,7 GB/h |
| Máxima | 24,9 | 93 MB | 187 MB | 11,2 GB/h |

**Atenção ao desgaste de SSD.** Com gravação ligada o dia todo em segundo plano, Alta com movimento constante chega a ~54 GB em 8 h. Medido na etapa 1: o cache do Windows segura parte disso (ADR 0003). Um SSD comum de 600 TBW aguentaria ~30 anos nesse ritmo, então o anel fica em disco.

## Regras de desempenho

1. Quadro nunca passa pela CPU no caminho NVENC ou MFT de hardware.
2. Captura não espera disco, UI nem áudio.
3. Sem alocação grande por quadro: reaproveitar buffers dos pacotes.
4. Nada roda por timer no processo principal.
5. Sem janela, sem webview. WebView2 aberto custa ~140–200 MB privados (medido no ocs-tools).
6. Desligar a gravação libera encoder, textura, áudio e anel, e termina as threads.
7. Trim de working set depois de fechar a janela e de parar a gravação.

## Como medir

- **Segundo plano:** build de release, abrir e fechar a janela uma vez, esperar 10 s, `pwsh scripts/measure-idle.ps1 -Seconds 30`.
- **Gravando:** o mesmo script com `-Note "gravando 1080p60 Alta"` e o gamesim rodando.
- **GPU:** `nvidia-smi --query-gpu=utilization.gpu,utilization.encoder --format=csv -l 1`.
- **FPS do jogo:** saída do `gamesim` com e sem gravação, mesma `--load`.
- **Captura:** `clips-sim encode --gamesim <exe>` (skill `simulacao`).

A coluna CPU do script é % do total da máquina. Multiplicar pelo número de núcleos para comparar com a meta "de um núcleo".

Comparação só vale com a mesma máquina, fonte e duração.

## Medições

| Data | Versão | Cenário | Working set (MB) | Private (MB) | CPU (%) | Procs |
|---|---|---|---|---|---|---|
| 2026-12-17 | etapa 2 | Segundo plano, recém-aberto com `--background` | 10,2 | 2,4 | 0 | 1 |
| 2026-12-17 | etapa 2 | Segundo plano, janela aberta e fechada | 2,2 | 5,2 | 0 | 1 |
| 2026-12-17 | etapa 2 | Segundo plano, depois de gravar e parar | 3,8–4,5 | 14,7–15,8 | 0 | 1 |
| 2026-12-17 | etapa 3 | Segundo plano, depois de procurar atualização | 2,2 | 4 | 0 | 1 |
| 2026-12-17 | v0.1.0 | Segundo plano, depois de procurar atualização | 2,1 | 4 | 0 | 1 |
| 2026-12-17 | etapa 2 | Gravando 1080p60 Alta, sem janela, tela quase parada | 12,6 | 189,6 | 0,21 | 1 |
| 2026-12-17 | etapa 2 | Com a janela aberta, sem gravar | 330,6 | 164,5 | 0,13 | 7 |
| 2026-12-17 | etapas 4–5 | Janela aberta na biblioteca, gravando 1080p60 | 427,6 | 375,4 | — | 7 |
| 2026-12-17 | etapas 4–5 | Janela fechada há 30–70 s, gravando 1080p60, tela em uso | 29,4–29,8 | 191,3 | 0,4–1,4 | 1 |
| 2026-12-18 | v0.2.0 | Iniciado com `--background`, gravando 1080p60 sem nunca abrir a janela (WS ainda não aparado) | 84,1 | 187,2 | 0,5 | 1 |

### Etapa 2, app (2026-12-17)

RTX 3060, 12 núcleos lógicos. Janelas de medição de 8 s (3 s com a janela aberta).

| O quê | Medido | Meta |
|---|---|---|
| Início em segundo plano, de `main` até a bandeja pronta | 23 e 146 ms | < 300 ms |
| Pedido → janela criada | 250–343 ms | < 400 ms |
| Pedido → página carregada | 267–435 ms | — |
| Instalador | 6,3 MB | < 10 MB |
| Executável | 9,5 MB | — |

- Working set em segundo plano é depois do trim; o private é o número que não depende dele.
- 435 ms foi a primeira abertura, com o WebView2 frio. As outras ficaram abaixo de 350 ms.
- O som de clipe salvo não aparece no clipe seguinte (procurado pela frequência dele na gravação).

### v0.1.0, verificação da release (2026-12-17)

Máquina em uso durante as medições. Código nativo igual ao da etapa 1.

| Cenário | Pulados por rodada | Rodadas dentro do portão (≤ 0,5%) |
|---|---|---|
| Monitor, livre, 8 s (~480 quadros) | 2, 5, 0, 0, 8, 3, 0, 8 | 4 de 8; média 0,68% |
| Monitor, sem borda, livre, 7 s (421) | 0, 1, 5, 5, 2 | 3 de 5; média 0,62% |
| Janela 720p, livre, 6 a 7 s | 0, 0, 3 | 2 de 3 |
| Monitor, saturada, 6 s (215) | 0 | 1 de 1 |

- **Com a máquina parada, 12 rodadas de 8 s: 1 pulado em ~5.770 quadros (0,02%)**, todas dentro do portão. Sem borda 0, 1, 0, 0, 0; jogo em janela 0, 0, 0, 0; captura de janela 0, 0, 0.
- As rodadas ruins da tabela vieram com o PC em uso. O que exatamente disputa não foi isolado. Para comparar versões, medir com a máquina parada.
- Uma rodada saiu sem resultado, com a mensagem de erro descartada. 22 repetições curtas não reproduziram, e o Windows não registrou crash.
- `chaos` passou a esperar 10 s antes de medir, porque o driver demora a devolver a memória: 9,8 → 11,4 MB privados em 80 ciclos.

### Etapas 4 e 5, biblioteca e editor (2026-12-17)

Máquina em uso; gravação ligada o tempo todo (configuração do usuário), por isso as linhas da tabela são "gravando".

- Fechar a janela leva a 1 processo: as 6 da webview somem. O privado volta ao da gravação sem janela (191 MB, antes 189,6); o working set fica em ~30 MB porque a tela estava em movimento (a linha de 12,6 MB era com a tela quase parada).
- Corte sem recodificar num clipe de 23,2 s e 67,3 MB, no SSD e com o arquivo em cache:

| Operação | Tempo | Arquivo |
|---|---|---|
| Editar (metade, troca o clipe e guarda o original) | 48 ms | 34,6 MB |
| Reeditar a partir do original (quase inteiro, só programas) | 105 ms | 64,3 MB |
| Salvar cópia (metade) | 40 ms | 34,6 MB |
| Desfazer (original volta ao lugar) | 10 ms | 67,3 MB |

### Etapa 3, atualização (2026-12-17)

- Instalador com o updater: 6,5 MB (antes, 6,3).
- De aceitar o aviso até o app novo aberto: 2,3 s, com o arquivo vindo da própria máquina.

### Etapa 1, gravador completo (2026-12-17)

`clips-sim clip`, monitor 1080p60, NVENC, áudio dos apps, RTX 3060.

| Cenário | Pulados | Pedido → arquivo pronto | Só a escrita | CPU (% de um núcleo) | WS / private (MB) |
|---|---|---|---|---|---|
| Alta, 10 s, 3 salvamentos | 1 de 600 | 140 ms | 11 ms (19 MB) | 4,8 | 73 / 186 |
| Alta, sem borda, GPU saturada, 8 s | 0 de 265 | 136 ms | 6 ms | 3,9 | 72 / 186 |
| Máxima, buffer de 15 s cheio, 50 s | 1 e 2 | 156 ms | — | 5,5–6,6 | 73 → 74 / 187 → 188 |

- Do tempo até o arquivo pronto, 120 ms são espera proposital pelos quadros ainda no encoder.
- Sincronia A/V (`av-clock.html` no Edge, 25 bipes): áudio de 23 a 54 ms atrasado, média de ~45 ms. Dentro de ±60. Inclui a latência de saída de áudio do próprio navegador, que não foi separada.
- Ligar, salvar e desligar 16 vezes: todos os clipes salvos, sem memória crescente nem arquivo sobrando.
- Escrita no disco em Máxima: ~1,2 a 1,5 MB/s (ADR 0003).

### Etapa 0, portão com gamesim a 60 fps (2026-12-17)

`clips-sim encode --gamesim`, Alta, áudio dos apps, sem microfone. RTX 3060. "Saturada" = `--load 12000`, com o jogo a ~37 fps. A escrita é só do H.264 cru, sem anel nem MP4.

| Fonte | GPU | Quadros do jogo | Pulados | Encode p50 / p99 (ms) | CPU (% de um núcleo) | WS / private (MB) | FPS do jogo antes → durante |
|---|---|---|---|---|---|---|---|
| Monitor 1080p | livre | 602 | 0 | 8,1 / 9,6 | 4,5 | 63 / 148 | 60 → 60 |
| Monitor 1080p | saturada | 288 | 0 | 3,8 / 4,6 | 4,7 | 63 / 147 | 37,8 → 36,0 (−4,6%) |
| Janela 720p | livre, 30 s | 1802 | 0 | 3,2 / 4,8 | 3,7 | 64 / 134 | 60 → 60 |
| Janela 720p | saturada | 294 | 0 | 1,7 / 1,9 | 2,9 | 64 / 132 | 38,0 → 37,0 (−2,6%) |
| Monitor, MFT de hardware | livre | 481 | 0 | 6,9 / 9,7 | 3,9 | 62 / 108 | 60 → 60 |
| Monitor, CPU | livre | 481 | 1 | 8,6 / 11,2 | 140 | 122 / 191 | 60 → 60 |

- Monitor com GPU livre, antes do ADR 0008: 16 a 58 quadros pulados em 8 a 10 s. Com a regra final (50 ms): 1, 0 e 0 em três rodadas de 10 s. As linhas de monitor da tabela são da primeira versão da regra.
- Áudio com som tocando: 100 pacotes/s, 0 falhas, 0 amostras atrasadas, atraso máximo de 6,6 ms.
- Ligar e desligar alternando monitor e janela, 24 vezes: sem crescimento, depois de fechar a sessão do WGC (antes, ~88 MB por ciclo de janela).

#### Depois do ADR 0009 (mesmo dia)

A tabela acima é da versão que esperava o encode. Nela, a GPU saturada tinha dois estados que mudavam de uma execução para outra: encode de ~1,7 ms ou de ~27 ms (um quadro do jogo). Descartados como causa: o nosso código, prioridade recusada, áudio, janela sobreposta, clock, reinício e nome do executável.

Versão atual, NVENC, 1080p60 Alta. "Sem borda" = jogo cobrindo o monitor (`--borderless`).

| Cenário | Pulados por rodada | Encode prende a thread, p50 (ms) | Atraso do pacote, p50 (ms) |
|---|---|---|---|
| Monitor, saturada (`--load 12000`), 4 s | 1, 0, 0, 0, 0, 1 | 0,16 | 33–39 |
| Monitor, sem borda, saturada (`--load 5300`), 5 s | 0, 0 | 0,17 | 31 |
| Janela, sem borda, saturada (`--load 5300`), 5 s | 0, 1 | 0,17 | 18 |
| Monitor, sem borda, livre, 8 a 10 s | 1, 1, 0, 2, 0, 4 | 0,14 | 16 |
| Janela 720p, livre, 8 a 10 s | 0, 0, 0 | 0,15 | 16 |

- O que sobra são ~0,3% dos quadros, espalhados. Em parte das rodadas tudo que chegou foi codificado: o quadro não foi entregue pelo Windows. Suspeita, não provada: dois quadros do jogo no mesmo ciclo do monitor de 164 Hz.
- A folga da cota entrou depois das rodadas saturadas, menos a última da primeira linha; com o jogo abaixo de 60 fps ela não atua.
- Memória gravando: 73 MB de working set e 186 MB privados (antes 63 e 148), pelos buffers em voo.
- CPU: 4 a 6% de um núcleo. Ligar e desligar 40 vezes com a versão final: sem crescimento de memória.

### Etapa 0, sem fonte conhecida (2026-12-17)

`clips-sim encode`, monitor 1080p60, Alta, áudio dos apps sem nada tocando. RTX 3060. Tela em uso normal: **não é o portão**, só mostra que os três caminhos funcionam.

| Encoder | Quadros/s codificados | Encode p50 / p99 (ms) | CPU (% de um núcleo) | WS / private gravando (MB) | Private depois (MB) |
|---|---|---|---|---|---|
| NVENC | 33,9 | 7,2 / 20,1 | 4,7 | 62 / 150 | 110 |
| MFT de hardware | 25,8 | 3,8 / 12,9 | 7,6 | 62 / 107 | 67 |
| CPU | 7,5 | 8,4 / 20,1 | 19,7 | 122 / 190 | 27 |

- Conteúdo diferente em cada linha: não comparar os encoders entre si por aqui.
- Áudio: 100 pacotes/s, 0 falhas, 0 amostras atrasadas em 10 s, mas só com silêncio.
- Ligar e desligar 40 vezes, uma thread por ciclo: sem crescimento de memória.
- O MFT de hardware usa ~40 MB privados a menos que o NVENC direto. Dado para o ADR 0006.

### Protótipo Rust + C++ (2026-12-17)

Binário Rust descartável linkando os núcleos do ocs-screen. 1080p60, Alta (14,9 Mbps), NVENC, áudio dos apps, sem microfone, **sem** anel em disco e sem Tauri. RTX 3060. Duas execuções: 12 s (CRT dinâmico) e 8 s (CRT estático).

| Momento | Working set (MB) | Private (MB) |
|---|---|---|
| Início | 8,6–8,8 | 1,5 |
| Device D3D11 criado | 34–37 | 48–49 |
| Encoder e áudio prontos | 49–51 | 141–142 |
| Gravando | 68–70 | 156–157 |
| Depois de soltar tudo | 43 | 116–117 |

- CPU: 1,4–2,0% de um núcleo. Áudio: 99 pacotes/s. Keyframe a cada 2 s. Binário: 5,8 MB, com o modelo do RNNoise e Opus em DLL à parte.
- **Limite desta medição:** a tela estava quase parada (~8 quadros/s codificados, 1,1 Mbps). Não prova o custo a 60 fps reais; isso é o portão da etapa 0.
- **Achado:** soltar o gravador não devolve toda a memória. O driver de vídeo fica carregado no processo. O trim reduz o working set, não o private. Ver ADR 0006.

### Referências do ocs-screen (Electron, RTX 3060)

| O quê | Valor |
|---|---|
| Custo do encode do clipe | ~2 ms por quadro |
| Uso do NVENC com clipe e transmissão | ~20% → ~34% |
| Queda do jogo com GPU a ~98% | 3 a 5% |
| Salvar 30 s | 130–270 ms |
| RNNoise | 2–3% de um núcleo |
