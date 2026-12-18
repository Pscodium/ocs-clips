# Captura nativa: o que já sabemos

Conhecimento extraído do código e do histórico do ocs-screen. Cada item custou uma investigação. **Não "simplificar" nada daqui sem medir antes e depois.**

Números sem outra indicação: RTX 3060, 1080p60, monitor de 165 Hz.

## Compilação e link (confirmado no protótipo em Rust)

- Definir **`NOMINMAX`** e **`WIN32`** para todo o C++. O node-gyp definia os dois por baixo: sem o primeiro, `FramePacer.h` não compila (`std::max`); sem o segundo, `NvEncoderD3D11.cpp` procura `dlfcn.h`.
- Flags: `/std:c++17 /EHsc /utf-8`. RNNoise precisa de `OPUS_X86_MAY_HAVE_SSE` e `OPUS_X86_MAY_HAVE_SSE2`.
- **`nvEncodeAPI64.dll` com delay-load** (`/DELAYLOAD:nvEncodeAPI64.dll` + `delayimp.lib`). Sem isso o app nem abre em PC sem driver NVIDIA. Falha de delay-load é exceção SEH, que `catch` de C++ não pega: por isso `IsNvencRuntimeAvailable()` checa a DLL antes.
- **`MFPlat.dll` também deve ir para delay-load.** O protótipo mostrou que ela é importada direto; edições N do Windows sem o Media Feature Pack não a têm. No ocs-screen isso não aparecia porque só o addon falhava; aqui derrubaria o app inteiro. Checar a DLL antes de usar, como no NVENC.
- **CRT estático** (`-C target-feature=+crt-static`). Remove `MSVCP140.dll` e `VCRUNTIME140*.dll` das dependências; a crate `cc` acompanha a escolha sozinha.
- **Delay-load fica em `.cargo/config.toml`**: `rustc-link-arg` emitido pelo build script de uma biblioteca não chega ao binário final.
- Opus e RNNoise vêm de `scripts/fetch-vendor.sh`, com versão e SHA-256 fixos, e são linkados estáticos. Os dois trazem cópias dos mesmos arquivos do CELT; conferido com `dumpbin /symbols` que nenhum símbolo colide. Refazer a conferência ao trocar de versão: o linker poderia usar a função errada em silêncio.
- O wrapper da NVIDIA tem um `LogLevel` global; o nosso é `OcsLogLevel`.
- Erros do `cl.exe` saem no stdout do build script: usar `cargo build -vv` para vê-los.

## DXGI Desktop Duplication (monitor)

- Só entrega quadro quando a tela muda. Tela parada = tempo esgotado, não é erro.
- Entrega quadro a cada mudança em **qualquer** ponto do monitor. Mudança pequena fora do jogo (spinner, cursor de texto, mouse) tirava quadro do jogo; agora só usa cota sobrando (ADR 0008). Mudança grande no mesmo monitor ainda disputa.
- Não traz o cursor. Ele é desenhado por GDI numa textura compatível, e o **`Flush()` depois do desenho é obrigatório**: sem ele o NVENC lê a textura pela metade e aparece um bloco de cor errada.
- `ACCESS_LOST` (UAC, troca de resolução, modo de tela): recriar a duplicação. `DEVICE_REMOVED` (TDR): recriar **tudo**; qualquer chamada no device morto derruba o processo.
- O device precisa estar no adaptador dono do monitor. Monitor principal = o que está na origem (0,0).
- **Tela cheia exclusiva não é capturável** por DXGI nem WGC. Detectar com `SHQueryUserNotificationState` (`QUNS_RUNNING_D3D_FULL_SCREEN`) e orientar a usar janela sem bordas.

## Windows.Graphics.Capture (janela)

- `MinUpdateInterval = 1 ms` (Windows 11 24H2+). Sem isso o teto é ~55 fps em monitor de 165 Hz.
- Segurar o `Direct3D11CaptureFrame` até copiar a textura; soltar antes permite que o WGC escreva por cima.
- `WindowCaptureCore` inicializa o WinRT uma vez por processo. Como aqui a thread de captura nasce e morre a cada ligar/desligar, quem inicializa COM é o `OcsRecorder`, por thread.
- **Fechar a sessão e o pool com `IClosable::Close`** e remover os eventos. Só soltar os ponteiros deixa um ciclo vivo: eram ~88 MB perdidos a cada liga/desliga. Defeito herdado, presente também no ocs-screen.
- Com o cursor ligado, o WGC entregou alguns quadros a mais numa rodada (2 perdidos em 601); sem ele, 0. Não repetiu depois. O Windows 11 24H2 informa regiões sujas também no WGC: avaliar na etapa 6.
- Pool de 3 buffers. Handler precisa de `FtmBase` (senão `RO_E_MUST_BE_AGILE`).
- Janela minimizada informa ~160×28: recusar. Redimensionou → encoder novo.

