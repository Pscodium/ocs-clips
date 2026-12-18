# 0012 — Aviso de clipe salvo nativo e barra de título própria

- **Status:** Aceita
- **Data:** 2026-12-17
- **Etapa do roadmap:** 4

## Contexto
Ao salvar pelo atalho, no meio do jogo, só o som confirmava; falhas viravam notificação do Windows, que o modo de jogo do Windows esconde. O usuário pediu um balão como o do Discord, para sucesso e falha. Pediu também que a janela não tivesse a faixa da barra de título do Windows, de outra cor.

## Decisão
**Aviso:** `ocs_toast_show` (`native/src/Toast.cpp`) cria uma janela Win32 com GDI, por cima de tudo, sem foco e sem clique (`WS_EX_NOACTIVATE | WS_EX_TRANSPARENT`), no canto da tela da janela da frente. Ela vive numa thread própria só enquanto aparece (~4 s) e um aviso novo substitui o anterior. Aparece se a janela do app não estiver em foco; com ela em foco, o balão é o da página. Falha aparece sempre; sucesso pode ser desligado em Aplicativo.

**Barra:** a janela é criada sem decoração e com sombra; `ui/shared/TitleBar.svelte` desenha arrastar, minimizar, maximizar, fechar e o botão de atualização, na cor do app.

## Alternativas consideradas
- **Notificação do Windows** — some no modo de jogo e na central de notificações; não parece o Discord.
- **Webview para o aviso** — dezenas de MB e centenas de ms para um balão; contraria os princípios 3 e 4.
- **Pintar a barra do Windows com `DWMWA_CAPTION_COLOR`** — uma cor só para a barra inteira, que fica sobre a lateral e o conteúdo, de cores diferentes; só no Windows 11.

## Consequências
- Positivas: aviso visível em jogo em tela cheia sem borda, sem tirar o foco; janela integrada como no ocs-screen.
- Negativas: em tela cheia exclusiva de verdade o aviso não aparece (vale o som). Sem a barra do Windows, o menu de layouts ao passar no maximizar não aparece; Win+setas continua.
- Custo em idle: nenhum; a thread do aviso só existe enquanto ele aparece.
- Como reverter: voltar `.decorations(true)` e trocar `capture::toast` por `notify`.
