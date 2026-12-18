#pragma once

#include <windows.h>

#include <string>

// Nome amigável do programa ("Google Chrome"), ou o do executável; vazio se o processo não abrir.
std::wstring ProcessAppName(DWORD pid);
