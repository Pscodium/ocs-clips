// Nome amigável do programa dono de uma janela ("Rocket League"), para o nome do clipe.
#include "AppName.h"
#include "ocs_capture.h"

#include <windows.h>
#include <dwmapi.h>

#include <algorithm>
#include <string>
#include <vector>

namespace {

std::wstring FileDescription(const std::wstring& path) {
    DWORD handle = 0;
    const DWORD size = GetFileVersionInfoSizeW(path.c_str(), &handle);
    if (!size) return L"";
    std::vector<BYTE> data(size);
    if (!GetFileVersionInfoW(path.c_str(), 0, size, data.data())) return L"";
    struct LangCp { WORD lang; WORD cp; };
    LangCp* langs = nullptr;
    UINT len = 0;
    if (!VerQueryValueW(data.data(), L"\\VarFileInfo\\Translation", reinterpret_cast<void**>(&langs), &len) || len < sizeof(LangCp)) return L"";
    wchar_t key[64];
    swprintf_s(key, L"\\StringFileInfo\\%04x%04x\\FileDescription", langs[0].lang, langs[0].cp);
    wchar_t* text = nullptr;
    if (!VerQueryValueW(data.data(), key, reinterpret_cast<void**>(&text), &len) || !text || len <= 1) return L"";
    return text;
}

} // namespace

std::wstring ProcessAppName(DWORD pid) {
    const HANDLE process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, FALSE, pid);
    if (!process) return L"";
    wchar_t buffer[MAX_PATH * 2];
    DWORD length = MAX_PATH * 2;
    const bool ok = QueryFullProcessImageNameW(process, 0, buffer, &length);
    CloseHandle(process);
    if (!ok) return L"";

    const std::wstring path(buffer, length);
    const std::wstring description = FileDescription(path);
    if (!description.empty()) return description;
    const std::wstring file = path.substr(path.find_last_of(L"\\/") + 1);
    return file.substr(0, file.find_last_of(L'.'));
}

namespace {

// Vazio na área de trabalho, na barra de tarefas e no próprio app. O título da janela fica de fora de
// propósito: pode ter informação pessoal.
std::wstring AppName(HWND hwnd) {
    if (!hwnd || hwnd == GetShellWindow()) return L"";
    wchar_t cls[64] = {};
    GetClassNameW(hwnd, cls, 64);
    for (const wchar_t* shell : {L"Progman", L"WorkerW", L"Shell_TrayWnd"}) {
        if (wcscmp(cls, shell) == 0) return L"";
    }
    DWORD pid = 0;
    GetWindowThreadProcessId(hwnd, &pid);
    if (!pid || pid == GetCurrentProcessId()) return L"";
    return ProcessAppName(pid);
}

bool IsOwn(HWND hwnd) {
    DWORD pid = 0;
    GetWindowThreadProcessId(hwnd, &pid);
    return pid == GetCurrentProcessId();
}

// Janela de primeiro plano. Se for este app (o botão "Salvar clipe" da janela), vale a janela de
// programa logo atrás dele: é o que o usuário estava usando.
HWND Foreground() {
    const HWND top = GetForegroundWindow();
    if (!top || !IsOwn(top)) return top;
    for (HWND next = GetWindow(top, GW_HWNDNEXT); next; next = GetWindow(next, GW_HWNDNEXT)) {
        if (!IsWindowVisible(next) || IsIconic(next) || GetWindow(next, GW_OWNER) || IsOwn(next)) continue;
        if (GetWindowLongW(next, GWL_EXSTYLE) & WS_EX_TOOLWINDOW) continue;
        BOOL cloaked = FALSE;  // janelas de outras áreas de trabalho virtuais e apps suspensos
        DwmGetWindowAttribute(next, DWMWA_CLOAKED, &cloaked, sizeof(cloaked));
        if (!cloaked) return next;
    }
    return nullptr;
}

} // namespace

extern "C" int32_t ocs_app_name(uint64_t hwnd, wchar_t* out, int32_t capacity) try {
    if (!out || capacity <= 0) return 0;
    const std::wstring name = AppName(hwnd ? reinterpret_cast<HWND>(static_cast<uintptr_t>(hwnd)) : Foreground());
    const size_t count = std::min(name.size(), static_cast<size_t>(capacity));
    std::copy_n(name.data(), count, out);
    return static_cast<int32_t>(count);
} catch (...) {
    return 0;
}
