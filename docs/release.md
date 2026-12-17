# Release

Checklist executável na skill `release`. Aqui ficam pipeline e configuração.

**Estado:** nada disso existe ainda. Os workflows entram na etapa 3; criá-los antes deixaria o CI vermelho sem motivo. Base: `ocs-tools/.github/workflows/`.

## Convenções
- Título: **OCS Clips vX.Y.Z**. Tag anotada `vX.Y.Z`.
- Semver pela skill `semver`. Enquanto `0.x`, quebra sobe o minor.
- `CHANGELOG.md` no formato Keep a Changelog, em português, para o usuário final. A seção da versão vira o corpo da release e o texto do aviso de atualização.
- Identificador do app: `dev.ocs.clips`. Mudar depois de publicado perde as configurações dos usuários.

## Workflows previstos

| Arquivo | Gatilho | O que faz |
|---|---|---|
| `ci.yml` | push em `master`, PR | Compila C++ e Rust, `fmt`, `clippy`, `cargo test`, `pnpm check`, `pnpm build` |
| `release.yml` | tag `v*` | Confere versões, extrai notas, gera NSIS assinado, `.sig` e `latest.json`, cria release **draft** |

- **O CI compila o C++.** No ocs-screen o binário nativo é versionado e já houve risco de publicar o antigo. Aqui tudo sai do fonte.
- `native/vendor/rnnoise` e `opus` são baixados por script, com commit e SHA-256 fixos, e guardados em cache.
- Runner do GitHub não tem GPU NVIDIA: simulação de captura roda só na máquina local.

## Updater
- `tauri-plugin-updater` com `default-features = false`, `native-tls` e `system-proxy`.
- Uma checagem ~30 s após iniciar e outra manual pela bandeja. Aviso em diálogo nativo, sem webview.
- **Nunca instalar durante a gravação sem confirmar:** avisar que o buffer atual será perdido.
- Release draft gera URLs da API no `latest.json`, que caem no limite de requisições e dão 403. Rodar `scripts/fix-updater-urls.mjs vX.Y.Z`.
- `createUpdaterArtifacts` só na configuração de release do CI, para o build local não exigir a chave.

## Chave do updater (uma vez, feita pelo dono do repositório)
Gerar uma chave **nova**, sem reaproveitar a do ocs-tools:
```powershell
pnpm tauri signer generate -w "$env:USERPROFILE\.tauri\ocs-clips.key"
Get-Content -Raw "$env:USERPROFILE\.tauri\ocs-clips.key" | gh secret set TAURI_SIGNING_PRIVATE_KEY --repo Pscodium/ocs-clips
gh secret set TAURI_SIGNING_PRIVATE_KEY_PASSWORD --repo Pscodium/ocs-clips
```
A chave pública vai para `src-tauri/tauri.conf.json`. Guardar backup da privada fora da máquina: sem ela não dá para atualizar quem já instalou.

## Licenças distribuídas
Incluir no instalador os avisos de RNNoise (BSD-3), Opus (BSD-3) e do header e wrapper do NVENC (MIT nos próprios arquivos).

## Microsoft Store
Fora do plano inicial. O ocs-screen tem o caminho pronto (MSIX) se um dia fizer sentido.
