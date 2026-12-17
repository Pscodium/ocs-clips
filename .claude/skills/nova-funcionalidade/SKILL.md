---
name: nova-funcionalidade
description: Começa uma funcionalidade nova do ocs-clips, vinda de docs/ideias.md ou pedida pelo usuário, conferindo custo em segundo plano, camada certa e como será simulada antes de escrever código. Usar quando o usuário disser "quero X no app", "faz a ideia Y", "/nova-funcionalidade" ou escolher itens de docs/ideias.md.
---

# Nova funcionalidade

## Antes do código
1. Ler a linha em `docs/ideias.md` e os ADRs do tema. Ver se está fora de escopo no `CLAUDE.md`.
2. Responder, em uma linha cada:
   - **Custa algo em segundo plano?** Se sim, redesenhar.
   - **Custa algo por quadro durante a gravação?** Quanto, e como será medido?
   - **Funciona com a janela fechada?** Salvar e gravar não podem depender da webview.
   - **O que acontece no fallback** (sem NVENC, sem microfone, Windows 10)?
   - **Muda configuração ou arquivo já existente?** Skill `prod-changes`.
3. Escolher a camada mais baixa que resolve, sem subir lógica:

   | Precisa de | Camada |
   |---|---|
   | GPU, driver, WASAPI | `native/` + ABI |
   | Regra de gravação, arquivo, corte | `crates/clip-core` |
   | Bandeja, atalho, janela, sistema | `src-tauri` |
   | Só apresentação | `ui/` |

4. Perguntar ao usuário **apenas** o que muda o produto: padrão ligado ou desligado, onde aparece, o que fazer em conflito. Recomendar uma opção.

## Durante
- Menor fatia útil primeiro, com valor visível.
- Recurso que pesa vem desligado por padrão, com o custo dito na própria opção.
- Skill `decision` se houver dependência, exceção a princípio ou mudança de ABI.

## Ao terminar
1. Skill `simulacao`: cenários afetados e um novo, se a funcionalidade trouxer um risco novo.
2. `docs/perf.md`, se tocou captura, gravação ou segundo plano.
3. `docs/ideias.md` (mover para Escolhidas ou Descartadas com motivo) e `CHANGELOG.md`.
4. Dizer o que não foi validado.
