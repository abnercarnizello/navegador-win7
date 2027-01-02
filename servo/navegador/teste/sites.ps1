#Requires -Version 7
<#
Abre sites comuns, um por aba, e diz quanta RAM o navegador usa. Deixa um print de cada um.
Uso: sites.ps1 <programa> <nome> [-Args ...] [-Espera s] [-SemPrint] [-So nome, ...] [-Console]
#>
param([Parameter(Mandatory)][string]$Programa, [Parameter(Mandatory)][string]$Nome, [string[]]$Com = @(), [int]$Espera = 20, [switch]$SemPrint, [string[]]$So = @(), [switch]$Console)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$sites = [ordered]@{
  wikipedia = 'https://pt.wikipedia.org/wiki/Brasil'; g1 = 'https://g1.globo.com/'; uol = 'https://www.uol.com.br/'; youtube = 'https://www.youtube.com/'
  busca = 'https://duckduckgo.com/?q=eletrofisiologia'; google = 'https://www.google.com/search?q=eletrofisiologia&hl=pt-BR'; gmail = 'https://accounts.google.com/'; outlook = 'https://login.live.com/'
  whatsapp = 'https://web.whatsapp.com/'; pubmed = 'https://pubmed.ncbi.nlm.nih.gov/?term=atrial+fibrillation'; govbr = 'https://www.gov.br/pt-br'; mercado = 'https://www.mercadolivre.com.br/'
  github = 'https://github.com/servo/servo'; amigo = 'https://amigoapp.com.br/'
}
$exe = (Resolve-Path $Programa).Path; $pasta = Split-Path $exe
function Ram {
  $ids = @(Get-Process | Where-Object { $_.Path -and $_.Path.StartsWith($pasta) } | ForEach-Object Id)
  $ws = @(Get-CimInstance Win32_PerfRawData_PerfProc_Process -Property IDProcess, WorkingSetPrivate | Where-Object { $_.IDProcess -in $ids } | ForEach-Object { $_.WorkingSetPrivate / 1MB })
  "{0} MB em {1} processos" -f [math]::Round(($ws | Measure-Object -Sum).Sum), $ws.Count
}
$tela = [Windows.Forms.Screen]::PrimaryScreen.Bounds
$n = 0
foreach ($s in $sites.Keys) {
  if ($So -and $s -notin $So) { continue }
  Start-Process $exe -ArgumentList ($Com + $sites[$s])
  Start-Sleep $Espera; $n++
  if ($Console) { foreach ($t in '{F12}', '{F5}') { [Windows.Forms.SendKeys]::SendWait($t); Start-Sleep 3 }; Start-Sleep $Espera }
  "SITES $Nome $n abas, $s aberto: $(Ram)"
  if (-not $SemPrint) {
    $b = [Drawing.Bitmap]::new($tela.Width, $tela.Height); $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen(0, 0, 0, 0, $b.Size); $b.Save("$PWD/$Nome-$s.png"); $g.Dispose(); $b.Dispose()
  }
}
Start-Sleep 60
"SITES $Nome parado, $n abas: $(Ram)"
Get-Process | Where-Object { $_.Path -and $_.Path.StartsWith($pasta) } | Stop-Process -Force
