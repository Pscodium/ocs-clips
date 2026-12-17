#pragma once

// Logger do nativo: entrega ao callback registrado por `ocs_set_logger` (ffi.cpp). App sem console
// perderia tudo que fosse para o stderr. Pode ser chamado de qualquer thread. Sem '\n' no fim.
//
// Nome de executável ou de janela só em `Debug` (docs/padroes.md).
// Prefixo "Ocs" porque o wrapper da NVIDIA já tem um `LogLevel` global.
enum class OcsLogLevel : int { Error = 0, Warn = 1, Info = 2, Debug = 3 };

void OcsLog(OcsLogLevel level, const char* format, ...);
