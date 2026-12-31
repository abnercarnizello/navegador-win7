#Requires -Version 7
# Diz por que um motor não abre: código de saída, registro, eventos do Windows e a pilha no depurador.
param([Parameter(Mandatory)][string]$Pasta)
$ErrorActionPreference = 'Continue'
$dir = (Resolve-Path $Pasta).Path.TrimEnd('\')
$f = @(Get-Content (Join-Path (Split-Path $PSScriptRoot) 'motores/supermium.txt') | Where-Object { $_ -match '^--' })
$t = [IO.Path]::GetTempPath()
$cdb = "${env:ProgramFiles(x86)}\Windows Kits\10\Debuggers\x64\cdb.exe"
"cdb: $(Test-Path $cdb)"
$n = 0
foreach ($caso in @{ Nome = 'barra'; Args = $f }, @{ Nome = 'sem ajuste'; Args = @('--no-first-run') }, @{ Nome = 'versao'; Args = @('--headless=new', '--dump-dom', 'about:blank') }) {
    $n++; $p = "$t\diag$n"; $antes = Get-Date
    "=== $($caso.Nome)"
    $x = Start-Process "$dir\chrome.exe" -PassThru -RedirectStandardError "$t\e$n.txt" -RedirectStandardOutput "$t\o$n.txt" -ArgumentList (@("--user-data-dir=$p", '--enable-logging=stderr', '--v=0') + $caso.Args + 'about:blank')
    $null = $x.Handle
    if ($x.WaitForExit(15000)) { "saiu com 0x{0:X8}" -f $x.ExitCode } else { "vivo depois de 15 s: $((Get-Process chrome -ErrorAction SilentlyContinue).Count) processos"; Get-Process chrome -ErrorAction SilentlyContinue | Stop-Process -Force }
    Get-Content "$t\e$n.txt", "$t\o$n.txt" -ErrorAction SilentlyContinue | Select-Object -First 25 | ForEach-Object { "  LOG $_" }
    Get-ChildItem $p -ErrorAction SilentlyContinue | ForEach-Object { "  PERFIL $($_.Name)" } | Select-Object -First 12
    Get-WinEvent -FilterHashtable @{ LogName = 'Application'; StartTime = $antes } -ErrorAction SilentlyContinue |
        Where-Object ProviderName -Match 'Application Error|Windows Error|SideBySide|chrome' | ForEach-Object { "  EVENTO $($_.Message -replace '\s+', ' ')" }
}
"=== depurador"
& $cdb -c 'sxe -c "" epr;g;.lastevent;.exr -1;r;u rip-10 L8;kn 40;lm m chrome*;g;.lastevent;kn 20;q' "$dir\chrome.exe" "--user-data-dir=$t\diag9" '--no-first-run' 'about:blank' 2>&1 | Select-Object -Last 130 | ForEach-Object { "  CDB $_" }
exit 0
