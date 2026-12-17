# 0003 — Anel de vídeo em arquivo temporário

- **Status:** Aceita, revisada na etapa 1 depois de medir
- **Data:** 2026-12-17
- **Etapa do roadmap:** 1

## Contexto
No ocs-screen, 60 s em Máxima ocupavam ~190 MB de RAM no processo. O anel em disco resolveu isso. Aqui a gravação pode ficar ligada o dia todo, o que torna o volume de escrita relevante: até 6,7 GB/h em Alta e 11,2 GB/h em Máxima com movimento constante.

## Decisão
Manter o anel em arquivo, com índice e áudio em RAM, e abrir com `FILE_FLAG_DELETE_ON_CLOSE`: o sistema apaga mesmo se o app cair.

**Sem** `FILE_ATTRIBUTE_TEMPORARY`. A ideia era evitar a escrita no dispositivo, mas a medição deu o contrário. Máxima com movimento constante, disco todo, alternando: 3,8 e 3,5 MB/s com o atributo, 1,5 e 1,2 sem. Janelas de 22 s: em gravação longa o Windows pode escrever mais do que isso.

## Alternativas consideradas
- **RAM do processo** — sem escrita em disco, mas 56 a 187 MB a mais no app. Pode virar opção, ou padrão para 15 e 30 s, se o atributo não reduzir a escrita.
- **Um arquivo por segmento** — simplifica a sobrescrita, mas cria muitos arquivos pequenos e complica o corte exato.

## Consequências
- Positivas: RAM do processo independe de duração e qualidade; sem arquivo órfão.
- Negativas: depende do comportamento do cache do Windows; com pouca memória livre, grava em disco.
- Custo em idle: nenhum. O arquivo só existe gravando.
- Como reverter: trocar a implementação de `ring`, mantendo a interface.
