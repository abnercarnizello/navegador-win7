@echo off
rem Abre o sistema em cada motor, um de cada vez, e mostra quanto cada um gasta neste PC.
title Navegador: memoria
cd /d "%~dp0"
mode con cols=100 lines=30 >nul 2>&1
echo.
echo   Medindo. Leva uns 3 minutos: janelas vao abrir e fechar sozinhas, nao mexa nelas.
echo.
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0medir-memoria.ps1"
echo.
echo   Tire uma foto desta tela. O texto tambem ficou em memoria.txt.
pause >nul
