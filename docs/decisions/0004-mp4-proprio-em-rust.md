# 0004 — Leitor e escritor de MP4 próprios

- **Status:** Aceita (o escritor está pronto; o leitor vem com o corte, etapa 5)
- **Data:** 2026-12-17
- **Etapa do roadmap:** 1

## Contexto
O ocs-screen usa `mp4-muxer` para gravar, `mp4box` para ler e ainda edita os bytes do arquivo para inserir o edit list. Precisamos de um subconjunto fixo: uma faixa H.264, uma Opus, sem B-frames, `moov` no fim e edit list.

## Decisão
Módulo `clip-core/mp4` próprio, limitado a esse subconjunto. O edit list é escrito direto, sem remendo posterior. Ler os clipes do app e os do ocs-screen; recusar o resto com erro claro.

## Alternativas consideradas
- **Crate pronta** — avaliar no início da etapa 1 antes de escrever. Precisa de Opus (`dOps`), edit list, escrita em fluxo e licença permissiva. Se houver uma que atenda sem peso, ela vence esta decisão.
- **ffmpeg embutido** — dezenas de MB para copiar pacotes. Fica só como ferramenta de simulação.
- **Media Foundation (`IMFSinkWriter`)** — sem controle de edit list, e Opus em MP4 não é caminho suportado garantido.

## Consequências
- Positivas: pequeno, sem dependência, controle total do corte.
- Negativas: formato binário é fácil de errar. É uma das poucas áreas com teste unitário, e toda mudança passa por ffprobe e players reais.
- Custo em idle: nenhum.
- Como reverter: interface pequena, trocável por uma crate.
