#Requires -Version 7
<#
Abre o motor que acabou de ser compilado, mede a memória com as duas páginas de teste e roda o ponta a ponta do navegador.
Roda na raiz do navegador-win7 e reaproveita ferramentas/motores.ps1 e ferramentas/fumaca.ps1. Não é um Windows 7:
mostra que o motor funciona e quanto ocupa, não que abre no 7.
Uso: fumaca_motor.ps1 <pasta com o chrome.exe> [-Saida pasta]
#>
param([Parameter(Mandatory)][string]$Pasta, [string]$Saida = 'fumaca')
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$raiz = Split-Path $PSScriptRoot
. (Join-Path $raiz 'ferramentas/motores.ps1')
$Pasta = (Resolve-Path $Pasta).Path.TrimEnd('\')
$null = New-Item -ItemType Directory -Force $Saida

Add-Type @'
using System; using System.Collections.Generic; using System.Runtime.InteropServices; using System.Text;
public static class JanelasMotor {
  delegate bool V(IntPtr h, IntPtr p);
  [DllImport("user32")] static extern bool EnumWindows(V v, IntPtr p);
  [DllImport("user32")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr h, StringBuilder s, int n);
  public static string[] Titulos() {
    var l = new List<string>();
    EnumWindows((h, p) => { var c = new StringBuilder(64); GetClassNameW(h, c, 64); var t = new StringBuilder(512); GetWindowTextW(h, t, 512);
      if (IsWindowVisible(h) && c.ToString() == "Chrome_WidgetWin_1" && t.Length > 0) l.Add(t.ToString()); return true; }, IntPtr.Zero);
    return l.ToArray();
  }
}
'@

$flags = @(Get-Content (Join-Path $raiz 'motores/supermium.txt') | Where-Object { $_ -match '^--' })
$laudo = (Resolve-Path (Join-Path $raiz 'testes/Gerador_teste.html')).Path
$tituloLaudo = (Get-Content $laudo -Raw) -match '<title>\s*([^<]+?)\s*</title>' ? $Matches[1] : 'Laudo'

function Measure-Motor([string]$onde) {
    $dir = $onde.TrimEnd('\') + '\'
    $perfil = Join-Path ([IO.Path]::GetTempPath()) "perfil-$([guid]::NewGuid().ToString('N').Substring(0, 8))"
    try {
        foreach ($url in 'http://127.0.0.1:8765/agenda.html', ([uri]$laudo).AbsoluteUri) {
            Start-Process "${dir}chrome.exe" -ArgumentList (@("--user-data-dir=`"$perfil`"") + $flags + "--app=$url")
            $titulo = $url -like 'http:*' ? 'Agenda pronta' : $tituloLaudo
            $relogio = [Diagnostics.Stopwatch]::StartNew()
            while (-not ([JanelasMotor]::Titulos() | Where-Object { $_.Contains($titulo) })) {
                if ($relogio.Elapsed.TotalSeconds -gt 60) { throw "não abriu '$titulo'; janelas: $([JanelasMotor]::Titulos() -join ' | ')" }
                Start-Sleep -Milliseconds 200
            }
        }
        Start-Sleep 45
        Get-Amostra $dir
    } finally {
        Stop-Motor $dir
        Remove-Item $perfil -Recurse -Force -ErrorAction SilentlyContinue
    }
}

# A cópia realocada repete o pior caso visto num Windows 7: cada processo com a sua cópia da chrome.dll.
$copia = "$Pasta-realocado"
Copy-Item $Pasta $copia -Recurse
& python (Join-Path $raiz 'ferramentas/forca_realocacao.py') $copia
if ($LASTEXITCODE) { throw 'não consegui forçar a realocação' }

$linhas = @('## Memória do motor compilado', '', 'Duas janelas, 45 s depois. Windows Server do GitHub, não um Windows 7 com 2 GB.', '',
    '| Motor | Processos | Privada (MB) | WS privado (MB) |', '|---|---:|---:|---:|')
$servidor = Start-Process python -PassThru -WindowStyle Hidden -ArgumentList @('-m', 'http.server', 8765, '--bind', '127.0.0.1',
    '--directory', "`"$(Join-Path $raiz 'bench')`"")
$medidas = [ordered]@{}
try {
    Start-Sleep 2
    foreach ($caso in @{ Nome = 'como saiu'; Onde = $Pasta }, @{ Nome = 'realocado'; Onde = $copia }) {
        $m = Measure-Motor $caso.Onde
        $medidas[$caso.Nome] = $m
        $linhas += "| $($caso.Nome) | $($m.processos) | $($m.privada_mb) | $($m.ws_privado_mb) |"
    }
} finally {
    Stop-Process -Id $servidor.Id -Force -ErrorAction SilentlyContinue
    $medidas | ConvertTo-Json -Depth 8 | Set-Content (Join-Path $Saida 'memoria.json') -Encoding utf8NoBOM
    $linhas | Write-Host
    if ($env:GITHUB_STEP_SUMMARY) { $linhas | Add-Content $env:GITHUB_STEP_SUMMARY -Encoding utf8NoBOM }
}

# Ponta a ponta com o Navegador.exe publicado no repositório.
$dist = Join-Path ([IO.Path]::GetTempPath()) "dist-$PID"
$zip = Get-ChildItem (Join-Path $raiz 'baixar') -Filter 'Navegador-win7-*.zip' | Sort-Object LastWriteTime | Select-Object -Last 1
Expand-Archive $zip.FullName $dist
& (Join-Path $raiz 'ferramentas/fumaca.ps1') (Join-Path $dist 'Navegador/Navegador.exe') $Pasta -Saida $Saida
exit $LASTEXITCODE
