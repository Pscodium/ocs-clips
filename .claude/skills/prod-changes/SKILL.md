---
name: prod-changes
description: Avisa o usuário, antes de terminar a tarefa, quando uma mudança afeta quem já tem o app instalado ou exige ação fora do código — formato de settings.json, clipes antigos, updater e chaves, secrets do Actions, autostart, requisito mínimo de Windows ou driver. Mantém a tabela de versões. Usar ao mexer em settings, pastas e nomes de arquivo, identifier, tauri.conf.json, updater, .github/workflows ou requisitos.
---

# Mudanças que saem do código

O app não tem backend. "Produção" é o PC de quem instalou, mais o pipeline de release. **Nada que exija ação ou quebre uma instalação pode ficar só no diff.**

## Quando avisar

| Mudança | Verificar e dizer |
|---|---|
| Campo de `settings.json` novo, renomeado ou com outro padrão | Migração por `schema`? Arquivo da versão anterior continua válido? O que muda para quem não mexer em nada? |
| Pasta ou nome dos clipes | Clipes antigos continuam aparecendo? |
| Formato do MP4 | Clipes de versões anteriores e do ocs-screen ainda abrem e cortam? |
| `identifier`, nome do binário, chave pública do updater | **Quebra configurações, autostart ou a atualização.** Parar e perguntar |
| Autostart ou segundo plano | Muda a escolha que o usuário já fez? Não pode |
| Requisito mínimo (Windows, driver NVIDIA, CPU) | Quem fica de fora, e o que essa pessoa vê |
| Secret novo no Actions | Nome, onde obter e o comando `gh secret set NOME`. Nunca pedir o valor no chat |
| Dependência baixada no build | Commit e SHA-256 fixos? |

Teste de atualização: copiar o `settings.json` da versão publicada para uma pasta de scratch e abrir com a nova.

## Formato no relatório
```
## Ação necessária
- [secret] Cadastrar `NOME` no Actions. Sem ele a release não assina.
- [migração] `quality: "standard"` vira `high` na primeira abertura.
```
Sem nada disso, não criar a seção.

## Versões

| Versão | Estado | Observação |
|---|---|---|
| 0.1.0 | Estável | Primeira versão |
| próxima | Em desenvolvimento | Campos novos em `recording`, todos com padrão: sem migração. Clipe passa a ter até 3 faixas de áudio; os de uma faixa seguem abrindo. Retorno do microfone sai do clipe por padrão. `app.savePopup` novo (padrão `true`). Cortes vão para `.originais/` na pasta dos clipes (ADR 0011) |

Estados: **Estável**, **Depreciada** (funciona, com corte previsto), **Sem atualização automática** (precisa reinstalar). Atualizar a cada release, no mesmo commit. Corte de suporte: skill `semver`.
