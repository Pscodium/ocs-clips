# Release

Checklist executável na skill `release`. Aqui ficam pipeline e configuração.

**Estado:** workflows e updater existem e passaram nas simulações locais abaixo. CI verde no GitHub e chave pública no projeto. Falta a primeira release (v0.1.0) e a atualização para a v0.1.1.

## Convenções
- Título: **OCS Clips vX.Y.Z**. Tag anotada `vX.Y.Z`.
- Semver pela skill `semver`. Enquanto `0.x`, quebra sobe o minor.
- `CHANGELOG.md` no formato Keep a Changelog, em português, para o usuário final. A seção da versão vira o corpo da release e o texto do aviso de atualização.
- Identificador do app: `dev.ocs.clips`. Mudar depois de publicado perde as configurações dos usuários.

## Workflows

| Arquivo | Gatilho | O que faz |
|---|---|---|
| `ci.yml` | push em `master`, PR, chamado pela release | Compila C++ e Rust, `fmt`, `clippy`, `cargo test`, `pnpm check`, `pnpm build`, e abre o `clips-sim` sem driver NVIDIA |
| `release.yml` | tag `v*` | Roda o `ci.yml`, confere versões e chave pública, extrai notas, gera NSIS assinado, `.sig` e `latest.json`, cria release **draft** |

- **O CI compila o C++.** No ocs-screen o binário nativo é versionado e já houve risco de publicar o antigo. Aqui tudo sai do fonte.
- `native/vendor/rnnoise` e `opus` são baixados por script, com commit e SHA-256 fixos, e guardados em cache.
- O preparo comum dos dois fica em `.github/actions/setup`.
- Runner do GitHub não tem GPU NVIDIA: simulação de captura roda só na máquina local.

## Updater
- `tauri-plugin-updater` com `default-features = false`, `native-tls` e `system-proxy`.
- Uma checagem ~30 s após iniciar e outra manual pela bandeja. Aviso em diálogo nativo, sem webview.
- **Nunca instalar durante a gravação sem confirmar:** o aviso diz que o trecho atual será perdido. Aceito, baixa e confere a assinatura primeiro; só então o gravador para, termina os salvamentos e o instalador assume. Se o instalador não abrir, a gravação volta.
- O app reabre com os mesmos argumentos: quem estava só na bandeja continua só na bandeja.
- Release draft gera URLs da API no `latest.json`, que caem no limite de requisições e dão 403. Rodar `scripts/fix-updater-urls.mjs vX.Y.Z`.
- `createUpdaterArtifacts` só na configuração de release do CI, para o build local não exigir a chave.

## Chave do updater (uma vez, feita pelo dono do repositório)
Gerar uma chave **nova**, sem reaproveitar a do ocs-tools:
```powershell
pnpm tauri signer generate -w "$env:USERPROFILE\.tauri\ocs-clips.key"
Get-Content -Raw "$env:USERPROFILE\.tauri\ocs-clips.key" | gh secret set TAURI_SIGNING_PRIVATE_KEY --repo Pscodium/ocs-clips
gh secret set TAURI_SIGNING_PRIVATE_KEY_PASSWORD --repo Pscodium/ocs-clips
```
O conteúdo de `ocs-clips.key.pub` vai para `plugins.updater.pubkey` em `src-tauri/tauri.conf.json`. Guardar backup da privada fora da máquina: sem ela não dá para atualizar quem já instalou.

## Simular uma atualização sem publicar
Feito na etapa 3 e vale repetir ao mexer no updater:
1. Gerar uma chave descartável (`pnpm tauri signer generate --ci -p "" -w <scratchpad>`).
2. Compilar duas versões com `--config` próprio: `productName`, `mainBinaryName` e `identifier` de teste, para não tocar na instalação real, e `endpoints` em `http://127.0.0.1` com `dangerousInsecureTransportProtocol`.
3. Servir `latest.json` e o instalador com um `node:http`, instalar a primeira com `/S` e aceitar o aviso.
4. Conferir: versão trocada, configuração mantida, clipe pedido no último instante salvo, assinatura errada recusada. Desinstalar com `uninstall.exe /S`.

## Licenças distribuídas
`THIRD-PARTY.txt`, na raiz, vai junto no instalador: RNNoise e Opus (BSD-3) e NVENC (MIT). Atualizar ao trocar versão em `native/vendor`.

## Microsoft Store
Fora do plano inicial. O ocs-screen tem o caminho pronto (MSIX) se um dia fizer sentido.
