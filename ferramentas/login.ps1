#Requires -Version 7
<#
Abre a página de entrada do amigoapp num motor, com ajustes diferentes, e diz se o processo da página sobrevive.
Uso: login.ps1 <pasta do motor> [-Casos nomes]. Não entra em conta nenhuma: só carrega a tela de login.
sem-cet desliga a pilha de sombra do processador, que o Windows 7 não tem: com ela, o Supermium 150 R4 cai nesta página (0xc0000409 num ret).
#>
param([Parameter(Mandatory)][string]$Pasta, [string[]]$Casos)
$ErrorActionPreference = 'Stop'
$raiz = Split-Path $PSScriptRoot
. (Join-Path $PSScriptRoot 'motores.ps1')
$dir = (Resolve-Path $Pasta).Path.TrimEnd('\') + '\'
$f = @(Get-Content (Join-Path $raiz 'motores/supermium.txt') | Where-Object { $_ -match '^--' })
$todos = [ordered]@{
    'barra' = @(); 'barra-2' = @(); 'barra-3' = @(); 'sem-cet' = @(); 'sem-cet-2' = @(); 'sem-cet-3' = @()
}
$despejos = Join-Path ([IO.Path]::GetTempPath()) 'quedas'; $null = New-Item -ItemType Directory -Force $despejos
$wer = 'HKLM:\SOFTWARE\Microsoft\Windows\Windows Error Reporting\LocalDumps\chrome.exe'
$null = New-Item -Force $wer; Set-ItemProperty $wer DumpFolder $despejos; Set-ItemProperty $wer DumpType 1 -Type DWord
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
"CPU $((Get-CimInstance Win32_Processor).Name); $((Get-CimInstance Win32_OperatingSystem).Caption)"
foreach ($nome in $Casos ? $Casos : $todos.Keys) {
    if ($nome -like 'sem-cet*') { Set-ProcessMitigation -Name chrome.exe -Disable UserShadowStack } else { try { Set-ProcessMitigation -Name chrome.exe -Remove } catch { } }
    $perfil = Join-Path ([IO.Path]::GetTempPath()) "login-$nome"
    $antes = Get-Date
    Start-Process "${dir}chrome.exe" -ArgumentList (@("--user-data-dir=`"$perfil`"") + $f + $todos[$nome] + '--app=https://amigoapp.com.br/')
    Start-Sleep 35
    $m = Get-Amostra $dir
    $vivo = [bool](Get-CimInstance Win32_Process -Filter "Name='chrome.exe'" | Where-Object CommandLine -Match '--type=renderer')
    "LOGIN ${nome}: página $($vivo ? 'viva' : 'CAIU'); $($m.ws_privado_mb) MB privados; $(($m.detalhe | ForEach-Object { "$($_.tipo) $($_.ws_privado_mb)" }) -join ', ')"
    $b = [Drawing.Bitmap]::new(1024, 768); [Drawing.Graphics]::FromImage($b).CopyFromScreen(0, 0, 0, 0, $b.Size); $b.Save("$PWD/login-$nome.png")
    Stop-Motor $dir
    Get-WinEvent -FilterHashtable @{ LogName = 'Application'; Id = 1000; StartTime = $antes } -ErrorAction SilentlyContinue |
        ForEach-Object { "EVENTO $($_.Message -replace '\s+', ' ')" }
}
$cdb = "${env:ProgramFiles(x86)}\Windows Kits\10\Debuggers\x64\cdb.exe"
$d = Get-ChildItem $despejos -Filter *.dmp | Select-Object -First 1
if ($d -and (Test-Path $cdb)) { & $cdb -z $d.FullName -c '.exr -1;.ecxr;kn 15;q' | Select-Object -Last 40 | ForEach-Object { "CDB $_" } }
