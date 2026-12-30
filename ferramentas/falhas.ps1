#Requires -Version 7
<#
O que aparece quando algo dá errado: sem motor, queda, erro interno, travamento, e os dois .bat do pacote.
Uso: falhas.ps1 <pasta Navegador do pacote> <pasta do motor extraído> [-Saida pasta]
#>
param([Parameter(Mandatory)][string]$Pasta, [Parameter(Mandatory)][string]$Motor, [string]$Saida = 'fumaca')
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @'
using System; using System.Runtime.InteropServices; using System.Text; using System.Collections.Generic;
public static class J {
  delegate bool V(IntPtr h, IntPtr p);
  [DllImport("user32", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string t);
  [DllImport("user32")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32")] static extern bool EnumWindows(V v, IntPtr p);
  [DllImport("user32")] static extern bool EnumChildWindows(IntPtr h, V v, IntPtr p);
  [DllImport("user32")] static extern bool IsWindowVisible(IntPtr h);
  static string T(IntPtr h) { var s = new StringBuilder(1024); GetWindowTextW(h, s, 1024); return s.ToString(); }
  public static string Caixa(IntPtr h) { string r = ""; EnumChildWindows(h, (f, p) => { r += T(f) + " "; return true; }, IntPtr.Zero); return r; }
  public static List<string> Janelas() {
    var l = new List<string>();
    EnumWindows((h, p) => { var c = new StringBuilder(64); GetClassNameW(h, c, 64);
      if (IsWindowVisible(h) && c.ToString() == "Chrome_WidgetWin_1") l.Add(T(h)); return true; }, IntPtr.Zero);
    return l;
  }
}
'@
$null = New-Item -ItemType Directory $Saida -Force
$falhas = 0
function Conferir([string]$que, [bool]$ok, [string]$detalhe = '') {
    if ($ok) { Write-Host "ok    $que $detalhe" } else { Write-Host "FALHA $que $detalhe"; $script:falhas++ }
}
function Foto([string]$nome) {
    $t = [Windows.Forms.Screen]::PrimaryScreen.Bounds
    $b = [Drawing.Bitmap]::new($t.Width, $t.Height)
    [Drawing.Graphics]::FromImage($b).CopyFromScreen(0, 0, 0, 0, $b.Size)
    $b.Save((Join-Path (Resolve-Path $Saida) "$nome.png"))
}
function Rodar([string]$exe, [string[]]$com, [int]$limite) {
    $p = Start-Process $exe -PassThru -ArgumentList $com
    $null = $p.Handle
    if (-not $p.WaitForExit($limite * 1000)) { $p.Kill(); return 'não saiu' }
    '0x{0:X8}' -f $p.ExitCode
}
# Abre, espera a caixa de erro, fotografa e fecha; devolve o texto dela.
function Caixa([string]$exe, [string[]]$com, [int]$limite, [string]$foto) {
    $p = if ($com) { Start-Process $exe -PassThru -ArgumentList $com } else { Start-Process $exe -PassThru }
    for ($i = 0; $i -lt $limite * 4; $i++) {
        $h = [J]::FindWindowW('#32770', 'Navegador')
        if ($h -ne [IntPtr]::Zero) {
            Start-Sleep 1; Foto $foto; $t = [J]::Caixa($h)
            $null = [J]::PostMessageW($h, 0x111, [IntPtr]2, [IntPtr]::Zero)
            $null = [J]::PostMessageW($h, 0x10, [IntPtr]::Zero, [IntPtr]::Zero)
            $null = $p.WaitForExit(5000)
            return $t
        }
        Start-Sleep -Milliseconds 250
    }
    if (-not $p.HasExited) { $p.Kill() }
    ''
}

$base = Join-Path ([IO.Path]::GetTempPath()) "falhas $PID"
Copy-Item $Pasta $base -Recurse
"[destino]`r`nnome = Agenda`r`nendereco = http://127.0.0.1:8766/agenda.html" | Set-Content (Join-Path $base 'navegador.ini') -Encoding utf8NoBOM
Copy-Item (Join-Path $PSScriptRoot '../testes/Gerador_teste.html') (Join-Path $base 'laudos')
$registro = Join-Path $base 'registro.txt'
foreach ($nome in 'Navegador.exe', 'Navegador2.exe') {
    $exe = Join-Path $base $nome
    $t = Caixa $exe @() 20 "sem-motor-$nome"
    Conferir "$nome sem motor avisa" ($t -match 'Falta o motor') $t
}
Remove-Item (Join-Path $base 'motor64') -Recurse
$null = New-Item -ItemType Junction (Join-Path $base 'motor64') -Target (Resolve-Path $Motor).Path
foreach ($nome in 'Navegador.exe', 'Navegador2.exe') {
    $exe = Join-Path $base $nome
    $c = Rodar $exe @('--teste') 30; Conferir "$nome abre e sai no teste" ($c -eq '0x00000000') $c
    $c = Rodar $exe @('--teste=queda') 30; Conferir "$nome com queda" ($c -eq '0xC0000005') $c
    $c = Rodar $exe @('--teste=panico') 30; Conferir "$nome com erro interno" ($c -eq '0x00000065') $c
}
# Os mesmos exes sem as funções que o Windows 7 não tem: passam pelos caminhos de reserva da biblioteca do Rust.
foreach ($nome in 'Navegador.exe', 'Navegador2.exe') {
    $sim = Join-Path $base "simula-$nome"
    & python (Join-Path $PSScriptRoot 'simula_win7.py') (Join-Path $base $nome) $sim
    $c = Rodar $sim @('--teste') 30; Conferir "$nome sem as funções novas" ($c -eq '0x00000000') $c
}
$c = Rodar (Join-Path $base 'Navegador.exe') @('--teste=trava') 40; Conferir 'travado, sai sozinho' ($c -eq '0x00000003') $c
$linhas = Get-Content $registro -Encoding utf8
Conferir 'o registro diz onde caiu' (@($linhas -match 'CAIU: Código 0xC0000005 em Navegador').Count -eq 2)
Conferir 'o registro diz o erro interno' (@($linhas -match 'CAIU: Erro interno em .*registro.rs').Count -eq 2)

# Cópia presa: a segunda abertura encerra a primeira e abre.
$presa = Start-Process (Join-Path $base 'Navegador.exe') -PassThru -ArgumentList '--teste=presa'
$servidor = Start-Process python -PassThru -WindowStyle Hidden -ArgumentList @('-m', 'http.server', 8766, '--bind', '127.0.0.1',
    '--directory', "`"$((Resolve-Path (Join-Path $PSScriptRoot '../bench')).Path)`"")
try {
    Start-Sleep 1
    $p = Start-Process (Join-Path $base 'Navegador.exe') -PassThru
    for ($i = 0; $i -lt 160 -and [J]::FindWindowW('NavegadorWin7Barra', [NullString]::Value) -eq [IntPtr]::Zero; $i++) { Start-Sleep -Milliseconds 250 }
    Conferir 'cópia presa é encerrada' ($presa.HasExited -and -not $p.HasExited) "$($i / 4) s"
    Stop-Process -Id $p.Id; Get-Process chrome -ErrorAction SilentlyContinue | Where-Object Path -like "*$(Split-Path $Motor -Leaf)*" | Stop-Process -Force
    Start-Sleep 2

    # Reserva sem a barra.
    & cmd /c "`"$(Join-Path $base 'ABRIR-SEM-BARRA.bat')`" < nul"
    for ($i = 0; $i -lt 60 -and [J]::Janelas().Count -lt 2; $i++) { Start-Sleep 1 }
    $j = [J]::Janelas() -join ' | '
    Conferir 'ABRIR-SEM-BARRA abre o sistema e o laudo' ($j -match 'Agenda' -and $j -match 'Laudo') $j
    Foto 'sem-barra'
    Get-Process chrome -ErrorAction SilentlyContinue | Where-Object Path -like "*$(Split-Path $Motor -Leaf)*" | Stop-Process -Force

    # Comparação de memória, no PowerShell do Windows.
    & cmd /c "`"$(Join-Path $base 'MEDIR-MEMORIA.bat')`" < nul" | Write-Host
    $m = Get-Content (Join-Path $base 'memoria.txt') -Encoding utf8
    Conferir 'MEDIR-MEMORIA mede o motor e o Edge' (@($m -match '^(Supermium 64|Edge).* [1-9]\d* processos +[1-9]\d+ MB').Count -eq 2) ($m -join ' / ')

    # Teste guiado: primeiro com os dois bons, depois com um que o Windows não aceita e outro que sumiu.
    Remove-Item $registro
    & cmd /c "`"$(Join-Path $base 'SE-NAO-ABRIR.bat')`" < nul"
    $r = Get-Content (Join-Path $base 'resultado.txt') -Encoding oem
    Write-Host ($r -join "`n")
    $bom = @($r -match 'codigo 0x00000000').Count -eq 2
    Conferir 'SE-NAO-ABRIR aprova os dois' $bom
    if (-not $bom) {
        (Get-Content (Join-Path $base 'SE-NAO-ABRIR.bat')) -replace '^@echo off', '@echo on' | Set-Content (Join-Path $base 'eco.bat') -Encoding ascii
        & cmd /c "`"$(Join-Path $base 'eco.bat')`" < nul 2>&1" | Write-Host
    }
    Start-Sleep 3
    Get-Process Navegador, chrome -ErrorAction SilentlyContinue | Stop-Process -Force
    Start-Sleep 2
    'isto não é um programa' | Set-Content (Join-Path $base 'Navegador.exe'); Remove-Item (Join-Path $base 'Navegador2.exe')
    & cmd /c "`"$(Join-Path $base 'SE-NAO-ABRIR.bat')`" < nul"
    $r = Get-Content (Join-Path $base 'resultado.txt') -Encoding oem
    Write-Host ($r -join "`n")
    for ($i = 0; $i -lt 60 -and [J]::Janelas().Count -lt 2; $i++) { Start-Sleep 1 }
    Conferir 'SE-NAO-ABRIR explica e abre a reserva' (($r -match 'nao iniciou') -and ($r -match 'nao esta na pasta') -and [J]::Janelas().Count -ge 2) ([J]::Janelas() -join ' | ')
} finally {
    Get-Process chrome -ErrorAction SilentlyContinue | Stop-Process -Force
    Stop-Process -Id $servidor.Id -ErrorAction SilentlyContinue
}
if ($falhas) { Write-Host "Falhas: $falhas"; exit 1 }
