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
// `track`: 0 = mixagem, 1 = só os programas, 2 = só o microfone.
typedef void (*OcsAudioPacketFn)(void* user, int32_t track, const uint8_t* data, size_t len, int64_t pts_us);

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
    int32_t monitor;  // índice de ocs_list_monitors; -1 = principal. Ignorado com `hwnd` ou `display`
    uint64_t hwnd;    // 0 = capturar monitor
    int32_t cursor;
    const wchar_t* display;  // id de ocs_list_displays, ou nulo. Desconectado = principal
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
    float denoise_db;           // quanto o ruído é atenuado
    float gate_db;              // microfone abaixo disso fica mudo; <= -100 = desligado
    float gain_db;              // volume do microfone
    const wchar_t* excluded;    // executáveis fora da mixagem, um por linha ('\n'), ou nulo
} OcsAudioConfig;

typedef struct {
    int32_t width;
    int32_t height;
    uint32_t encode_us;    // tempo que o encode prendeu esta thread; 0 = nenhum quadro aceito
    uint32_t latency_us;   // do quadro aceito até a entrega do pacote, o maior desta volta; 0 = nenhum
    int32_t minor;         // mudança pequena na tela (monitor; a janela não informa)
    float mic_db;          // nível do microfone em dBFS, já filtrado; -100 = silêncio ou desligado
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
    wchar_t id[128];
    wchar_t name[64];  // pode vir vazio
    int32_t x, y, width, height;
} OcsDisplay;

typedef struct {
    wchar_t exe[128];
    wchar_t name[64];
    int32_t active;  // tocando agora
} OcsAudioApp;

typedef struct {
    uint64_t hwnd;
    int32_t client_x, client_y;  // área cliente, em coordenadas da tela
    int32_t frame_x, frame_y;    // canto do que o WGC entrega, em coordenadas da tela
} OcsWindow;

void ocs_set_logger(OcsLogFn fn);
int32_t ocs_list_monitors(OcsMonitor* out, int32_t capacity);   // devolve quantos existem
int32_t ocs_list_displays(OcsDisplay* out, int32_t capacity);   // idem; para a escolha do usuário
int32_t ocs_list_audio_apps(OcsAudioApp* out, int32_t capacity);  // programas com sessão de áudio
// `width` e `height` entram como o tamanho desejado. Devolve os bytes BGRX escritos; 0 = sem miniatura.
int32_t ocs_thumbnail(const wchar_t* path, int32_t* width, int32_t* height, uint8_t* out, int32_t capacity);
int32_t ocs_recycle(const wchar_t* path);  // 1 = foi para a lixeira
int32_t ocs_hide(const wchar_t* path);     // 1 = ficou escondido no Explorador
// Aviso no canto da tela em uso, por cima de tudo, sem foco; some sozinho. Volta na hora.
void ocs_toast_show(const wchar_t* title, const wchar_t* body, int32_t ok);
int32_t ocs_find_window(const wchar_t* title, OcsWindow* out);  // 1 = achou
int32_t ocs_is_exclusive_fullscreen(void);
// Programa dono da janela (0 = primeiro plano, ou a janela atrás deste app se ele estiver na frente).
// Devolve o tamanho; 0 = área de trabalho ou falha.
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
// Troca exclusões e valores em dB sem interromper o som. O resto exige `start_audio`.
void ocs_recorder_update_audio(OcsRecorder* r, const OcsAudioConfig* config);
void ocs_recorder_stop_audio(OcsRecorder* r);
void ocs_recorder_force_keyframe(OcsRecorder* r);
int32_t ocs_recorder_tick(OcsRecorder* r, uint32_t timeout_ms, void* user, OcsPacketFn video, OcsAudioPacketFn audio, OcsTickInfo* info);
void ocs_recorder_audio_stats(OcsRecorder* r, OcsAudioStats* out);  // zera ao ler

#ifdef __cplusplus
}
#endif
