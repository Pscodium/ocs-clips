// Implementação da ABI C (ver ocs_capture.h). Único arquivo com `extern "C"`; substitui o addon.cpp
// do ocs-screen, de onde vieram as regras de prioridade de GPU e de keyframe com a tela parada.
#include "ocs_capture.h"

#include <windows.h>
#include <avrt.h>
#include <dwmapi.h>
#include <objbase.h>
#include <shellapi.h>

#include <algorithm>
#include <atomic>
#include <cstdarg>
#include <cstdio>
#include <memory>

#include "AppName.h"
#include "AudioCaptureCore.h"
#include "CaptureCore.h"
#include "Displays.h"
#include "EncoderCore.h"
#include "Log.h"
#include "QpcClock.h"
#include "WindowCaptureCore.h"

static std::atomic<OcsLogFn> g_logger{nullptr};

void OcsLog(OcsLogLevel level, const char* format, ...) {
    const OcsLogFn logger = g_logger.load(std::memory_order_acquire);
    if (!logger) return;
    char buffer[512] = {};
    va_list args;
    va_start(args, format);
    // -1 = truncou ou `%ls` com caractere fora do locale; o que já foi escrito continua útil.
    vsnprintf(buffer, sizeof(buffer), format, args);
    va_end(args);
    buffer[sizeof(buffer) - 1] = '\0';
    logger(static_cast<int32_t>(level), buffer);
}

namespace {

// Prioridade de GPU do PROCESSO (gdi32, sem header público). Com a GPU saturada por um jogo, na
// prioridade normal a cópia captura→encoder esperava 180 ms a 1,2 s; em "tempo real" (5), 1,7 ms e
// o fps do jogo não mudou. "Alta" (4) não bastou. Detalhes em docs/captura-nativa.md.
constexpr int kGpuPriorityNormal = 2;
constexpr int kGpuPriorityHigh = 4;
constexpr int kGpuPriorityRealtime = 5;

long SetGpuPriority(int priorityClass) {
    using Fn = LONG(APIENTRY*)(HANDLE, int);
    static const Fn fn = reinterpret_cast<Fn>(
        GetProcAddress(GetModuleHandleW(L"gdi32.dll"), "D3DKMTSetProcessSchedulingPriorityClass"));
    return fn ? fn(GetCurrentProcess(), priorityClass) : -1;
}

int PrimaryMonitorIndex(CaptureCore& capture) {
    // Monitor principal = o que está na origem da área de trabalho virtual.
    for (const MonitorInfo& m : capture.ListMonitors()) {
        if (m.x == 0 && m.y == 0) return m.index;
    }
    return 0;
}

// -1 = desconectado, ou ligado em outra placa de vídeo.
int DisplayIndex(CaptureCore& capture, const std::wstring& id) {
    for (const DisplayInfo& d : ListDisplays()) {
        if (d.id != id) continue;
        for (const MonitorInfo& m : capture.ListMonitors()) {
            if (m.x == d.x && m.y == d.y) return m.index;
        }
    }
    return -1;
}

template <size_t N>
void CopyText(wchar_t (&out)[N], const std::wstring& text) {
    const size_t count = std::min(text.size(), N - 1);
    std::copy_n(text.data(), count, out);
    out[count] = L'\0';
}

ClipAudioConfig ToClipConfig(const OcsAudioConfig& config) {
    ClipAudioConfig out;
    out.apps = config.system_audio != 0;
    out.mic = config.mic != 0;
    out.denoise = config.mic_denoise != 0;
    out.denoiseDb = config.denoise_db;
    out.gateDb = config.gate_db;
    out.gainDb = config.gain_db;
    std::wstring names(config.excluded ? config.excluded : L"");
    for (size_t start = 0; start < names.size();) {
        const size_t end = std::min(names.find(L'\n', start), names.size());
        if (end > start) out.excludedExeNames.push_back(names.substr(start, end - start));
        start = end + 1;
    }
    return out;
}

} // namespace

struct OcsRecorder {
    // COM/WinRT vale por thread: a thread de captura nasce e morre a cada ligar/desligar, então quem
    // inicializa é o gravador. O WindowCaptureCore só inicializa uma vez por processo.
    bool comInitialized = false;
    HANDLE mmcss = nullptr;

