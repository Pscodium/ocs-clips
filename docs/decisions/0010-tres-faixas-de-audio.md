# 0010 — Três faixas de áudio no clipe

- **Status:** Aceita
- **Data:** 2026-12-17
- **Etapa do roadmap:** 5

## Contexto
O editor precisa permitir tirar o microfone ou o som dos programas de um clipe já salvo. Com uma mixagem só, isso é impossível depois de gravar.

## Decisão
Com programas e microfone ligados, o mixer codifica três faixas Opus: **mixagem**, **só programas** e **só microfone**. A mixagem é a primeira e a única marcada como ligada; as outras ficam no mesmo grupo alternativo. O nome da faixa no arquivo (`Mix`, `Apps`, `Mic`) diz o que ela é.

Com uma fonte só, ou se uma delas foi ligada ou desligada no meio do trecho, o clipe leva só a mixagem. Um corte com uma fonte só copia a faixa dela como som único.

A prévia do editor usa o mesmo arquivo: o protocolo `clip:` troca, nos bytes servidos, a caixa `trak` das outras faixas por `free`.

## Alternativas consideradas
- **Duas faixas, sem mixagem** — players, Discord e navegadores tocam só a primeira: metade do som sumiria ao compartilhar.
- **Remixar ao salvar ou cortar** — exige decodificar e recodificar Opus, e o decodificador no binário.
- **Arquivos separados ao lado do clipe** — fáceis de perder e de bagunçar na pasta.

## Consequências
- Positivas: o clipe toca normal em qualquer lugar e o corte continua sem recodificar.
- Negativas: dois encoders Opus a mais enquanto grava e até ~0,7 MB a mais por 30 s.
- Custo em idle: nenhum.
- Como reverter: gravar só a mixagem; o leitor já aceita clipe com uma faixa.
