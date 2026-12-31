@echo off
rem Troca o motor da pasta motor64 pelo da motor64-novo. Rodar de novo desfaz a troca.
title Navegador: trocar motor
cd /d "%~dp0"
echo.
tasklist | find /i "chrome.exe" >nul && (echo   Clique em Sair no Navegador, feche o Chrome e rode de novo. & goto fim)
if exist motor64-novo\chrome.exe goto troca
if exist motor64-antigo goto desfaz
echo   Falta a pasta motor64-novo ao lado deste arquivo.
goto fim

:troca
if exist motor64-antigo (echo   Ja existe motor64-antigo: apague ou renomeie essa pasta antes. & goto fim)
for /r motor64 %%f in (d3dcompiler_47.dll) do if exist "%%f" copy /y "%%f" motor64-novo\ >nul
if not exist motor64-novo\d3dcompiler_47.dll (echo   Nao achei d3dcompiler_47.dll na pasta motor64: o Supermium precisa estar nela. & goto fim)
ren motor64 motor64-antigo || goto erro
ren motor64-novo motor64 || (ren motor64-antigo motor64 & goto erro)
echo   Pronto: o Navegador agora abre com o motor novo. Rode este arquivo de novo para voltar ao antigo.
goto fim

:desfaz
ren motor64 motor64-novo || goto erro
ren motor64-antigo motor64 || (ren motor64-novo motor64 & goto erro)
echo   Voltou para o motor antigo. Rode este arquivo de novo para usar o novo.
goto fim

:erro
echo   O Windows nao deixou trocar as pastas. Feche o Navegador e tente de novo; nada mudou.

:fim
echo.
pause
