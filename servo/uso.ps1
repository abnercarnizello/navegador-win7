#Requires -Version 7
<#
O que só aparece usando: a tecla de acento do teclado brasileiro (ABNT2), num campo comum e num de senha, contra o que o próprio
Windows escreveu; a janela principal, que tem de continuar desenhando depois que uma aberta por ela fecha; e a memória e o processador numa página que nunca para, com a janela à vista e coberta.
Uso: uso.ps1 <pasta do motor> [-SoMede]. Precisa de um servidor em 127.0.0.1:8765 na raiz com a pasta ramo/servo.
#>
param([Parameter(Mandatory)][string]$Motor, [switch]$SoMede)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class T {
  [StructLayout(LayoutKind.Sequential)] struct K { public ushort vk, scan; public uint flags, time; public IntPtr extra; }
  [StructLayout(LayoutKind.Explicit, Size = 40)] struct I { [FieldOffset(0)] public uint tipo; [FieldOffset(8)] public K k; }
  [DllImport("user32.dll")] static extern uint SendInput(uint n, I[] i, int t);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr LoadKeyboardLayoutW(string nome, uint f);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, uint d, IntPtr e);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, int[] r);
  public static void Tecla(int s, bool shift) {
    if (shift) Uma(0x2A, 8); Uma(s, 8); Uma(s, 10); if (shift) Uma(0x2A, 10);
  }
  static void Uma(int s, uint f) { var i = new I { tipo = 1 }; i.k.scan = (ushort)s; i.k.flags = f; SendInput(1, new[] { i }, 40); }
}
'@
$exe = (Resolve-Path "$Motor/chrome.exe").Path
function Abre($pagina) {
    $perfil = Join-Path $env:RUNNER_TEMP "uso-$([guid]::NewGuid().ToString('N').Substring(0, 8))"
    $null = New-Item -ItemType Directory $perfil
    Start-Process $exe -PassThru -ArgumentList "--user-data-dir=$perfil", "--app=http://127.0.0.1:8765/ramo/servo/$pagina"
}
function Processos { Get-Process chrome -ErrorAction SilentlyContinue | Where-Object Path -EQ $exe }
function Espera([double]$s, $f) { $ate = (Get-Date).AddSeconds($s); while ((Get-Date) -lt $ate) { if ($f) { [Windows.Forms.Application]::DoEvents() }; Start-Sleep -Milliseconds 50 } }
function Cpu($f) { $a = (Processos | Measure-Object CPU -Sum).Sum; Espera 8 $f; [math]::Round(((Processos | Measure-Object CPU -Sum).Sum - $a) / 8 * 100) }
function Ram {
    $ids = @(Processos | ForEach-Object Id)
    $ws = Get-CimInstance Win32_PerfRawData_PerfProc_Process -Property IDProcess, WorkingSetPrivate | Where-Object { $_.IDProcess -in $ids } | ForEach-Object { [math]::Round($_.WorkingSetPrivate / 1MB) }
    "$(($ws | Measure-Object -Sum).Sum) MB ($($ws -join ' + '))"
}
function Fecha { Processos | Stop-Process -Force; Start-Sleep 1 }

$falhou = $false
if (-not $SoMede) {
    # acento: til, circunflexo, agudo, crase, trema; depois de cada um, a, espaço, b e o mesmo acento de novo.
    $acentos = @(0x28, $false), @(0x28, $true), @(0x1A, $false), @(0x1A, $true), @(0x07, $true)
    function Digita($cada) {
        foreach ($a in $acentos) { foreach ($d in @(0x1E, $false), @(0x39, $false), @(0x30, $false), $a) { [T]::Tecla($a[0], $a[1]); & $cada; [T]::Tecla($d[0], $d[1]); & $cada } }
    }
    $br = [T]::LoadKeyboardLayoutW('00010416', 1)
    # O que uma caixa de texto do próprio Windows recebe com as mesmas teclas: ã ~ ~b ~~ â ^ ^b ^^ á ´ ´b ´´ à ` `b `` ä ¨ ¨b ¨¨
    $certo = 'e3,7e,7e,62,7e,7e,e2,5e,5e,62,5e,5e,e1,b4,b4,62,b4,b4,e0,60,60,62,60,60,e4,a8,a8,62,a8,a8'
    $p = Abre 'teclas.html'; Start-Sleep 12; $p.Refresh(); $h = $p.MainWindowHandle
    $r = [int[]]::new(4); $null = [T]::GetWindowRect($h, $r)
    $null = [T]::PostMessageW($h, 0x50, 0, $br); Start-Sleep 1
    $null = [T]::SetCursorPos(($r[0] + $r[2]) / 2, $r[1] + ($r[3] - $r[1]) * 0.3); [T]::mouse_event(2, 0, 0, 0, 0); [T]::mouse_event(4, 0, 0, 0, 0); Start-Sleep 1
    Digita { Start-Sleep -Milliseconds 60 }; [T]::Tecla(0x0F, $false); Start-Sleep 1 # Tab, para o de senha
    Digita { Start-Sleep -Milliseconds 60 }; Start-Sleep 1
    $p.Refresh(); $titulo = $p.MainWindowTitle -replace '^Teclas '
    $i = 0
    foreach ($c in 'comum', 'senha') {
        $veio = ($titulo -split '\|')[$i++]
        if ($veio -eq $certo) { "ok    acento em campo $c" } else { $falhou = $true; "FALHA acento em campo ${c}: $veio" }
    }
    Fecha
    $p = Abre 'janela.html'; Start-Sleep 12; $p.Refresh(); $null = [T]::GetWindowRect($p.MainWindowHandle, $r)
    $x = [int](($r[0] + $r[2]) / 2); $y = [int](($r[1] + $r[3]) / 2); $ponto = [Drawing.Bitmap]::new(1, 1); $tela = [Drawing.Graphics]::FromImage($ponto)
    function Cor { $tela.CopyFromScreen($x, $y, 0, 0, $ponto.Size); $ponto.GetPixel(0, 0).Name }
    $antes = Cor; $null = [T]::SetCursorPos($x, $y); [T]::mouse_event(2, 0, 0, 0, 0); [T]::mouse_event(4, 0, 0, 0, 0); Start-Sleep 10
    $p.Refresh(); $cor = Cor
    if ($cor -eq 'ff00ff00') { 'ok    a janela principal desenha depois que a outra fecha' } else { $falhou = $true; "FALHA janela principal: $antes antes, $cor depois, título $($p.MainWindowTitle)" }
    Fecha
}
$null = Abre 'viva.html'; Start-Sleep 75
"USO à vista: $(Ram), $(Cpu)% de um núcleo"
$form = [Windows.Forms.Form]@{ TopMost = $true; WindowState = 'Maximized'; FormBorderStyle = 'None' }; $form.Show(); Espera 3 $form
"USO coberta: $(Cpu $form)% de um núcleo"
$form.Close(); Start-Sleep 2
"USO à vista de novo: $(Cpu)% de um núcleo, $(Ram)"
Fecha
if ($falhou) { exit 1 }
