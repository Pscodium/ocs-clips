#pragma once

// ABI C entre o C++ de captura e o Rust (crates/capture-sys). Regras em docs/arquitetura.md:
// exceção C++ nunca cruza a fronteira, callback só roda dentro de `ocs_recorder_tick` e o ponteiro
// entregue vale só durante a chamada. Mudou aqui, mudar também em crates/capture-sys/src/sys.rs.
//
// Um OcsRecorder pertence à thread que o criou: criar, usar e liberar na MESMA thread.

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct OcsRecorder OcsRecorder;

// `utf8` sem '\n', válido só durante a chamada. Pode vir de qualquer thread.
typedef void (*OcsLogFn)(int32_t level, const char* utf8);
// `pts_us` no relógio QPC em microssegundos (o mesmo para vídeo e áudio).
typedef void (*OcsPacketFn)(void* user, const uint8_t* data, size_t len, int64_t pts_us);

enum {
    OCS_OK = 0,
    OCS_ERR_INVALID = 1,  // argumento ou ordem de chamada errada
    OCS_ERR_DEVICE = 2,   // não criou o device D3D11
    OCS_ERR_SOURCE = 3,   // monitor/janela não pôde ser capturado
    OCS_ERR_ENCODER = 4,  // nenhum encoder H.264 disponível
    OCS_ERR_AUDIO = 5,    // captura de áudio não subiu
    OCS_ERR_EXCEPTION = 99,
};

// Resultado de `ocs_recorder_tick`.
enum {
    OCS_TICK_FRAME = 0,
    OCS_TICK_TIMEOUT = 1,      // tela parada; normal
    OCS_TICK_ACCESS_LOST = 2,  // UAC, troca de resolução: reabrir a fonte (o device continua bom)
    OCS_TICK_DEVICE_LOST = 3,  // TDR: liberar este OcsRecorder e criar outro
    OCS_TICK_WINDOW_CLOSED = 4,
    OCS_TICK_RESIZED = 5,      // quadro não codificado: recriar o encoder no tamanho novo
    OCS_TICK_ERROR = 6,
};

typedef struct {
    uint32_t size;
    int32_t monitor;  // índice de ocs_list_monitors; -1 = principal. Ignorado com `hwnd`
    uint64_t hwnd;    // 0 = capturar monitor
    int32_t cursor;
} OcsSourceConfig;

typedef struct {
    uint32_t size;
    uint32_t fps;
    uint32_t bitrate_bps;
} OcsEncoderConfig;

enum { OCS_ENCODER_NVENC = 0, OCS_ENCODER_HARDWARE_MFT = 1, OCS_ENCODER_CPU = 2 };

typedef struct {
    uint32_t size;
    int32_t system_audio;
    int32_t mic;
    int32_t mic_denoise;
} OcsAudioConfig;

typedef struct {
    int32_t width;
    int32_t height;
    uint32_t encode_us;    // tempo que o encode prendeu esta thread; 0 = nenhum quadro aceito
    uint32_t latency_us;   // do quadro aceito até a entrega do pacote, o maior desta volta; 0 = nenhum
    int32_t minor;         // mudança pequena na tela (monitor; a janela não informa)
} OcsTickInfo;

typedef struct {
    double max_arrival_lag_ms;
    int64_t late_samples;  // amostras perdidas por chegarem tarde: tem que ser 0
    float rms;
} OcsAudioStats;

typedef struct {
    int32_t index, x, y, width, height;
} OcsMonitor;

typedef struct {
    uint64_t hwnd;
    int32_t client_x, client_y;  // área cliente, em coordenadas da tela
    int32_t frame_x, frame_y;    // canto do que o WGC entrega, em coordenadas da tela
} OcsWindow;

void ocs_set_logger(OcsLogFn fn);
int32_t ocs_list_monitors(OcsMonitor* out, int32_t capacity);   // devolve quantos existem
int32_t ocs_find_window(const wchar_t* title, OcsWindow* out);  // 1 = achou
int32_t ocs_is_exclusive_fullscreen(void);
// Programa dono da janela (0 = primeiro plano). Devolve o tamanho; 0 = área de trabalho ou falha.
int32_t ocs_app_name(uint64_t hwnd, wchar_t* out, int32_t capacity);
int64_t ocs_now_us(void);  // mesmo relógio dos pts

OcsRecorder* ocs_recorder_new(void);
void ocs_recorder_free(OcsRecorder* r);

// Ordem: open_source → start_encoder → start_audio (opcional) → tick em laço.
// Reabrir a fonte mantém o encoder se o device e o tamanho forem os mesmos.
int32_t ocs_recorder_open_source(OcsRecorder* r, const OcsSourceConfig* config, int32_t* width, int32_t* height);
int32_t ocs_recorder_start_encoder(OcsRecorder* r, const OcsEncoderConfig* config, int32_t* kind);
int32_t ocs_recorder_has_encoder(OcsRecorder* r);
int32_t ocs_recorder_start_audio(OcsRecorder* r, const OcsAudioConfig* config);
void ocs_recorder_stop_audio(OcsRecorder* r);
void ocs_recorder_force_keyframe(OcsRecorder* r);
int32_t ocs_recorder_tick(OcsRecorder* r, uint32_t timeout_ms, void* user, OcsPacketFn video, OcsPacketFn audio, OcsTickInfo* info);
void ocs_recorder_audio_stats(OcsRecorder* r, OcsAudioStats* out);  // zera ao ler

#ifdef __cplusplus
}
#endif
