# 0007 — Simulação em vez de suíte de testes

- **Status:** Aceita
- **Data:** 2026-12-17
- **Etapa do roadmap:** 0

## Contexto
O ocs-tools acumulou dezenas de specs e2e, controle de pendências por hash e CI próprio. O usuário pediu para não repetir isso e usar simulação, como no ocs-screen.

## Decisão
Validar rodando o pipeline real com `clips-sim` contra fontes conhecidas. Teste unitário só para formato binário puro. Sem e2e de UI. Política completa em `docs/simulacao.md`.

O simulador é Rust e usa `clip-core` direto, então exercita exatamente o código do app, sem abrir Tauri.

## Alternativas consideradas
- **E2E com tauri-driver** — lento, quebra quando o usuário mexe no mouse e não enxerga captura, encode ou sincronia.
- **Scripts em Node, como no ocs-screen** — dependiam do addon; aqui não há addon. Só o contador de quadros foi mantido em JS.

## Consequências
- Positivas: pouco código de teste e sinal que importa.
- Negativas: regressão de UI só aparece no checklist manual; captura não roda no CI, que não tem GPU.
- Custo em idle: nenhum; `clips-sim` não vai no instalador.
- Como reverter: nada impede acrescentar testes onde surgir necessidade real.
