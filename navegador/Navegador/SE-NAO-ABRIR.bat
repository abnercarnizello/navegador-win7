@echo off
rem Testa os dois programas, mostra o motivo se nenhum abrir e deixa tudo em resultado.txt.
setlocal enableextensions
title Navegador: teste
cd /d "%~dp0"
mode con cols=110 lines=50 >nul 2>&1
set "R=%~dp0resultado.txt"
echo.
echo   Testando. Leva cerca de 1 minuto e uma barra pode piscar no topo da tela.
echo.
>"%R%" echo Navegador 0.1.2, teste em %date% %time:~0,5%
ver | find "." >>"%R%"
for %%M in (motor64 motor) do (
  dir /s /b "%~dp0%%M\chrome.exe" >nul 2>&1 && >>"%R%" echo Motor: chrome.exe na pasta %%M
)
powershell -NoProfile -Command "Get-WmiObject -Namespace root\SecurityCenter2 -Class AntiVirusProduct -ErrorAction SilentlyContinue | ForEach-Object { 'Antivirus: ' + $_.displayName }" >>"%R%" 2>nul
tasklist /fi "imagename eq Navegador.exe" 2>nul | find /i "Navegador.exe" >nul && >>"%R%" echo Havia uma copia presa do Navegador.exe
taskkill /f /im Navegador.exe >nul 2>&1
taskkill /f /im Navegador2.exe >nul 2>&1

set "BOM="
call :testar Navegador.exe && set "BOM=Navegador.exe"
call :testar Navegador2.exe && if not defined BOM set "BOM=Navegador2.exe"

>>"%R%" echo Quedas que o Windows anotou:
wevtutil qe Application /c:3 /rd:true /f:text "/q:*[System[Provider[@Name='Application Error' or @Name='Application Hang']] and EventData[Data='Navegador.exe' or Data='Navegador2.exe']]" 2>nul | findstr /i "Date falha exce fault offset" >>"%R%"
>>"%R%" echo Registro do programa:
if exist "%~dp0registro.txt" (
  powershell -NoProfile -Command "Get-Content -Encoding UTF8 '%~dp0registro.txt' | Where-Object { $_ } | Select-Object -Last 26" >>"%R%" 2>&1
) else if exist "%TEMP%\registro.txt" (
  type "%TEMP%\registro.txt" >>"%R%"
) else >>"%R%" echo   nenhum: o programa nem comecou

cls
type "%R%"
echo ----------------------------------------------------------------------------------------
echo   TIRE UMA FOTO DESTA TELA. O texto tambem ficou em resultado.txt.
if defined BOM echo   Funcionou: %BOM%. Aperte uma tecla e ele abre.
if not defined BOM echo   Nenhum abriu. Aperte uma tecla e o sistema abre sem a barra.
pause >nul
if defined BOM (start "" "%~dp0%BOM%") else call "%~dp0ABRIR-SEM-BARRA.bat"
exit /b 0

:testar
if not exist "%~dp0%~1" (
  >>"%R%" echo %~1: nao esta na pasta. O antivirus pode ter apagado.
  exit /b 1
)
powershell -NoProfile -Command "try { $p = [Diagnostics.Process]::Start('%~dp0%~1', '--teste'); if ($p.WaitForExit(45000)) { '%~1: codigo 0x{0:X8}' -f $p.ExitCode; if ($p.ExitCode) { exit 1 } } else { '%~1: travou'; $p.Kill(); exit 1 } } catch { '%~1: nao iniciou. ' + $_.Exception.Message; exit 1 }" >>"%R%" 2>&1
exit /b %errorlevel%