    // Só um dos dois existe por vez.
    std::unique_ptr<CaptureCore> monitor;
    std::unique_ptr<WindowCaptureCore> window;
    std::unique_ptr<EncoderCore> encoder;
    std::unique_ptr<AudioCaptureCore> audio;
    int encoderWidth = 0;
    int encoderHeight = 0;
    // A textura composta tem imagem desde que a fonte foi aberta (senão um keyframe sairia preto).
    bool hasImage = false;
    // A imagem atual ainda não chegou ao encoder: recusada pela cota de fps.
    bool pending = false;

    OcsRecorder() {
        comInitialized = SUCCEEDED(CoInitializeEx(nullptr, COINIT_MULTITHREADED));
        DWORD taskIndex = 0;
        mmcss = AvSetMmThreadCharacteristicsW(L"Capture", &taskIndex);
        if (SetGpuPriority(kGpuPriorityRealtime) != 0) {
            SetGpuPriority(kGpuPriorityHigh);
            OcsLog(OcsLogLevel::Warn, "[capture] prioridade de GPU em tempo real recusada; usando alta.");
        }
    }

    ~OcsRecorder() {
        // Áudio primeiro (threads próprias); encoder antes da captura, dona do device.
        audio.reset();
        encoder.reset();
        window.reset();
        monitor.reset();
        SetGpuPriority(kGpuPriorityNormal);
        if (mmcss) AvRevertMmThreadCharacteristics(mmcss);
        if (comInitialized) CoUninitialize();
    }

    ID3D11Device* Device() const { return window ? window->GetDevice() : monitor ? monitor->GetDevice() : nullptr; }
    ID3D11Texture2D* Texture() const {
        return window ? window->GetComposeTexture() : monitor ? monitor->GetComposeTexture() : nullptr;
    }
    bool MinorUpdate() const { return monitor && monitor->LastFrameMinor(); }
    int Width() const { return window ? window->GetWidth() : monitor ? monitor->GetWidth() : 0; }
    int Height() const { return window ? window->GetHeight() : monitor ? monitor->GetHeight() : 0; }
    bool SizeChanged() const { return encoder && (Width() != encoderWidth || Height() != encoderHeight); }

    int32_t Acquire(uint32_t timeoutMs) {
        if (window) {
            switch (window->AcquireFrameGpuOnly(timeoutMs)) {
                case WindowAcquireResult::Ok: return OCS_TICK_FRAME;
                case WindowAcquireResult::Timeout: return OCS_TICK_TIMEOUT;
                case WindowAcquireResult::ItemClosed: return OCS_TICK_WINDOW_CLOSED;
                case WindowAcquireResult::DeviceLost: return OCS_TICK_DEVICE_LOST;
                default: return OCS_TICK_ERROR;
            }
        }
        switch (monitor->AcquireFrameGpuOnly(timeoutMs)) {
            case AcquireResult::Ok: return OCS_TICK_FRAME;
            case AcquireResult::Timeout: return OCS_TICK_TIMEOUT;
            case AcquireResult::AccessLost: return OCS_TICK_ACCESS_LOST;
            case AcquireResult::DeviceLost: return OCS_TICK_DEVICE_LOST;
            default: return OCS_TICK_ERROR;
        }
    }
};

