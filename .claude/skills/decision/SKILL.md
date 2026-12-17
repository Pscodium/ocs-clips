---
name: decision
description: Registra grandes decisões do ocs-clips como ADRs em docs/decisions/. Usar quando o usuário disser "registra essa decisão", "anota isso", "/decision", ou quando uma escolha relevante for fechada — stack, dependência nova, mudança na ABI nativa, exceção a um princípio, trade-off de desempenho, formato de arquivo ou funcionalidade descartada.
---

# Decisões (ADR)

Ficam em `docs/decisions/NNNN-slug.md`, com índice em `docs/decisions/README.md`. Antes de propor algo que contradiga um ADR aceito, **ler o ADR** e propor substituí-lo.

## Quando registrar
"Sim" para qualquer uma:
- Muda stack, arquitetura, threads, ABI C ou formato de `settings.json`?
- Acrescenta dependência com impacto em tamanho ou RAM?
- Abre exceção a um princípio inegociável?
- Muda comportamento do C++ herdado (ADR 0002)?
- Escolhe entre alternativas com trade-off que alguém vai questionar depois?
- Descarta ou adia uma funcionalidade?

**Não** registrar detalhe reversível nem bug corrigido. Armadilha nativa descoberta vai para `docs/captura-nativa.md`.

Na dúvida: "Registro isso como ADR?"

## Passo a passo
1. Ler o índice, pegar o próximo número e ver se já existe ADR do tema.
2. Criar o arquivo com o template. Curto, com números medidos.
3. Acrescentar a linha no índice.
4. Se substituir outra: status `Substituída por NNNN` na antiga e link nos dois sentidos.
5. Se mudar algo do `CLAUDE.md` ou de `docs/arquitetura.md`, editar no mesmo passo.
6. ADR com status `Proposta`: ao confirmar com medição, mudar para `Aceita` e anotar o número.

## Template
```markdown
# NNNN — Título

- **Status:** Proposta | Aceita | Substituída por [NNNN](NNNN-x.md) | Descartada
- **Data:** AAAA-MM-DD
- **Etapa do roadmap:** N

## Contexto
Problema e restrições. 3 a 6 linhas.

## Decisão
Uma frase forte e os detalhes essenciais.

## Alternativas consideradas
- **Opção A** — por que não.

## Consequências
- Positivas:
- Negativas:
- Custo em idle: (obrigatório: "nenhum" ou o número medido)
- Como reverter:
```
