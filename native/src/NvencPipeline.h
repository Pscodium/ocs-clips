#pragma once

#include <cstdint>
#include <vector>

#include "../vendor/nvenc/NvEncoderD3D11.h"

// Um pacote com o timestamp do quadro que o gerou, não o de quando saiu do encoder.
struct EncodedPacket {
    std::vector<uint8_t> data;
    int64_t ptsUs = 0;
};

// NVENC sem espera na thread de captura: `Send` entrega o quadro e volta, `TakeReady` recolhe o que já
// terminou. Com a GPU saturada por um jogo, o encode às vezes só roda no fim do quadro do jogo (~27 ms
// medidos); esperar ali fazia o monitor perder quadro. Usa os eventos de conclusão que o wrapper da
// NVIDIA já cria, sem alterar o vendor. Tudo numa thread só.
class NvencPipeline final : public NvEncoderD3D11 {
public:
    // Quadros em voo. Cada um custa uma textura ARGB de vídeo (~8 MB em 1080p).
    static constexpr uint32_t kBuffers = 4;

    NvencPipeline(ID3D11Device* device, uint32_t width, uint32_t height)
        : NvEncoderD3D11(device, width, height, NV_ENC_BUFFER_FORMAT_ARGB, kBuffers - 1) {}

    bool HasFreeSlot() const { return InFlight() < m_nEncoderBuffer; }

    void Send(NV_ENC_PIC_PARAMS* params) { EncodeFrame(params); }

    // Espera até `timeoutMs` só pelo mais antigo; os outros entram se já estiverem prontos.
    void TakeReady(std::vector<EncodedPacket>& out, DWORD timeoutMs) {
        while (InFlight() > 0) {
            const int slot = m_iGot % m_nEncoderBuffer;
            // Sem suporte a evento (não ocorre no Windows), o lock abaixo é que espera.
            if (!m_vpCompletionEvent.empty()) {
                if (WaitForSingleObject(m_vpCompletionEvent[slot], timeoutMs) != WAIT_OBJECT_0) return;
                SetEvent(m_vpCompletionEvent[slot]); // GetLockBitstream espera o mesmo evento de novo
            }
            timeoutMs = 0;
            NvEncOutputFrame frame;
            GetLockBitstream(m_iGot, m_vBitstreamOutputBuffer[slot], frame);
            UnLockBitstream(m_iGot, m_vBitstreamOutputBuffer[slot]);
            m_iGot++;
            out.push_back({std::move(frame.frame), static_cast<int64_t>(frame.timeStamp)});
        }
    }

    int32_t InFlight() const { return m_iToSend.load() - m_iGot; }
};
