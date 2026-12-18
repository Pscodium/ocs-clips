# Simulação em vez de suíte de testes

## Política

O que quebra neste app é tempo, GPU, driver, áudio e formato de arquivo. Teste unitário com mock não pega nada disso. Então: **rodar o pipeline de verdade contra uma fonte conhecida e medir o resultado.**

| Fazer | Não fazer |
|---|---|
| `clips-sim` com gamesim, saída em JSON | E2E de UI com WebdriverIO/tauri-driver |
| Conferir o MP4 com ffprobe/ffmpeg | Mock de D3D, NVENC ou WASAPI |
| Poucos testes unitários de formato binário: anel, SPS, boxes MP4, corte | Teste de getter, de configuração trivial ou snapshot |
| Simulação nova quando surge um bug real | Arquivo de teste por módulo "para ter cobertura" |

Simulação só existe se responder a uma pergunta que alguém faria. Se ninguém usa, apagar.

A UI é validada abrindo o app e olhando, com checklist curto no fim deste arquivo.

## Ferramentas

| Ferramenta | Estado |
|---|---|
| `gamesim` (jogo sintético em D3D11, contador binário em cada quadro) | Pronto, em `.claude/skills/simulacao/gamesim/` |
| `av-clock.html` (flash + bipe a cada 1 s) | Pronto |
| `clips-sim` (CLI Rust) | `encode`, `audio`, `clip`, `chaos` e `count` prontos; o corte tem teste unitário em `clip-core/trim` |
| `sync.mjs` (flash contra bipe num clipe gravado) | Pronto |

### `clips-sim`: subcomandos

| Comando | Pergunta | Passa quando |
|---|---|---|
| `encode` | A captura acompanha a fonte? | 1º pacote no 1º quadro, ≤ 0,5% pulados, 0 descartados na escrita |
| `count` | Quantos quadros do gamesim faltam num vídeo? | 0 pulados, 0 duplicados |
| `audio` | O áudio sai contínuo? | ~100 pacotes/s, `lateSamples` 0 |
| `clip` | O MP4 sai certo, e salvar atrapalha a captura? | Começa em keyframe, duração certa (+2 s), 2 faixas, decodifica sem erro, salvamento < 500 ms, ≤ 0,5% pulados no clipe que cobre os salvamentos, sem arquivo sobrando |
| `chaos` | Ligar, desligar e trocar qualidade derruba? | N ciclos com salvamento em andamento: todos os clipes salvos, sem crash nem memória crescente |
| `trim` | O corte é exato? | Quadros iguais ao original, A/V alinhado com e sem edit list |

Todos: uma linha de JSON no stdout, código de saída ≠ 0 se reprovar, duração padrão curta (~10 s; todas juntas em torno de 1 min). Para vazamento com buffer cheio, `clip` com `--seconds` bem maior que `--duration` (compara memória no meio e no fim). As que não disputam GPU, tela ou áudio (por exemplo `trim`) podem rodar em paralelo; as de medição rodam sozinhas.

## Segurança da simulação
- Ela vê a **tela e o áudio reais** do usuário. Saída só no scratchpad, apagada no fim. Microfone desligado, exceto com `--mic` pedido pelo usuário.
- Avisar antes de abrir janela, tomar a tela ou tocar som.

## O que esta máquina não valida
AMD, Intel, notebook híbrido, Windows 10, HDR, jogo com anti-cheat, sincronia percebida de ouvido. Dizer isso ao usuário em vez de dar como validado.

## Checklist manual (antes de release)
- [ ] Fechar a janela com segundo plano ligado e desligado.
- [ ] Atalho com jogo em primeiro plano; som de confirmação tocou e não está no clipe.
- [ ] Clipe abre em Filmes e TV, Chrome e Discord.
- [ ] Cortar, renomear, lixeira.
- [ ] Segunda execução traz a janela da primeira.
- [ ] Suspender e voltar o PC com a gravação ligada.
- [ ] UAC no meio da gravação.