## NVENC

- `nExtraOutputDelay = 0`: o padrão do wrapper segura 3 quadros.
- Modo gravação (`SetArchivalMode(true)`, chamar antes de `Initialize`): preset P4, tuning HIGH_QUALITY, VBR com pico 1,5×, VBV de 1 s, AQ espacial, sem B-frames. P5 custou +2,7 ms por quadro sem compensar.
- `bitstreamRestrictionFlag = 1` e cor BT.709 limitada no VUI. Sem isso, cor errada e decoder segurando quadros.
- GOP infinito: keyframe só quando pedido. Nós pedimos um a cada 2 s, porque clipe e corte começam em keyframe.
- NVENC não troca de resolução numa sessão: recriar. SPS diferente no meio do arquivo não toca direito.
- Entrada em ARGB direto da GPU; toda chamada dentro de `try`, porque sob GPU saturada o wrapper lança em `GetNextInputFrame`.
- GeForce tem limite de sessões simultâneas; OBS e ShadowPlay contam.

## Prioridade de GPU

- Processo em "tempo real" (`D3DKMTSetProcessSchedulingPriorityClass`, classe 5). Com GPU saturada: encode de 180 ms–1,2 s caiu para 1,7 ms e o FPS do jogo não mudou. Nem sempre basta: em 2026-12-17, com a classe 5 aceita, o encode passou a esperar um quadro do jogo (~27 ms), sem causa identificada. Por isso a thread de captura não espera o encode (ADR 0009). "Alta" (4) não bastou. Funciona sem administrador; se recusar, usar 4.
- `SetGPUThreadPriority(1)` no device. O valor 7 rouba GPU do jogo.
- Elevar a prioridade do **app capturado** ajuda janela leve com jogo pesado por trás, mas derruba a captura quando o próprio alvo é o jogo pesado. Só portar com o teste automático (`tickAppGpuBoost` no ocs-screen).

## Fallback de encoder

Ordem: NVENC → MFT de hardware (Quick Sync/AMF, mesmo adaptador) → CPU (Media Foundation). Custo por quadro em 1080p: 3,2 / 3,8 / 7,7 ms.

- MFT assíncrono: um `ProcessInput` por `NeedInput` (**contador**, não booleano) e um `ProcessOutput` por `HaveOutput`. Violar trava AMD.
- `STREAM_CHANGE` na saída exige renegociar o tipo.
- O fallback **ignora o modo gravação** (usa CBR) e não foi validado aqui em AMD/Intel reais. Avisar na UI quando cair em CPU.
- Forçar em teste: `OCS_FORCE_MF=1` (pula NVENC) e `OCS_NO_HW_MFT=1` (força CPU).

## Cadência

`FramePacer` é um token bucket com teto de 2. Fonte abaixo do alvo nunca perde quadro; acima, é limitada à média. Versões com grade fixa perdiam 1 em 6 quadros.

## Áudio

- Uma captura de loopback **por app**, mixadas a 48 kHz estéreo, Opus 128 kbps em pacotes de 10 ms, pre-skip 312.
- O próprio app e seus filhos (incluindo o WebView2) ficam fora: som de confirmação e prévia do editor não entram no clipe.
- Incluir a raiz de uma árvore inclui todos os filhos. Cuidado com lançadores quando houver app excluído.
- Ativar fonte bloqueia dezenas de ms: fica em thread separada da mixagem.
- Espera do mixer no modo clipe: 80 ms, que cobre o RNNoise. `lateSamples` tem que ser 0.
- RNNoise: blocos de 480 amostras, saída 1 bloco atrasada (já compensada); precisa de SSE4.1, com queda para microfone sem filtro.
- Ordem no microfone: RNNoise → mistura com o original pela atenuação em dB → ganho → medidor → corte por nível. O original da mistura é o do **bloco anterior**, o mesmo da saída do RNNoise; com o atual, a voz sairia com eco de 10 ms.
- O retorno do microfone só entra por programa que o toque de volta (NVIDIA Broadcast etc.): `svchost` e `audiodg`, por onde sai o "Escutar este dispositivo" do Windows, nunca são fonte.
- Trocar o microfone padrão no meio da gravação não é seguido. Pendência.

## Relógio

Vídeo e áudio usam **QPC em microssegundos**. Nunca carimbar com hora de parede nem com o instante em que o Rust recebeu o pacote. Offset medido no ocs-screen: áudio +31 a +52 ms, estável.

## Sem cobertura conhecida

- **HDR:** a captura usa `DuplicateOutput` em BGRA de 8 bits. Comportamento com HDR ligado nunca foi medido.
- Notebook híbrido, só AMD, só Intel, GPU antiga: nunca testados em máquina real.
- Monitor em outra GPU que não a do device padrão.
