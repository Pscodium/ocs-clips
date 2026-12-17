#pragma once

#include <algorithm>
#include <chrono>

// Pacing compartilhado pelos dois encoders (NVENC e Media Foundation) — decide se um frame
// capturado AGORA deve ser codificado ou pulado pra manter o fps alvo (NVENC assume taxa constante
// pro cálculo de bitrate CBR; fonte mais rápida que o alvo, ex. monitor 165Hz, precisa ser podada).
//
// Token bucket: crédito acumula no ritmo do fps alvo (teto `kMaxTokens`), cada frame aceito gasta 1.
// Histórico de bugs reais que isso resolve:
// - Grade fixa estrita (`now >= próximo ponto`): fonte e alvo no mesmo ritmo, frame chegando 0.1ms
//   antes do ponto = descartado — ~1 em 6 jogado fora (medido: 64 capturados/s, só ~50 codificados).
// - Grade com tolerância de 1/4 de intervalo: ainda descartava frame ÚNICO de fonte irregular — jogo
//   a 60fps capturado por WGC chega com espaçamento tipo 10ms/23ms (quantizado pela composição do
//   DWM); o de 10ms era podado e o seguinte só vinha 23ms depois (medido: 56 entregues/s, 52
//   codificados). Com crédito acumulado, uma fonte que está ABAIXO do alvo nunca perde frame; uma
//   acima do alvo continua limitada à média do alvo.
//
// `minor`: mudança pequena na tela, fora do jogo (docs/captura-nativa.md). Medido: jogo a 60 fps
// num monitor com ~7 mudanças pequenas por segundo perdia 16 a 48 quadros em 10 s, porque cada uma
// gastava o crédito do quadro seguinte do jogo. Enquanto chegam quadros normais ela não é
// codificada: vai de carona no próximo. Sem quadro normal há `kMinorHold` (área de trabalho com só o
// mouse andando), vale como quadro normal e chega ao fps alvo. Exigir só o balde cheio não bastou:
// com o jogo um pouco atrasado ela passava e tirava a folga de jitter dele.
//
// Folga: jogo a 60 fps usa a cota de 60 inteira, então cada quadro extra do Windows (~1,5/s medidos,
// de tela cheia, com o jogo cobrindo o monitor) expulsava um do jogo. Com a fonte até `kSlack` acima do
// alvo, o crédito repõe `kSlack` mais rápido e cabe tudo. Fonte mais rápida (120, 165 fps) volta ao
// limite exato: ali a folga só deixaria a cadência irregular.
class FramePacer {
public:
    void Reset(int fps) {
        fps_ = fps > 0 ? fps : 30;
        tokens_ = kMaxTokens;
        last_ = {};
        lastNormal_ = {};
        windowStart_ = {};
        arrivals_ = 0;
        nearTarget_ = true;
    }

    // true = codifica esse frame (gasta crédito); false = pula.
    bool ShouldEncode(std::chrono::steady_clock::time_point now, bool minor = false) {
        if (last_.time_since_epoch().count() != 0) {
            const double elapsedS = std::chrono::duration<double>(now - last_).count();
            tokens_ = std::min(kMaxTokens, tokens_ + elapsedS * fps_ * (nearTarget_ ? kSlack : 1.0));
        }
        last_ = now;
        if (!minor) {
            lastNormal_ = now;
            MeasureSource(now);
        } else if (now - lastNormal_ < kMinorHold) {
            return false;
        }
        if (tokens_ < 1.0) return false;
        tokens_ -= 1.0;
        return true;
    }

private:
    // Ritmo da fonte no último segundo.
    void MeasureSource(std::chrono::steady_clock::time_point now) {
        const double windowS = std::chrono::duration<double>(now - windowStart_).count();
        if (windowS >= 1.0) {
            // Janela longa demais = tela estava parada: não é fonte rápida.
            nearTarget_ = arrivals_ <= fps_ * kSlack * windowS;
            windowStart_ = now;
            arrivals_ = 0;
        }
        arrivals_++;
    }

    static constexpr double kSlack = 1.15;
    // Teto do crédito: 2 frames — absorve jitter de entrega da fonte sem deixar uma rajada longa
    // passar depois de tela parada (no máximo 2 frames colados).
    static constexpr double kMaxTokens = 2.0;
    // Três quadros a 60 fps: cobre jogo a 20 fps ou mais sem atrasar o mouse de forma visível.
    static constexpr auto kMinorHold = std::chrono::milliseconds(50);
    int fps_ = 30;
    double tokens_ = kMaxTokens;
    std::chrono::steady_clock::time_point last_{};
    std::chrono::steady_clock::time_point lastNormal_{};
    std::chrono::steady_clock::time_point windowStart_{};
    int arrivals_ = 0;
    bool nearTarget_ = true;
};
