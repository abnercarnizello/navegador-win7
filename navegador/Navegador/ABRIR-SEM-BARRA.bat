@echo off
rem Reserva: abre o sistema e os geradores de laudo direto no motor, com o mesmo perfil, sem a barra.
setlocal enableextensions
cd /d "%~dp0"
set "MOTOR="
rem Num Windows de 64 bits, o motor de 64 gasta menos.
if not "%PROCESSOR_ARCHITECTURE%%PROCESSOR_ARCHITEW6432%"=="x86" if exist "%~dp0motor64" (
  for /r "%~dp0motor64" %%F in (chrome.exe) do if not defined MOTOR if exist "%%F" set "MOTOR=%%F"
)
for /r "%~dp0motor" %%F in (chrome.exe) do if not defined MOTOR if exist "%%F" set "MOTOR=%%F"
if not defined MOTOR (
  echo Falta o chrome.exe na pasta motor64 ou motor. Veja o LEIA-ME.
  pause
  exit /b 1
)
rem Sem estas preferencias o motor guardaria senhas e nomes digitados.
if not exist "%~dp0perfil\Default\Preferences" (
  md "%~dp0perfil\Default" 2>nul
  >"%~dp0perfil\Default\Preferences" echo {"credentials_enable_service":false,"credentials_enable_autosignin":false,"profile":{"password_manager_enabled":false},"autofill":{"enabled":false,"profile_enabled":false,"credit_card_enabled":false},"translate":{"enabled":false},"browser":{"check_default_browser":false}}
)
for /f "usebackq tokens=1,* delims== " %%A in ("%~dp0navegador.ini") do if /i "%%A"=="endereco" (
  start "" "%MOTOR%" "--user-data-dir=%~dp0perfil" --no-first-run --no-default-browser-check --renderer-process-limit=1 --process-per-site --in-process-gpu --enable-features=NetworkServiceInProcess2 --disable-features=MediaRouter,DialMediaRouteProvider,Translate,OptimizationHints,SpareRendererForSitePerProcess --disable-breakpad --disable-extensions --disable-background-networking --disable-sync --disable-component-update --disable-print-preview --disk-cache-size=52428800 "--app=%%B"
  ping -n 5 127.0.0.1 >nul
)
for %%F in ("%~dp0laudos\*.htm*") do (
  start "" "%MOTOR%" "--user-data-dir=%~dp0perfil" --no-first-run --no-default-browser-check --renderer-process-limit=1 --process-per-site --in-process-gpu --enable-features=NetworkServiceInProcess2 --disable-features=MediaRouter,DialMediaRouteProvider,Translate,OptimizationHints,SpareRendererForSitePerProcess --disable-breakpad --disable-extensions --disable-background-networking --disable-sync --disable-component-update --disable-print-preview --disk-cache-size=52428800 "--app=file:///%%~fF"
  ping -n 3 127.0.0.1 >nul
)
exit /b 0
