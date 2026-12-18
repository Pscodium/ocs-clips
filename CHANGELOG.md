# Changelog

Formato [Keep a Changelog](https://keepachangelog.com/pt-BR/1.1.0/), versões em [semver](https://semver.org/lang/pt-BR/).

## [Não lançado]

## [0.2.0] — 2026-12-18

### Adicionado
- Biblioteca de clipes dentro do app, com miniatura, busca, renomear e lixeira.
- Editor: cortar o clipe e desligar o som dos programas ou o microfone, sem perder qualidade. Salvar troca o clipe pelo corte e guarda o original: ao reabrir, a linha do tempo mostra o original com o trecho cortado apagado, e dá para ajustar ou desfazer. "Salvar cópia" cria um clipe à parte. Clipes da 0.1.0 têm uma faixa de som só, que pode ser desligada inteira.
- Aviso no canto da tela ao salvar um clipe, por cima do jogo e sem tirar o foco, também quando o salvamento falha. Pode ser desligado em Aplicativo.
- Botão de atualização na barra da janela, que acende com a versão nova, e janela com as novidades e o progresso do download. A versão instalada aparece em Aplicativo.
- Escolha do monitor gravado.
- Lista de programas com som, para tirar do clipe os que você não quer.
- Microfone com volume, intensidade da redução de ruído em dB, corte de som baixo e medidor de nível.
- Troca da pasta dos clipes pela janela.

### Alterado
- Janela nova, com clipes e configurações separados por seção, e barra de título na cor do app.
- Clipe salvo pelo botão da janela leva o nome do programa que estava atrás dela, em vez de "Clipe".
- A biblioteca ordena pela data em que o clipe foi salvo.
- O retorno do microfone (NVIDIA Broadcast e parecidos) fica fora do clipe por padrão, para a voz não sair duplicada.

## [0.1.0] — 2026-12-17

Primeira versão.

### Adicionado
- Gravação contínua da tela principal, com som dos programas e microfone, e clipe dos últimos 15, 30 ou 60 segundos salvo em MP4 por atalho.
- App na bandeja, com ícone que mostra quando está gravando. Ao fechar a janela pela primeira vez, ele pergunta se deve continuar em segundo plano.
- Configurações de atalho, duração, qualidade, quadros por segundo, áudio e início com o Windows.
- Aviso de nova versão, com atualização em um clique. Também dá para procurar pela bandeja.
- Som ao salvar e notificação quando algo falha.
