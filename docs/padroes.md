# Padrões

## Geral
- Português em comentários, docs, logs e textos da UI. Inglês em identificadores.
- Comentário explica o **porquê**, sobretudo quando o código parece estranho por causa de um bug medido. Não apagar comentários desse tipo no C++ copiado.
- Implementar o caminho mínimo e crescer depois. Sem abstração para um único uso.
- Sem número solto: bitrate, durações e limites moram em `clip-core/profile`.

## Rust
- `cargo fmt` e `cargo clippy --workspace --all-targets -- -D warnings` limpos.
- Sem `tokio` próprio. Threads com nome (`std::thread::Builder`) e canais de `std::sync::mpsc` (`sync_channel` quando limitado).
- Sem `unwrap()`/`expect()` em caminho de execução. Aceito no início do processo e em teste.
- Nenhum `Mutex` segurado durante I/O, chamada nativa ou envio a canal.
- Features mínimas em toda dependência (`default-features = false` quando fizer diferença). Conferir o tamanho do `.exe`.
- Perfil release: `lto = true`, `codegen-units = 1`, `opt-level = "s"`, `panic = "abort"`, `strip = true`. O C++ de captura compila em `/O2`.

## Erros
- `clip-core` tem um enum de erro por domínio, implementado à mão. A mensagem ao usuário é montada na borda (`src-tauri`).
- Mensagem ao usuário: o que aconteceu + o que fazer. Exemplo: "O atalho Alt+Shift+C já é usado por outro programa. Escolha outro em Configurações."
- Falha em recurso opcional (microfone, ruído, miniatura) degrada e registra; não para a gravação.
- Falha em recurso essencial muda o estado para `Failed(motivo)`, visível na bandeja e na UI.
- Nova tentativa sempre com espera crescente e teto. Nunca laço apertado.

## `unsafe` e FFI
- `unsafe` só em `capture-sys` e `platform/`, em blocos pequenos com comentário `// SAFETY:`.
- Todo recurso nativo tem dono único com `Drop`.
- Nova função na ABI: atualizar `ffi.cpp`, bindings e a seção da ABI em `arquitetura.md` no mesmo commit.
- C++ novo segue o estilo existente: `ComPtr`, sem `new` solto, checar `HRESULT`.

## Logs
- Um arquivo em `%LOCALAPPDATA%\dev.ocs.clips\logs\`, com rotação por tamanho e teto total de poucos MB.
- Prefixo por área: `[capture]`, `[encoder]`, `[audio]`, `[ring]`, `[save]`, `[app]`.
- Nada por quadro. Resumo do gravador no máximo a cada 60 s, e só gravando.
- Não registrar título de janela nem nome de usuário. Nome de executável só em nível de depuração.

## Comandos Tauri
- `snake_case`, com módulo na frente: `clips_list`, `clips_trim`, `recorder_status`, `settings_update`.
- Finos: validar, chamar `clip-core`, converter o erro. Sem lógica de negócio.
- Trabalho acima de ~10 ms não roda na thread principal (usar `#[tauri::command(async)]`).
- Estado por evento (`recorder-state`, `clip-saved`), não por consulta repetida.

## UI
- Svelte 5 com runes, TypeScript estrito, CSS puro com variáveis. Tema claro e escuro.
- Sem biblioteca de componentes e sem dependência em tempo de execução além de `@tauri-apps/api`.
- Sem `setInterval`. Animação só por CSS ou `requestAnimationFrame` enquanto visível.
- Lista de clipes carrega miniaturas sob demanda.
- Foco visível, navegação por teclado e rótulos acessíveis.
- Ao fechar o editor, soltar o `<video>` (`src` vazio + `load()`) antes de renomear ou apagar o arquivo.

## Arquivos
- Escrita que importa é atômica: temporário no mesmo volume + rename.
- Apagar clipe = mandar para a lixeira.
- Nunca sobrescrever um clipe existente. Corte gera arquivo novo; o original fica intacto.
