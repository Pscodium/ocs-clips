#pragma once

#include <windows.h>

#include <string>
#include <vector>

struct DisplayInfo {
    // Caminho do dispositivo: o mesmo depois de reiniciar, enquanto o monitor estiver na mesma porta.
    std::wstring id;
    std::wstring name;
    int x = 0, y = 0, width = 0, height = 0;
};

// Monitores em uso, em coordenadas da tela virtual. Não cria device D3D.
std::vector<DisplayInfo> ListDisplays();
