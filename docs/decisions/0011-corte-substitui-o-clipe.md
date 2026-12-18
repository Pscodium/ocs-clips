# 0011 — Corte substitui o clipe e guarda o original

- **Status:** Aceita
- **Data:** 2026-12-17
- **Etapa do roadmap:** 5

## Contexto
O editor salvava cada corte como clipe novo (`… (corte).mp4`). A biblioteca enchia de quase-duplicatas, e reabrir um corte não deixava recuperar o que ficou de fora. O usuário pediu o comportamento do Discord: salvar o corte no lugar do clipe e, ao reabrir, ver a linha do tempo do original com o trecho cortado apagado.

## Decisão
**Salvar** troca o arquivo do clipe pelo corte e move o original para `.originais/`, pasta escondida dentro da pasta dos clipes. O corte leva no índice uma caixa nossa, `moov/udta/ocsE`, com versão, som escolhido, início, fim e o nome do original. Os players ignoram a caixa.

Reabrir um corte toca o original (`clip://localhost/original/<nome>`) com as alças no trecho salvo. Salvar de novo corta a partir do original; o trecho inteiro com todo o som desfaz a edição e devolve o original ao lugar. A lixeira leva o corte e o original juntos. **Salvar cópia** continua criando um clipe à parte, sem vínculo.

O corte é escrito em `.edit.part`, sincronizado no disco, e só então os arquivos trocam de nome; se a última troca falhar, o original volta. O corte herda a data de criação do clipe, que passa a ordenar a biblioteca; a de modificação é a de agora, para miniaturas em cache se renovarem.

## Alternativas consideradas
- **Lista de edições num JSON ao lado** — renomear pelo Explorador quebraria o vínculo; a caixa no MP4 vai junto com o arquivo.
- **Original em `AppData`** — trocar a pasta dos clipes ou levar a pasta para outro PC separaria os dois.
- **Edição só como metadado (sem cortar o arquivo)** — o arquivo compartilhado sairia inteiro.

## Consequências
- Positivas: biblioteca sem duplicatas, corte reversível, sem recodificar.
- Negativas: o original ocupa disco até o clipe ir para a lixeira. Apagar `.originais/` à mão deixa os cortes como clipes comuns.
- Custo em idle: nenhum.
- Como reverter: voltar a salvar como clipe novo; cortes já feitos continuam tocando em qualquer player.
