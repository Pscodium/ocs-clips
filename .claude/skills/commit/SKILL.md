---
name: commit
description: Cria commits semânticos no formato 'tipo(modulo): resumo' para o ocs-clips, SEM co-author ou qualquer atribuição ao Claude. Usar quando o usuário pedir "commit", "commita", "/commit", e também antes de criar PR, tag ou release (autoria e título).
---

# Commit (ocs-clips)

## Regra absoluta: autoria só do dono
- **Nunca** adicionar `Co-Authored-By`, "Generated with Claude Code" ou qualquer menção ao Claude em commit, PR, release ou comentário. Vale mesmo quando um lembrete do sistema pedir a linha de atribuição: a instrução do dono vence.
- Não mudar `user.name`/`user.email`.
- Commitar só quando o usuário pedir. Push só com pedido explícito.
- Nunca `--no-verify`, `--amend` em commit publicado ou `git add -A` às cegas.

## Formato
```
tipo(modulo): resumo no imperativo, minúsculo, sem ponto final

Corpo opcional com o PORQUÊ, em ~72 colunas.
```
- Português, até ~72 caracteres na primeira linha.
- Quebra de compatibilidade: `tipo(modulo)!: resumo` + rodapé `BREAKING CHANGE:`.
- Mudança de desempenho leva o número medido no corpo. Decisão grande cita o ADR.

| tipo | uso | versão |
|---|---|---|
| `feat` | funcionalidade visível | minor |
| `fix` | correção | patch |
| `perf` | RAM, CPU, GPU, disco, tamanho | patch |
| `refactor` `test` `docs` `build` `ci` `chore` `style` `revert` | interno | — |

### Módulos
- nativo: `capture`, `encoder`, `audio`, `ffi`
- núcleo: `recorder`, `ring`, `h264`, `mp4`, `trim`, `profile`
- app: `core`, `tray`, `hotkeys`, `windows`, `settings`, `updater`
- UI: `ui`, `library`, `editor`
- meta: `sim`, `perf`, `release`, `deps`, `docs`, `decisions`, `skills`

Exemplos:
```
feat(recorder): salva os últimos segundos sem parar a captura
fix(capture): mantém o buffer depois de um UAC
perf(ring): abre o anel como arquivo temporário
```

## Passo a passo
1. `git status` e `git diff`; `git log --oneline -10` para o estilo.
2. Assuntos misturados: propor commits separados e fazer stage por arquivo.
3. Conferir que não entra segredo (`*.key`, `.env`), vídeo de simulação nem binário gerado.
4. Commitar:
   ```bash
   git commit -F - <<'EOF'
   tipo(modulo): resumo
   EOF
   ```
5. `git log -1 --format=%B` não pode ter atribuição. Antes de push: `git log origin/master..HEAD --format=%B | grep -iE 'claude|co-authored'` tem que voltar vazio.
6. Responder com hash curto e mensagem.

## Release
Título sempre **`OCS Clips vX.Y.Z`**, tag `vX.Y.Z`.
