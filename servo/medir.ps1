#Requires -Version 7
<#
Abre endereços num motor com os argumentos que a barra usa, espera, mede a memória e fotografa a tela.
Uso, na raiz do ramo main: medir.ps1 <pasta do motor> <foto.png> <endereço>...
#>
param([Parameter(Mandatory)][string]$Pasta, [Parameter(Mandatory)][string]$Foto, [Parameter(Mandatory, ValueFromRemainingArguments)][string[]]$Enderecos)
$ErrorActionPreference = 'Stop'
. ferramentas/motores.ps1
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$dir = (Resolve-Path $Pasta).Path.TrimEnd('\') + '\'
$perfil = Join-Path $env:RUNNER_TEMP "perfil-$([guid]::NewGuid().ToString('N').Substring(0, 8))"
$flags = @(Get-Content motores/supermium.txt | Where-Object { $_ -match '^--' })
try {
    foreach ($u in $Enderecos) { Start-Process "${dir}chrome.exe" -ArgumentList (@("--user-data-dir=`"$perfil`"") + $flags + "--app=$u"); Start-Sleep 8 }
    Start-Sleep 35
    $m = Get-Amostra $dir
    "MEDIDA $(Split-Path $Pasta -Leaf) $($Enderecos -join ' '): $($m.processos) processo(s), $($m.privada_mb) MB privados, $($m.ws_privado_mb) MB na RAM"
    $t = [Windows.Forms.SystemInformation]::VirtualScreen
    $b = [Drawing.Bitmap]::new($t.Width, $t.Height)
    [Drawing.Graphics]::FromImage($b).CopyFromScreen($t.Location, [Drawing.Point]::Empty, $t.Size)
    $b.Save((Join-Path $PWD $Foto))
} finally {
    if (Test-Path "$perfil/motor-rust.txt") { Get-Content "$perfil/motor-rust.txt" | Select-Object -Last 40 }
    Stop-Motor $dir
}
