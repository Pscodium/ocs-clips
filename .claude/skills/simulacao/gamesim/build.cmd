@echo off
rem Compila o gamesim.exe (jogo sintetico). Saida em %1 se for passado; senao, ao lado deste
rem arquivo (ignorado pelo git). Acha o Visual Studio instalado pelo vswhere.
setlocal
set OUT=%~1
if "%OUT%"=="" set OUT=%~dp0gamesim.exe
set "PATH=%PATH%;%ProgramFiles(x86)%\Microsoft Visual Studio\Installer"
for /f "usebackq delims=" %%i in (`vswhere.exe -latest -prerelease -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath`) do set VS=%%i
if "%VS%"=="" echo Visual Studio com C++ nao encontrado & exit /b 1
call "%VS%\VC\Auxiliary\Build\vcvars64.bat" >nul || exit /b 1
cl /nologo /utf-8 /O2 /EHsc /std:c++17 "%~dp0gamesim.cpp" /Fe:"%OUT%" /Fo:"%TEMP%\gamesim.obj" /link /SUBSYSTEM:CONSOLE >nul || exit /b 1
echo ok: %OUT%
