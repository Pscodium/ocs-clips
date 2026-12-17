# 0009 — Encode NVENC sem espera na thread de captura

- **Status:** Aceita
- **Data:** 2026-12-17
- **Etapa do roadmap:** 0

## Contexto
O código herdado esperava cada quadro sair do NVENC antes de buscar o próximo. Com a GPU saturada, o encode ora leva 1,6 ms, ora só roda no fim do quadro do jogo (~27 ms). O estado muda de uma execução para outra, com os mesmos binários, mesmo com a prioridade de GPU em tempo real aceita. A causa não foi identificada; reiniciar o Windows não resolve. No estado lento, o monitor perdia quadros.

## Decisão
`NvencPipeline` envia o quadro e volta. Os pacotes prontos saem na volta seguinte do laço, com o timestamp do próprio quadro. Até 4 quadros em voo; com todos ocupados, espera no máximo um intervalo de quadro e recusa, sem travar. Usa os eventos de conclusão que o wrapper da NVIDIA já cria, sem alterar o vendor e sem thread nova.

Monitor com GPU saturada, alternando as duas versões cinco vezes: tempo preso por quadro de 27,4 para 0,16 ms; quadros pulados de 0, 1, 1, 1, 2 para 1, 0, 0, 0, 0.

## Alternativas consideradas
- **Thread própria para o encode** — exigiria dividir o contexto D3D11 entre threads, o que a regra de ouro evita.
- **Esperar um estado melhor da GPU** — não controlamos quando ele acontece.

## Consequências
- Positivas: a captura não depende mais da duração do encode.
- Negativas: ~35 MB privados e três texturas de vídeo a mais. O pacote sai ~16 ms depois do quadro (até ~57 ms com a GPU saturada), irrelevante para clipe. **Quem salvar precisa contar com até 4 quadros ainda em voo** (etapa 1).
- MFT e CPU continuam síncronos.
- Custo em idle: nenhum.
- Como reverter: `TakeReady` com espera logo depois de `Send`.
