# Compara, neste PC, a memoria do amigoapp aberto em cada motor. Escrito para o PowerShell 2.0 do Windows 7.
# Usa perfis temporarios e fecha so o que abriu. Nao faz login nem grava endereco ou titulo de pagina.
$ErrorActionPreference = 'Stop'
$aqui = Split-Path -Parent $MyInvocation.MyCommand.Path
$flags = '--no-first-run --no-default-browser-check --renderer-process-limit=1 --process-per-site --in-process-gpu --enable-features=NetworkServiceInProcess2 --disable-features=MediaRouter,DialMediaRouteProvider,Translate,OptimizationHints,SpareRendererForSitePerProcess --disable-breakpad --disable-extensions --disable-background-networking --disable-sync --disable-component-update --disable-print-preview --disk-cache-size=52428800'
$url = Get-Content (Join-Path $aqui 'navegador.ini') | Where-Object { $_ -match '^\s*endereco\s*=\s*(http\S+)' } |
    Select-Object -First 1 | ForEach-Object { ($_ -split '=', 2)[1].Trim() }
$laudo = Get-ChildItem (Join-Path $aqui 'laudos') | Where-Object { $_.Extension -like '.htm*' } | Select-Object -First 1

function Achar([string]$pasta) {
    if (Test-Path (Join-Path $aqui $pasta)) {
        Get-ChildItem (Join-Path $aqui $pasta) -Recurse -Filter chrome.exe | Select-Object -First 1 | ForEach-Object { $_.FullName }
    }
}
# O processo aberto e todos os que ele abriu.
function Familia([int]$raiz) {
    $todos = @(Get-WmiObject Win32_Process | Select-Object ProcessId, ParentProcessId)
    $ids = @($raiz)
    do {
        $antes = $ids.Count
        foreach ($p in $todos) {
            if (($ids -contains $p.ParentProcessId) -and -not ($ids -contains $p.ProcessId)) { $ids += [int]$p.ProcessId }
        }
    } while ($ids.Count -gt $antes)
    $ids
}
function LivreMB { [math]::Round((Get-WmiObject Win32_OperatingSystem).FreePhysicalMemory / 1KB) }

function Medir([string]$nome, [string]$exe, [string]$extra) {
    if (-not $exe -or -not (Test-Path $exe)) { return }
    Write-Host "  Medindo $nome..."
    $perfil = Join-Path $env:TEMP ('medir-' + [guid]::NewGuid().ToString('N').Substring(0, 8))
    $comum = "--user-data-dir=`"$perfil`" --no-first-run --no-default-browser-check $extra"
    $antes = LivreMB
    $p = [Diagnostics.Process]::Start($exe, "$comum --app=$url")
    Start-Sleep 25
    if ($laudo) { [void][Diagnostics.Process]::Start($exe, "$comum `"--app=file:///$($laudo.FullName -replace '\\', '/')`"") }
    Start-Sleep 30
    $ids = @(Familia $p.Id)
    $mem = @(Get-WmiObject Win32_PerfRawData_PerfProc_Process | Where-Object { $ids -contains $_.IDProcess } |
        ForEach-Object { $_.WorkingSetPrivate / 1MB })
    $depois = LivreMB
    $soma = 0; $mem | ForEach-Object { $soma += $_ }
    $linha = '{0,-26}{1,5} processos{2,8:0} MB{3,10} MB livres' -f $nome, $mem.Count, $soma, $depois
    $ids | ForEach-Object { Stop-Process -Id $_ -Force -ErrorAction SilentlyContinue }
    Start-Sleep 5
    Remove-Item $perfil -Recurse -Force -ErrorAction SilentlyContinue
    $linha
}

$edge = "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe"
$linhas = @("Memoria com o sistema e um laudo abertos, em $(Get-Date -Format 'dd/MM/yyyy HH:mm'). Livre antes: $(LivreMB) MB")
$motor64 = Achar 'motor64'
if ($motor64) { $linhas += Medir 'Supermium 64 bits' $motor64 $flags }
else { $linhas += Medir 'Supermium da pasta motor' (Achar 'motor') $flags }
$linhas += Medir 'Edge deste PC' $edge ''
$linhas | Set-Content (Join-Path $aqui 'memoria.txt') -Encoding UTF8
Write-Host ''
$linhas | ForEach-Object { Write-Host "  $_" }
