---
name: semver
description: Decide o número da próxima versão do ocs-clips (major, minor ou patch) e justifica cada mudança. Usar SEMPRE que for sugerir, citar ou planejar uma versão ("vai na 0.3.0", "isso é patch?"), no passo de versão da skill release e ao planejar mudança que quebra configurações ou clipes existentes.
---

# Versionamento

Uma versão só, do app. Sobe apenas na skill `release`.

## Como decidir
`git log $(git describe --tags --abbrev=0)..HEAD --oneline` e os diffs. Classificar **cada** mudança e usar o maior nível.

| Nível | Quando | Exemplos |
|---|---|---|
| **MAJOR** | Quebra quem atualiza ou exige ação | Configurações perdidas sem migração; deixa de abrir clipes antigos; corta Windows ou driver suportado; remove recurso usado |
| **MINOR** | Recurso ou comportamento novo visível | Nova fonte de captura; nova qualidade; tela nova; opção nova |
| **PATCH** | Correção ou ajuste interno | Bug; desempenho; texto; visual de tela existente; dependência; segurança sem mudar o uso |

- Enquanto `0.x`: o que seria MAJOR sobe o MINOR, com aviso em destaque no changelog.
- Só `docs`, `test`, `ci`, `chore` ou `refactor`: normalmente não há release. Perguntar.
- Na dúvida entre dois níveis, mostrar a classificação e perguntar. Não subir "por garantia".
- Subiu MINOR, PATCH volta a 0. Nunca reaproveitar tag publicada.

## Como apresentar
```
Última: v0.2.1 → Sugerida: v0.3.0 (MINOR)
- Captura de janela → recurso novo → MINOR
- Som de confirmação atrasado → correção → PATCH
Maior nível: MINOR.
```
Se o plano mudar de nível no meio da tarefa, avisar.
