# docs/ — memória do ocs-clips

O `CLAUDE.md` na raiz diz **o que** o projeto é e as regras. Aqui ficam o **como** e o **porquê**.

| Arquivo | Para quê | Quando atualizar |
|---|---|---|
| [arquitetura.md](arquitetura.md) | Módulos, threads, fluxo, ABI C, estados | Ao mudar estrutura ou contrato entre camadas |
| [captura-nativa.md](captura-nativa.md) | Armadilhas de DXGI, WGC, NVENC, MF e WASAPI já resolvidas | Ao descobrir ou corrigir comportamento nativo |
| [migracao.md](migracao.md) | Mapa ocs-screen → ocs-clips, o que descartar e melhorar | Ao portar cada peça |
| [padroes.md](padroes.md) | Código, erros, logs, unsafe, comandos, UI | Ao firmar um padrão novo |
| [perf.md](perf.md) | Metas, como medir, histórico de números | Fim de etapa, release e mudança de desempenho |
| [simulacao.md](simulacao.md) | Como validamos sem suíte de testes | Ao criar ou mudar simulação |
| [release.md](release.md) | CI, updater, segredos, versões | Ao mudar o pipeline |
| [ideias.md](ideias.md) | Funcionalidades candidatas | Ao escolher, descartar ou ter ideia |
| [decisions/](decisions/README.md) | ADRs | Ao fechar decisão relevante (skill `decision`) |

## Scripts
- `scripts/measure-idle.ps1`: RAM e CPU do app + filhos; imprime linha para `perf.md`.
- `scripts/changelog-section.mjs`: extrai a seção de uma versão do `CHANGELOG.md`.
- `scripts/fix-updater-urls.mjs`: troca as URLs do `latest.json` por links públicos.
- `.claude/skills/release/scripts/bump-version.mjs`: sincroniza a versão nos manifests.
