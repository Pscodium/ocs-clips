// Aviso de clipe salvo (ou não): janelinha nativa por cima de tudo, no canto da tela em uso. Não pega
// foco nem clique, para não atrapalhar o jogo, e some sozinha. Vive numa thread própria só enquanto
// aparece; não precisa de webview.
#include "ocs_capture.h"

#include <windows.h>

#include <mutex>
#include <string>
#include <thread>

namespace {

const wchar_t* const kClass = L"OcsClipsToast";
constexpr UINT_PTR kFade = 1;
constexpr UINT_PTR kHold = 2;
constexpr UINT kFrameMs = 15;
constexpr int kFadeStep = 255 * kFrameMs / 150;  // ~150 ms para aparecer ou sumir
constexpr UINT kHoldMs = 3500;

// Tamanhos em px a 96 dpi.
constexpr int kWidth = 360, kHeight = 72, kMargin = 16, kRadius = 14, kIcon = 26, kPad = 16;

// Cores de `ui/shared/theme.css` (tema escuro).
constexpr COLORREF kBg = RGB(0x1c, 0x1d, 0x21);
constexpr COLORREF kBorder = RGB(0x30, 0x32, 0x3a);
constexpr COLORREF kFg = RGB(0xec, 0xec, 0xef);
constexpr COLORREF kMuted = RGB(0xa0, 0xa3, 0xab);
constexpr COLORREF kOk = RGB(0x4c, 0xcf, 0x8a);
constexpr COLORREF kDanger = RGB(0xff, 0x6b, 0x6b);

struct Toast {
    std::wstring title, body;
    bool ok = true;
    int dpi = 96;
    int alpha = 0;
    bool closing = false;
};

std::mutex g_mutex;
HWND g_current = nullptr;

int Px(const Toast& t, int value) { return MulDiv(value, t.dpi, 96); }

HFONT Font(const Toast& t, int px, int weight, const wchar_t* face) {
    return CreateFontW(-Px(t, px), 0, 0, 0, weight, FALSE, FALSE, FALSE, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS,
                       CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, DEFAULT_PITCH, face);
}

void Text(HDC dc, HFONT font, COLORREF color, const std::wstring& text, RECT rect, UINT flags) {
    const HGDIOBJ old = SelectObject(dc, font);
    SetTextColor(dc, color);
    DrawTextW(dc, text.c_str(), static_cast<int>(text.size()), &rect, flags | DT_SINGLELINE | DT_NOPREFIX);
    SelectObject(dc, old);
    DeleteObject(font);
}

void Paint(HWND hwnd, const Toast& t) {
    PAINTSTRUCT ps;
    const HDC screen = BeginPaint(hwnd, &ps);
    RECT client;
    GetClientRect(hwnd, &client);
    // Desenha fora da tela e copia de uma vez: sem piscar.
    const HDC dc = CreateCompatibleDC(screen);
    const HBITMAP bitmap = CreateCompatibleBitmap(screen, client.right, client.bottom);
    const HGDIOBJ oldBitmap = SelectObject(dc, bitmap);

    const HBRUSH bg = CreateSolidBrush(kBg);
    const HPEN border = CreatePen(PS_SOLID, 1, kBorder);
    const HGDIOBJ oldBrush = SelectObject(dc, bg);
    const HGDIOBJ oldPen = SelectObject(dc, border);
    RoundRect(dc, 0, 0, client.right, client.bottom, Px(t, kRadius), Px(t, kRadius));
    SelectObject(dc, oldBrush);
    SelectObject(dc, oldPen);
    DeleteObject(bg);
    DeleteObject(border);

    SetBkMode(dc, TRANSPARENT);
    // CompletedSolid e StatusErrorFull: círculo cheio com o símbolo vazado.
    const std::wstring icon = t.ok ? L"\xEC61" : L"\xEB90";
    const int pad = Px(t, kPad), size = Px(t, kIcon);
    RECT iconRect{pad, (client.bottom - size) / 2, pad + size, (client.bottom + size) / 2};
    Text(dc, Font(t, kIcon, FW_NORMAL, L"Segoe MDL2 Assets"), t.ok ? kOk : kDanger, icon, iconRect,
         DT_CENTER | DT_VCENTER);

    const int left = pad * 2 + size - Px(t, 4), right = client.right - pad, middle = client.bottom / 2;
    Text(dc, Font(t, 15, FW_SEMIBOLD, L"Segoe UI"), kFg, t.title, {left, middle - Px(t, 22), right, middle},
         DT_BOTTOM | DT_END_ELLIPSIS);
    Text(dc, Font(t, 13, FW_NORMAL, L"Segoe UI"), kMuted, t.body, {left, middle + Px(t, 2), right, middle + Px(t, 22)},
         DT_TOP | DT_END_ELLIPSIS);

    BitBlt(screen, 0, 0, client.right, client.bottom, dc, 0, 0, SRCCOPY);
    SelectObject(dc, oldBitmap);
    DeleteObject(bitmap);
    DeleteDC(dc);
    EndPaint(hwnd, &ps);
}

LRESULT CALLBACK Proc(HWND hwnd, UINT msg, WPARAM wp, LPARAM lp) {
    auto* t = reinterpret_cast<Toast*>(GetWindowLongPtrW(hwnd, GWLP_USERDATA));
    switch (msg) {
    case WM_NCCREATE:
        SetWindowLongPtrW(hwnd, GWLP_USERDATA,
                          reinterpret_cast<LONG_PTR>(reinterpret_cast<CREATESTRUCTW*>(lp)->lpCreateParams));
        break;
    case WM_TIMER:
        if (!t) break;
        if (wp == kHold) {
            KillTimer(hwnd, kHold);
            t->closing = true;
            SetTimer(hwnd, kFade, kFrameMs, nullptr);
            return 0;
        }
        t->alpha += t->closing ? -kFadeStep : kFadeStep;
        if (t->alpha <= 0) {
            DestroyWindow(hwnd);
            return 0;
        }
        if (t->alpha >= 255) {
            t->alpha = 255;
            KillTimer(hwnd, kFade);
            SetTimer(hwnd, kHold, kHoldMs, nullptr);
        }
        SetLayeredWindowAttributes(hwnd, 0, static_cast<BYTE>(t->alpha), LWA_ALPHA);
        return 0;
    case WM_PAINT:
        if (t) {
            Paint(hwnd, *t);
            return 0;
        }
        break;
    case WM_ERASEBKGND:
        return 1;
    case WM_MOUSEACTIVATE:
        return MA_NOACTIVATE;
    case WM_CLOSE:
        DestroyWindow(hwnd);
        return 0;
    case WM_DESTROY: {
        std::lock_guard lock(g_mutex);
        if (g_current == hwnd) g_current = nullptr;
        PostQuitMessage(0);
        return 0;
    }
    }
    return DefWindowProcW(hwnd, msg, wp, lp);
}

void Run(Toast toast) {
    static std::once_flag registered;
    const HINSTANCE instance = GetModuleHandleW(nullptr);
    std::call_once(registered, [instance] {
        WNDCLASSEXW wc{sizeof(wc)};
        wc.lpfnWndProc = Proc;
        wc.hInstance = instance;
        wc.lpszClassName = kClass;
        RegisterClassExW(&wc);
    });

    // A tela em uso é a da janela da frente: normalmente, a do jogo.
    MONITORINFO monitor{sizeof(monitor)};
    GetMonitorInfoW(MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTOPRIMARY), &monitor);
    const RECT work = monitor.rcWork;

