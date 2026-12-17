# 0006 — Gravador no mesmo processo do app

- **Status:** Proposta (confirmar na etapa 2, com medição)
- **Data:** 2026-12-17
- **Etapa do roadmap:** 2

## Contexto
No protótipo, depois de soltar captura, encoder e áudio, o processo ficou com 43 MB de working set e ~117 MB privados: o driver de vídeo continua carregado. Isso pode atrapalhar a meta de < 25 MB em segundo plano **depois** de ter gravado uma vez.

## Decisão
Começar com um processo só. Ao parar a gravação, liberar tudo, terminar as threads e aplicar o trim de working set.

**Gatilho para rever:** working set acima de 25 MB em segundo plano depois de gravar e parar, memória crescendo entre ciclos de liga/desliga, ou crash de driver derrubando o app em uso real.

## Alternativas consideradas
- **Processo separado só para gravar** (`ocs-clips.exe --recorder`) — desligar devolveria 100% da memória e uma falha de driver não levaria a bandeja junto. Custa IPC, supervisão e ciclo de vida de dois processos. É o plano B, e `clip-core` sem Tauri já deixa o caminho aberto.

## Consequências
- Positivas: mais simples; sem IPC.
- Negativas: falha no driver derruba o app; memória privada não volta ao valor inicial.
- Custo em idle: a medir.
- Como reverter: mover `recorder` para um subprocesso, mantendo os mesmos comandos e eventos.
