# 0001 — Rust + Tauri v2 em vez de Electron

- **Status:** Aceita
- **Data:** 2026-12-17
- **Etapa do roadmap:** 0

## Contexto
A ferramenta de clipes nasceu dentro do ocs-screen, em Electron. Como app próprio, ela passa a maior parte do tempo sem janela, ao lado de um jogo. Electron mantém Chromium e Node vivos mesmo sem interface.

## Decisão
App em **Rust + Tauri v2**, com UI em Svelte 5 criada sob demanda. O TypeScript do gravador, do MP4 e do corte é portado para Rust.

## Alternativas consideradas
- **Electron, reaproveitando quase tudo** — caminho mais curto, mas traz o peso que motivou o projeto. Foi necessário mover o laço de captura para uma worker porque travava a thread principal; em Rust esse problema não existe.
- **Tauri com o TypeScript rodando na webview** — obrigaria a manter a webview viva para gravar. Viola os princípios 3 e 4.
- **UI nativa (egui, Slint)** — sem WebView2 ao abrir, mas o editor precisaria de player próprio de vídeo com áudio e busca. Reavaliar só se a janela ficar pesada demais.

## Consequências
- Positivas: o ocs-tools, com a mesma base, mede ~2,5 MB de working set em segundo plano e instalador de ~2 MB. Tray, atalho, updater e release já têm referência pronta.
- Negativas: portar ~1.500 linhas de TypeScript e refazer as telas, hoje em React.
- Custo em idle: o do ocs-tools, a confirmar na etapa 2.
- Como reverter: o C++ continua independente da casca.
