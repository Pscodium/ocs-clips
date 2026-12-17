# 0008 — Mudança pequena na tela não gasta a cota de fps do jogo

- **Status:** Aceita
- **Data:** 2026-12-17
- **Etapa do roadmap:** 0

## Contexto
O `FramePacer` limita a gravação a 60 fps aceitando quadros por ordem de chegada. No monitor, o DXGI entrega um quadro a cada mudança em qualquer ponto da tela. Um spinner ou cursor de texto ao lado do jogo gastava o crédito do quadro seguinte do jogo: saía um repetido e faltava um de verdade.

Medido com gamesim a 60 fps e ~7 mudanças pequenas por segundo: 45 e 58 quadros perdidos em 8 s.

## Decisão
Mudança que cobre menos de 1/10 da tela (retângulos sujos do DXGI) ou que é só do mouse só é codificada se nenhum quadro normal chegou nos últimos 50 ms. Enquanto o jogo desenha, ela vai de carona no quadro dele; sem jogo, vale como quadro normal. A imagem recusada não se perde: entra no próximo quadro ou, se a tela parar, é codificada no primeiro tempo esgotado.

Com a correção, em três rodadas de 10 s (~601 quadros cada): 1, 0 e 0.

**Complemento (mesmo dia):** também chegam quadros extras de tela inteira (~1,5/s, até com o jogo cobrindo o monitor), que não são "pequenos". Com a fonte até 15% acima do alvo, a cota ganha 15% de folga. Jogo em tela cheia sem borda, alternando: de 7 e 5 quadros perdidos em 10 s para 1 e 1.

## Alternativas consideradas
- **Codificar só com o crédito cheio** — primeira versão. Alternando com a antiga deu 0 e 0, mas ainda perdia um quadro de vez em quando: com o jogo um pouco atrasado, a mudança pequena passava e tirava a folga dele.
- **Ignorar mudanças pequenas** — mouse e digitação ficariam travados no vídeo.
- **Aumentar o limite acima de 60 para qualquer fonte** — não perde quadro, mas um jogo a 120 fps sairia com cadência irregular.
- **Amostrar a tela em grade fixa de 60 Hz** — perde quadro por diferença de fase, problema que o `FramePacer` já tinha resolvido.

## Consequências
- Positivas: vale para NVENC, MFT e CPU. A última imagem antes de a tela parar deixa de ficar desatualizada por até 2 s.
- Negativas: muita mudança grande fora do jogo (vídeo ou janela animada no mesmo monitor) ainda disputa a cota. A gravação pode passar de 60 fps, até 69. A captura de janela não recebe os retângulos e fica como antes.
- Custo em idle: nenhum. Gravando, uma consulta de retângulos por quadro, sem diferença visível na CPU.
- Como reverter: `CaptureCore::IsMinorUpdate` devolver `false`.