extern "C" {

void ocs_set_logger(OcsLogFn fn) {
    g_logger.store(fn, std::memory_order_release);
}

int32_t ocs_list_monitors(OcsMonitor* out, int32_t capacity) try {
    CaptureCore capture;
    if (!capture.Initialize()) return 0;
    const auto monitors = capture.ListMonitors();
    const int32_t count = static_cast<int32_t>(monitors.size());
    for (int32_t i = 0; out && i < capacity && i < count; i++) {
        out[i] = {monitors[i].index, monitors[i].x, monitors[i].y, monitors[i].width, monitors[i].height};
    }
    return count;
} catch (...) {
    return 0;
}

int32_t ocs_list_displays(OcsDisplay* out, int32_t capacity) try {
    const auto displays = ListDisplays();
    const int32_t count = static_cast<int32_t>(displays.size());
    for (int32_t i = 0; out && i < capacity && i < count; i++) {
        CopyText(out[i].id, displays[i].id);
        CopyText(out[i].name, displays[i].name);
        out[i].x = displays[i].x;
        out[i].y = displays[i].y;
        out[i].width = displays[i].width;
        out[i].height = displays[i].height;
    }
    return count;
} catch (...) {
    return 0;
}

int32_t ocs_list_audio_apps(OcsAudioApp* out, int32_t capacity) try {
    const auto apps = AudioCaptureCore::ListAudioApps();
    const int32_t count = static_cast<int32_t>(apps.size());
    for (int32_t i = 0; out && i < capacity && i < count; i++) {
        CopyText(out[i].exe, apps[i].exeName);
        CopyText(out[i].name, ProcessAppName(apps[i].pid));
        out[i].active = apps[i].active;
    }
    return count;
} catch (...) {
    return 0;
}

int32_t ocs_find_window(const wchar_t* title, OcsWindow* out) {
    const HWND hwnd = FindWindowW(nullptr, title);
    if (!hwnd || !out) return 0;
    POINT client{0, 0};
    RECT frame{};
    if (!ClientToScreen(hwnd, &client)) return 0;
    // O WGC entrega a janela sem a borda invisível de redimensionar, que GetWindowRect inclui.
    if (FAILED(DwmGetWindowAttribute(hwnd, DWMWA_EXTENDED_FRAME_BOUNDS, &frame, sizeof(frame)))) return 0;
    *out = {static_cast<uint64_t>(reinterpret_cast<uintptr_t>(hwnd)), client.x, client.y, frame.left, frame.top};
    return 1;
}

int32_t ocs_is_exclusive_fullscreen(void) {
    QUERY_USER_NOTIFICATION_STATE state{};
    return SUCCEEDED(SHQueryUserNotificationState(&state)) && state == QUNS_RUNNING_D3D_FULL_SCREEN;
}

int64_t ocs_now_us(void) {
    return QpcNowUs();
}

OcsRecorder* ocs_recorder_new(void) try {
    return new OcsRecorder();
} catch (...) {
    return nullptr;
}

void ocs_recorder_free(OcsRecorder* r) {
    try {
        delete r;
    } catch (...) {
    }
}

int32_t ocs_recorder_open_source(OcsRecorder* r, const OcsSourceConfig* config, int32_t* width, int32_t* height) try {
    if (!r || !config || config->size != sizeof(OcsSourceConfig)) return OCS_ERR_INVALID;

    const HWND hwnd = reinterpret_cast<HWND>(static_cast<uintptr_t>(config->hwnd));
    const bool sameKind = hwnd ? r->window != nullptr : r->monitor != nullptr;
    if (!sameKind) {
        // O encoder vive no device da captura: trocar de tipo de fonte troca o device.
        r->encoder.reset();
        r->window.reset();
        r->monitor.reset();
        if (hwnd) {
            auto window = std::make_unique<WindowCaptureCore>();
            if (!window->Initialize()) return OCS_ERR_DEVICE;
            r->window = std::move(window);
        } else {
            auto monitor = std::make_unique<CaptureCore>();
            if (!monitor->Initialize()) return OCS_ERR_DEVICE;
            r->monitor = std::move(monitor);
        }
    }

    if (hwnd) {
        r->window->SetCaptureCursor(config->cursor != 0);
        if (!r->window->Start(hwnd)) return OCS_ERR_SOURCE;
    } else {
        r->monitor->SetCaptureCursor(config->cursor != 0);
        int index = config->display ? DisplayIndex(*r->monitor, config->display) : config->monitor;
        if (config->display && index < 0) OcsLog(OcsLogLevel::Warn, "[capture] monitor escolhido ausente; usando o principal.");
        if (index < 0) index = PrimaryMonitorIndex(*r->monitor);
        if (!r->monitor->Start(index)) return OCS_ERR_SOURCE;
    }

    r->hasImage = false;
    r->pending = false;
    if (r->SizeChanged()) r->encoder.reset();
    if (width) *width = r->Width();
    if (height) *height = r->Height();
    return OCS_OK;
} catch (...) {
    return OCS_ERR_EXCEPTION;
}

int32_t ocs_recorder_start_encoder(OcsRecorder* r, const OcsEncoderConfig* config, int32_t* kind) try {
    if (!r || !config || config->size != sizeof(OcsEncoderConfig)) return OCS_ERR_INVALID;
    if (!r->Device() || !config->fps || !config->bitrate_bps) return OCS_ERR_INVALID;
    r->encoder.reset();
    auto encoder = std::make_unique<EncoderCore>();
    encoder->SetArchivalMode(true);
    if (!encoder->Initialize(r->Device(), r->Width(), r->Height(), static_cast<int>(config->fps),
                             static_cast<int>(config->bitrate_bps), VideoCodecType::H264)) {
        return OCS_ERR_ENCODER;
    }
    if (kind) {
        *kind = !encoder->IsUsingSoftwareFallback() ? OCS_ENCODER_NVENC
            : encoder->IsUsingHardwareMft()         ? OCS_ENCODER_HARDWARE_MFT
                                                    : OCS_ENCODER_CPU;
    }
    r->encoder = std::move(encoder);
    r->encoderWidth = r->Width();
    r->encoderHeight = r->Height();
    return OCS_OK;
} catch (...) {
    return OCS_ERR_EXCEPTION;
}

int32_t ocs_recorder_has_encoder(OcsRecorder* r) {
    return r && r->encoder;
}

int32_t ocs_recorder_start_audio(OcsRecorder* r, const OcsAudioConfig* config) try {
    if (!r || !config || config->size != sizeof(OcsAudioConfig)) return OCS_ERR_INVALID;
    r->audio.reset();
    auto audio = std::make_unique<AudioCaptureCore>();
    if (!audio->InitializeForClip(ToClipConfig(*config))) {
        return OCS_ERR_AUDIO;
    }
    r->audio = std::move(audio);
    return OCS_OK;
} catch (...) {
    return OCS_ERR_EXCEPTION;
}

void ocs_recorder_update_audio(OcsRecorder* r, const OcsAudioConfig* config) {
    try {
        if (r && r->audio && config && config->size == sizeof(OcsAudioConfig)) r->audio->UpdateClip(ToClipConfig(*config));
    } catch (...) {
    }
}

void ocs_recorder_stop_audio(OcsRecorder* r) {
    try {
        if (r) r->audio.reset();
    } catch (...) {
    }
}

void ocs_recorder_force_keyframe(OcsRecorder* r) {
    if (r && r->encoder) r->encoder->ForceKeyframe();
}

int32_t ocs_recorder_tick(OcsRecorder* r, uint32_t timeout_ms, void* user, OcsPacketFn video, OcsAudioPacketFn audio, OcsTickInfo* info) try {
    if (!r || !video || !audio || (!r->window && !r->monitor)) return OCS_TICK_ERROR;

    int32_t result = r->Acquire(timeout_ms);
    // Textura de outro tamanho: CopyResource falharia em silêncio e o vídeo congelaria.
    if (result == OCS_TICK_FRAME && r->SizeChanged()) result = OCS_TICK_RESIZED;

    const bool fresh = result == OCS_TICK_FRAME;
    if (fresh) r->hasImage = true;
    // Tela parada não gera quadro novo. Sai da última textura composta: o keyframe pedido, ou a
    // imagem que a cota recusou (senão o vídeo ficaria na penúltima até o próximo keyframe).
    const bool idle = result == OCS_TICK_TIMEOUT && r->hasImage;
    const bool keyframe = r->encoder && r->encoder->KeyframePending();
    const bool encode = r->encoder && (fresh || (idle && (keyframe || r->pending)));
    const bool minor = !keyframe && (fresh ? r->MinorUpdate() : true);

    uint32_t encodeUs = 0;
    std::vector<EncodedPacket> packets;
    if (encode) {
        const int64_t ptsUs = QpcNowUs();
        packets = r->encoder->EncodeFrame(r->Texture(), ptsUs, minor);
        r->pending = !r->encoder->LastFrameAccepted();
        if (!r->pending) encodeUs = static_cast<uint32_t>(std::max<int64_t>(1, QpcNowUs() - ptsUs));
    } else if (r->encoder) {
        packets = r->encoder->TakeReady();
    }
    const int64_t nowUs = QpcNowUs();
    uint32_t latencyUs = 0;
    for (const auto& packet : packets) {
        latencyUs = std::max(latencyUs, static_cast<uint32_t>(nowUs - packet.ptsUs));
        video(user, packet.data.data(), packet.data.size(), packet.ptsUs);
    }
    if (r->audio) {
        for (const auto& packet : r->audio->PollEncodedPackets()) {
            audio(user, packet.track, packet.data.data(), packet.data.size(), packet.ptsUs);
        }
    }
    if (info) *info = {r->Width(), r->Height(), encodeUs, latencyUs, result == OCS_TICK_FRAME && r->MinorUpdate(),
                      r->audio ? r->audio->MicLevelDb() : -100.f};
    return result;
} catch (...) {
    return OCS_TICK_ERROR;
}

void ocs_recorder_audio_stats(OcsRecorder* r, OcsAudioStats* out) {
    if (!out) return;
    *out = {};
    if (!r || !r->audio) return;
    const auto stats = r->audio->TakeMixStats();
    *out = {stats.maxArrivalLagMs, stats.lateSamples, r->audio->LastRms()};
}

} // extern "C"
