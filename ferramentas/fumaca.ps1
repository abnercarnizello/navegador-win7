#Requires -Version 7
<#
Teste de ponta a ponta num Windows com área de trabalho: monta a pasta como na instalação, abre o navegador,
clica na barra, copia o laudo pelos dois caminhos, cola num RichEdit e confere o formato, e fecha tudo.
Uso: fumaca.ps1 <navegador.exe> <pasta do motor extraído> [-Saida pasta]
#>
param([Parameter(Mandatory)][string]$Exe, [Parameter(Mandatory)][string]$Motor, [string]$Saida = 'fumaca')
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
. (Join-Path $PSScriptRoot 'motores.ps1')
Add-Type @'
using System; using System.Runtime.InteropServices; using System.Text; using System.Collections.Generic;
public static class W {
  public struct R { public int L, T, Ri, B; }
  delegate bool V(IntPtr h, IntPtr p);
  [DllImport("user32", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string t);
  [DllImport("user32")] public static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32")] public static extern bool SystemParametersInfoW(uint a, uint b, ref R r, uint c);
  [DllImport("user32")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32")] public static extern void mouse_event(uint f, uint x, uint y, uint d, UIntPtr e);
  [DllImport("user32")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32")] static extern bool EnumWindows(V v, IntPtr p);
  [DllImport("user32")] static extern bool IsWindowVisible(IntPtr h);
  public static string Titulo(IntPtr h) { var s = new StringBuilder(512); GetWindowTextW(h, s, 512); return s.ToString(); }
  public static List<string> Janelas() {
    var l = new List<string>();
    EnumWindows((h, p) => { var c = new StringBuilder(64); GetClassNameW(h, c, 64); string n = c.ToString();
      if (IsWindowVisible(h) && (n == "Chrome_WidgetWin_1" || n == "MozillaWindowClass") && Titulo(h) != "") l.Add(Titulo(h));
      return true; }, IntPtr.Zero);
    return l;
  }
  public static void Clique(int x, int y) { SetCursorPos(x, y); System.Threading.Thread.Sleep(150); mouse_event(2, 0, 0, 0, UIntPtr.Zero); mouse_event(4, 0, 0, 0, UIntPtr.Zero); }
}
'@

$null = New-Item -ItemType Directory -Force $Saida
$Saida = (Resolve-Path $Saida).Path
$falhas = [Collections.Generic.List[string]]::new()
$passos = [Collections.Generic.List[string]]::new()
function Conferir([string]$nome, [bool]$ok, [string]$detalhe = '') {
    $l = "$($ok ? 'ok   ' : 'FALHA') $nome $detalhe"; Write-Host $l; $passos.Add($l); if (-not $ok) { $falhas.Add($nome) }
}
function Esperar([scriptblock]$c, [int]$s) {
    $r = [Diagnostics.Stopwatch]::StartNew()
    while ($r.Elapsed.TotalSeconds -lt $s) { if (& $c) { return $true }; Start-Sleep -Milliseconds 200 }
    $false
}
function Foto([string]$nome) {
    $t = [Windows.Forms.SystemInformation]::VirtualScreen
    $b = [Drawing.Bitmap]::new($t.Width, $t.Height)
    $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen($t.Location, [Drawing.Point]::Empty, $t.Size); $g.Dispose()
    $b.Save((Join-Path $Saida "$nome.png")); $b.Dispose()
}
# A área de transferência exige thread STA.
function Em-STA([scriptblock]$b) {
    $rs = [runspacefactory]::CreateRunspace(); $rs.ApartmentState = 'STA'; $rs.Open()
    $p = [powershell]::Create(); $p.Runspace = $rs; $null = $p.AddScript("Add-Type -AssemblyName System.Windows.Forms, System.Drawing;" + $b)
    try { $p.Invoke(); if ($p.HadErrors) { Write-Host ($p.Streams.Error -join "`n") } } finally { $p.Dispose(); $rs.Dispose() }
}
$lerArea = {
    $d = [Windows.Forms.Clipboard]::GetDataObject()
    $c = [Windows.Forms.RichTextBox]::new()
    $rtf = $d.GetData('Rich Text Format')
    if ($rtf) { $c.Rtf = "$rtf" }
    $c.Select(0, 5)
    [pscustomobject]@{ Formatos = $d.GetFormats($false) -join ', '; TemHtml = $d.GetDataPresent('HTML Format', $false)
        TemRtf = [bool]$rtf; Texto = "$($d.GetData('UnicodeText'))"; TextoRtf = $c.Text
        Alinhamento = "$($c.SelectionAlignment)"; Negrito = [bool]($c.SelectionFont -and $c.SelectionFont.Bold); Rtf = "$rtf" }
}

$base = Join-Path ([IO.Path]::GetTempPath()) "nav teste ção $PID"   # espaço e acento de propósito
$null = New-Item -ItemType Directory (Join-Path $base 'laudos')
Copy-Item $Exe (Join-Path $base 'Navegador.exe')
$null = New-Item -ItemType Junction (Join-Path $base 'motor') -Target (Resolve-Path $Motor).Path
Copy-Item (Join-Path $PSScriptRoot '../testes/Gerador_teste.html') (Join-Path $base 'laudos')
"[destino]`nnome = Agenda`nendereco = http://127.0.0.1:8766/agenda.html" | Set-Content (Join-Path $base 'navegador.ini') -Encoding utf8NoBOM
$servidor = Start-Process python -PassThru -WindowStyle Hidden -ArgumentList @('-m', 'http.server', 8766, '--bind', '127.0.0.1',
    '--directory', "`"$((Resolve-Path (Join-Path $PSScriptRoot '../bench')).Path)`"")
$relogio = [Diagnostics.Stopwatch]::StartNew()
$p = Start-Process (Join-Path $base 'Navegador.exe') -PassThru
try {
    Conferir 'a barra abre' (Esperar { [W]::FindWindowW('NavegadorWin7Barra', [NullString]::Value) -ne [IntPtr]::Zero } 15) "$([math]::Round($relogio.Elapsed.TotalSeconds, 1)) s"
    if ($p.HasExited) {
        $cdb = "${env:ProgramFiles(x86)}\Windows Kits\10\Debuggers\x86\cdb.exe"
        if (Test-Path $cdb) {   # repete sob o depurador e mostra onde caiu
            & $cdb -g -G -c '.lastevent;r;dd @esp-40 L40;dd fs:[2c] L1;dd poi(fs:[2c]) L8;lm;!teb;u @eip-20 L14;.kill;q' (Join-Path $base 'Navegador.exe') | Select-Object -Last 120 | Out-Host
        }
        throw "o navegador saiu com o código 0x$('{0:X8}' -f $p.ExitCode)"
    }
    $barra = [W]::FindWindowW('NavegadorWin7Barra', [NullString]::Value)
    $rb = [W+R]::new(); $null = [W]::GetWindowRect($barra, [ref]$rb)
    Conferir 'a agenda abre sozinha' (Esperar { [W]::Janelas() -match 'Agenda pronta' } 45) "$([math]::Round($relogio.Elapsed.TotalSeconds, 1)) s; janelas: $([W]::Janelas() -join ' | ')"
    Start-Sleep 2; Foto '1-agenda'
    $area = [W+R]::new(); $null = [W]::SystemParametersInfoW(0x30, 0, [ref]$area, 0)
    Conferir 'a barra reserva o topo' ($rb.T -eq 0 -and $rb.B -gt 0 -and $area.T -eq $rb.B) "barra $($rb.T)-$($rb.B), área útil a partir de $($area.T)"
    $rj = [W+R]::new(); $null = [W]::GetWindowRect([W]::GetForegroundWindow(), [ref]$rj)
    Conferir 'a janela do motor fica abaixo da barra' ($rj.T -ge $rb.B - 12) "topo em $($rj.T)"
    # Um pixel do traço de destaque sob o primeiro botão: a barra sabe qual janela está ativa.
    $px = [Drawing.Bitmap]::new(1, 1); [Drawing.Graphics]::FromImage($px).CopyFromScreen($rb.L + 12, $rb.B - 2, 0, 0, $px.Size)
    Conferir 'a barra marca o destino ativo' ($px.GetPixel(0, 0).R -lt 80 -and $px.GetPixel(0, 0).B -gt 80) "$($px.GetPixel(0, 0))"

    # Segundo botão: o primeiro destino ocupa o começo da barra; varre até a janela do laudo aparecer.
    $abriu = $false
    foreach ($x in 130, 170, 210, 100) {
        [W]::Clique($rb.L + $x, [int](($rb.T + $rb.B) / 2)); 
        if (Esperar { [W]::Janelas() -match 'Laudo sint' } 12) { $abriu = $true; break }
    }
    Conferir 'o botão do laudo abre o gerador' $abriu "janelas: $([W]::Janelas() -join ' | ')"
    $null = Esperar { [W]::Titulo([W]::GetForegroundWindow()) -match 'Laudo sint' } 5
    Start-Sleep 2; Foto '2-laudo'

    Em-STA { [Windows.Forms.Clipboard]::Clear() }
    # Clique de verdade nos botões da página: o Firefox não aceita atalho de teclado como gesto para copiar.
    $botaoY = $area.T + 50
    [W]::Clique(90, $botaoY)
    $null = Esperar { [W]::Janelas() -match 'Copiado' } 8
    Start-Sleep 2
    $a = Em-STA $lerArea
    Write-Host "título: $([W]::Janelas() -join ' | '); formatos: $($a.Formatos)"
    Conferir 'copiar laudo mantém o HTML' $a.TemHtml
    Conferir 'copiar laudo ganha RTF' $a.TemRtf
    Conferir 'colado no RichEdit: título centralizado e em negrito' ($a.Alinhamento -eq 'Center' -and $a.Negrito) "$($a.Alinhamento), negrito $($a.Negrito)"
    Conferir 'colado no RichEdit: texto com acentos' ($a.TextoRtf -match 'TÍTULO DE TESTE' -and $a.TextoRtf -match 'acentuação, 0,56') ($a.TextoRtf -replace '\s+', ' ')
    Conferir 'texto simples preservado' ($a.Texto -match 'CONCLUSÃO')
    Foto '3-copiado'

    [W]::Clique(300, $botaoY)
    $null = Esperar { (Em-STA $lerArea).TextoRtf -match 'MICROMED' } 12
    $b = Em-STA $lerArea
    Conferir 'botão Micromed: laudo na área, formatado' ($b.TextoRtf -match 'TÍTULO MICROMED' -and $b.Alinhamento -eq 'Center' -and $b.Negrito) ($b.TextoRtf -replace '\s+', ' ')
    Start-Sleep 2; Foto '4-micromed'
    $baixados = Join-Path $env:USERPROFILE 'Downloads'
    Conferir 'botão Micromed: arquivo apagado' (Esperar { -not (Get-ChildItem $baixados -Filter 'LaudoMicromed_*' -ErrorAction SilentlyContinue) } 15)

    # O Windows pode informar o caminho pela junção ou pelo destino dela.
    $raiz = @((Join-Path $base 'motor'), (Resolve-Path $Motor).Path) | ForEach-Object { $_.TrimEnd('\') + '\' } |
        Where-Object { Get-ProcessosDe $_ } | Select-Object -First 1
    $m = Get-Amostra $raiz
    $passos.Add("medida  motor com as duas janelas: $($m.processos) processos, $($m.privada_mb) MB privados, $($m.ws_privado_mb) MB de WS privado")
    $m.detalhe | Group-Object { $_.tipo } | ForEach-Object {
        $passos.Add("medida    $($_.Count)x $($_.Name): $([math]::Round(($_.Group | ForEach-Object { $_.ws_privado_mb } | Measure-Object -Sum).Sum)) MB") }
    $passos | Where-Object { $_ -like 'medida*' } | Write-Host
    # Serviço à escuta na rede (como a busca de TVs, na 5353) faz o Firewall do Windows perguntar na primeira vez.
    # As portas altas são só a volta das consultas de nome e de página.
    $pids = @(Get-ProcessosDe $raiz | ForEach-Object { $_.ProcessId })
    $portas = @(Get-NetUDPEndpoint -ErrorAction SilentlyContinue | Where-Object { $_.OwningProcess -in $pids -and $_.LocalPort -lt 49152 -and $_.LocalAddress -notin '127.0.0.1', '::1' } |
        ForEach-Object { "$($_.LocalAddress):$($_.LocalPort)" })
    Conferir 'o motor não abre porta para a rede' (-not $portas) ($portas -join ', ')
    $casca = Get-Process -Id $p.Id
    Conferir 'a barra gasta pouco' ($casca.PrivateMemorySize64 -lt 25MB) "$([math]::Round($casca.PrivateMemorySize64 / 1MB, 1)) MB privados"

    [W]::Clique($rb.Ri - 40, [int](($rb.T + $rb.B) / 2))
    Conferir 'Sair fecha tudo' (Esperar { $p.HasExited -and -not ([W]::Janelas() -match 'Agenda|Copiado|Laudo|Baixado') } 30) "janelas: $([W]::Janelas() -join ' | ')"
    Start-Sleep 1
    $null = [W]::SystemParametersInfoW(0x30, 0, [ref]$area, 0)
    Conferir 'o topo é devolvido' ($area.T -eq 0) "área útil a partir de $($area.T)"
    Conferir 'o cache saiu' (-not (Test-Path (Join-Path $base 'perfil/Default/Cache')) -and -not (Test-Path (Join-Path $base 'perfil/cache2')))
} finally {
    Foto '5-fim'
    if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force }
    Stop-Process -Id $servidor.Id -Force -ErrorAction SilentlyContinue
    if ($env:GITHUB_STEP_SUMMARY) { @('## Ponta a ponta', '', '```') + $passos + '```' | Add-Content $env:GITHUB_STEP_SUMMARY -Encoding utf8NoBOM }
}
if ($falhas.Count) { Write-Host "Falhas: $($falhas -join '; ')"; exit 1 }
