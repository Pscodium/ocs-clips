# 0005 — Segundo plano é escolha do usuário

- **Status:** Aceita (a escolha é requisito; a pergunta no primeiro fechamento é proposta)
- **Data:** 2026-12-17
- **Etapa do roadmap:** 2

## Contexto
Requisito do usuário: executar o app no PC e escolher se ele fica ou não em segundo plano. Um app que some para a bandeja sem avisar irrita; um que encerra ao fechar perde a gravação sem o usuário perceber.

## Decisão
Três controles independentes:
- **Rodar em segundo plano** (`runInBackground`): fechar a janela mantém na bandeja ou encerra. No **primeiro fechamento**, um diálogo nativo pergunta e guarda a resposta.
- **Iniciar com o Windows** (`autostart`): desligado por padrão; sobe com `--background`.
- **Gravar** (`recording.enabled`): desligado por padrão. Pode ficar em segundo plano sem gravar, com custo quase zero.

A bandeja sempre oferece Abrir, Gravar (liga/desliga), Salvar clipe e Sair. "Sair" encerra de verdade. O ícone muda quando está gravando.

## Alternativas consideradas
- **Sempre na bandeja** — contraria o requisito.
- **Padrão fixo sem perguntar** — qualquer lado surpreende metade dos casos.

## Consequências
- Positivas: sem surpresa; separa "estar aberto" de "estar gravando".
- Negativas: um diálogo a mais na primeira vez.
- Custo em idle: só a bandeja e o atalho; metas em `docs/perf.md`.
- Como reverter: definir um padrão fixo e remover o diálogo.
