---
name: release
description: Publica uma versão do ocs-clips com título "OCS Clips vX.Y.Z" — versão, changelog, verificações, simulações, build, medição, commit e tag que dispara o CI. Usar SOMENTE quando o usuário pedir explicitamente para publicar/lançar ("publica", "solta a 0.2.0", "/release"). Nunca por iniciativa própria nem como passo final de outra tarefa.
---

# Release "OCS Clips vX.Y.Z"

Pipeline, updater e segredos em `docs/release.md`. **Parar e reportar no primeiro passo que falhar.**

O Claude nunca vê, pede ou grava valor de segredo. Autorização para publicar vale só para esta conversa.

## 0. Pré-condições
- `master`, árvore limpa, sincronizada com `origin` (`git fetch; git status -sb`).
- Existe `.github/workflows/release.yml`. Se não existir, a etapa 3 do roadmap não foi feita: avisar e parar.
- `gh auth status` ok. `gh secret list` mostra `TAURI_SIGNING_PRIVATE_KEY` e `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` (só nomes).
- Nada gerado ou pessoal versionado:
  ```bash
  git ls-files | grep -iE '\.(key|mp4|h264|pdb|obj|exe)$|(^|/)\.env'
  git grep -nIiE 'C:[\\/]+Users[\\/]' -- ':!.claude/skills/release/SKILL.md'
  ```
  Os dois têm que voltar vazios.

## 1. Versão
Skill `semver`. Mostrar a justificativa; o usuário decide. Depois:
```bash
node .claude/skills/release/scripts/bump-version.mjs X.Y.Z
```
Atualiza `package.json`, `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml` e `Cargo.lock`. Conferir o diff.

## 2. Changelog
Mover `## [Não lançado]` para `## [X.Y.Z] — AAAA-MM-DD` e completar. Seções: Adicionado, Corrigido, Desempenho, Alterado, Removido, e "⚠️ Quebra de compatibilidade" no topo. Escrever o efeito para quem usa, sem nome de função ou commit. Deixar um `## [Não lançado]` vazio. Conferir: `node scripts/changelog-section.mjs X.Y.Z`.

## 3. Verificações
Compartilham o diretório `target/`, então os comandos do cargo esperam uns pelos outros. Rodar os do frontend em paralelo com eles.
```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
pnpm check && pnpm build
```

## 4. Simulações (avisar o usuário antes)
Skill `simulacao`. Obrigatórias: `encode`, `audio`, `clip`, `chaos`, `trim`. Se `native/` mudou desde a última tag, também `encode` com GPU saturada e com cada fallback. Percorrer com o usuário o checklist manual de `docs/simulacao.md`.

## 5. Build e medição
```bash
pnpm tauri build
```
- Instalador < 10 MB.
- `pwsh scripts/measure-idle.ps1 -Seconds 30` em segundo plano e gravando. Linhas novas em `docs/perf.md`.
- Fora da meta: avisar antes de continuar.

## 6. Commit e tag
- Conferir a skill `prod-changes`; atualizar a tabela de versões.
- Commit pela skill `commit`, sem co-author: `chore(release): vX.Y.Z`.
- `git tag -a vX.Y.Z -m "OCS Clips vX.Y.Z"`.

## 7. Publicar
Mostrar versão e changelog e perguntar: **"Faço push do commit e da tag vX.Y.Z? Isso dispara o CI da release."** Com o sim:
```bash
git push origin master && git push origin vX.Y.Z
gh run watch $(gh run list --workflow release.yml --limit 1 --json databaseId -q '.[0].databaseId') --exit-status
```
Conferir: título correto, instalador, `.sig` e `latest.json` com URLs `github.com/.../releases/download/...` (senão, `node scripts/fix-updater-urls.mjs vX.Y.Z`).

A release sai como **draft**. Publicar exige novo sim, porque a partir daí todos recebem a atualização:
```bash
gh release edit vX.Y.Z --draft=false
```

## 8. Relatório
Versão, link, tamanho, medições, simulações e o que ficou sem validar.

## Nunca
- Forçar ou recriar tag publicada: corrigir com patch novo.
- Pular simulação "porque é só um patch".
- Imprimir segredo em workflow ou commitar `*.key`.