    constexpr DWORD exStyle = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED | WS_EX_TRANSPARENT;
    const HWND hwnd = CreateWindowExW(exStyle, kClass, L"OCS Clips", WS_POPUP, work.left, work.top, 1, 1, nullptr,
                                      nullptr, instance, &toast);
    if (!hwnd) return;
    SetLayeredWindowAttributes(hwnd, 0, 0, LWA_ALPHA);
    // Criada já na tela certa, a janela sabe a escala dela.
    toast.dpi = static_cast<int>(GetDpiForWindow(hwnd));
    const int width = Px(toast, kWidth), height = Px(toast, kHeight), margin = Px(toast, kMargin);
    SetWindowRgn(hwnd, CreateRoundRectRgn(0, 0, width + 1, height + 1, Px(toast, kRadius), Px(toast, kRadius)), FALSE);
    {
        // Um aviso por vez: o novo toma o lugar do anterior.
        std::lock_guard lock(g_mutex);
        if (g_current) PostMessageW(g_current, WM_CLOSE, 0, 0);
        g_current = hwnd;
    }
    SetWindowPos(hwnd, HWND_TOPMOST, work.right - width - margin, work.bottom - height - margin, width, height,
                 SWP_NOACTIVATE | SWP_SHOWWINDOW);
    SetTimer(hwnd, kFade, kFrameMs, nullptr);

    MSG msg;
    while (GetMessageW(&msg, nullptr, 0, 0) > 0) {
        DispatchMessageW(&msg);
    }
}

} // namespace

extern "C" void ocs_toast_show(const wchar_t* title, const wchar_t* body, int32_t ok) try {
    Toast toast;
    toast.title = title ? title : L"";
    toast.body = body ? body : L"";
    toast.ok = ok != 0;
    std::thread(Run, std::move(toast)).detach();
} catch (...) {
}
