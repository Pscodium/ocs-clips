# 0002 — Reaproveitar o C++ do ocs-screen por uma ABI C

- **Status:** Aceita
- **Data:** 2026-12-17
- **Etapa do roadmap:** 0

## Contexto
Captura, encode e áudio somam ~3.250 linhas de C++ com correções medidas em produção (ver `docs/captura-nativa.md`). Só o `addon.cpp` depende de Node; os núcleos são classes C++ comuns.

## Decisão
Copiar os núcleos para `native/`, trocar o `addon.cpp` por um `ffi.cpp` com ABI C pequena e linkar **estático** no binário, compilando com a crate `cc`.

Provado em protótipo no dia da decisão: binário Rust capturando o monitor com NVENC, áudio dos apps em Opus e RNNoise linkado, sem alterar nenhum arquivo C++. Números em `docs/perf.md`.

## Alternativas consideradas
- **Reescrever em Rust com a crate `windows`** — possível, porém reabre todos os bugs já pagos, sem ganho de desempenho: o trabalho está na GPU e no driver. Pode ser feito peça a peça no futuro.
- **Crate `cxx`** — melhor para APIs ricas. Aqui são poucas funções; ABI C pura evita dependência e geração de código.
- **DLL separada** — mais um arquivo para distribuir, assinar e versionar.
- **Usar o `.node` existente** — preso à ABI do Node.

## Consequências
- Positivas: comportamento idêntico ao já validado; um único `.exe`; o CI compila tudo.
- Negativas: compilar exige MSVC com Windows SDK. Correção no ocs-screen precisa ser trazida à mão.
- Custo em idle: nenhum enquanto não grava.
- Como reverter: a ABI isola o nativo; trocar a implementação não afeta `clip-core`.
