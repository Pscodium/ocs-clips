// Miniatura e lixeira do Windows, para a biblioteca de clipes. Roda na thread de quem chama.
#include "ocs_capture.h"

#include <windows.h>
#include <shellapi.h>
#include <shlobj.h>
#include <wrl/client.h>

#include <string>

namespace {

struct ComScope {
    const HRESULT hr = CoInitializeEx(nullptr, COINIT_APARTMENTTHREADED);
    ~ComScope() {
        if (SUCCEEDED(hr)) CoUninitialize();
    }
};

} // namespace

// A mesma miniatura (e o mesmo cache) do Explorador de Arquivos, em BGRX de cima para baixo.
extern "C" int32_t ocs_thumbnail(const wchar_t* path, int32_t* width, int32_t* height, uint8_t* out, int32_t capacity) try {
    if (!path || !width || !height || !out) return 0;
    ComScope com;
    Microsoft::WRL::ComPtr<IShellItemImageFactory> factory;
    if (FAILED(SHCreateItemFromParsingName(path, nullptr, IID_PPV_ARGS(&factory)))) return 0;
    HBITMAP bitmap = nullptr;
    if (FAILED(factory->GetImage({*width, *height}, SIIGBF_THUMBNAILONLY, &bitmap))) return 0;

    BITMAP info{};
    GetObjectW(bitmap, sizeof(info), &info);
    const int rows = std::abs(info.bmHeight);
    const int32_t bytes = info.bmWidth * rows * 4;
    BITMAPINFO wanted{};
    wanted.bmiHeader = {sizeof(BITMAPINFOHEADER), info.bmWidth, -rows, 1, 32, BI_RGB};
    int copied = 0;
    if (bytes > 0 && bytes <= capacity) {
        const HDC dc = GetDC(nullptr);
        copied = GetDIBits(dc, bitmap, 0, rows, out, &wanted, DIB_RGB_COLORS);
        ReleaseDC(nullptr, dc);
    }
    DeleteObject(bitmap);
    if (copied != rows) return 0;
    *width = info.bmWidth;
    *height = rows;
    return bytes;
} catch (...) {
    return 0;
}

// Pasta ou arquivo escondido no Explorador. 1 = deu certo.
extern "C" int32_t ocs_hide(const wchar_t* path) try {
    if (!path || !*path) return 0;
    const DWORD attributes = GetFileAttributesW(path);
    if (attributes == INVALID_FILE_ATTRIBUTES) return 0;
    return (attributes & FILE_ATTRIBUTE_HIDDEN) || SetFileAttributesW(path, attributes | FILE_ATTRIBUTE_HIDDEN);
} catch (...) {
    return 0;
}

// 1 = foi para a lixeira. Se não couber nela, o Windows pergunta antes de apagar de vez.
extern "C" int32_t ocs_recycle(const wchar_t* path) try {
    if (!path || !*path) return 0;
    ComScope com;
    std::wstring list(path);
    list.push_back(L'\0'); // a lista termina em dois zeros
    SHFILEOPSTRUCTW operation{};
    operation.wFunc = FO_DELETE;
    operation.pFrom = list.c_str();
    operation.fFlags = FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_WANTNUKEWARNING | FOF_NOERRORUI | FOF_SILENT;
    return SHFileOperationW(&operation) == 0 && !operation.fAnyOperationsAborted;
} catch (...) {
    return 0;
}
