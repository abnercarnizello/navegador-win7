#Requires -Version 7
<#
Abre um endereço pela barra, como no uso real, espera, mede a memória do motor e fotografa a tela.
Uso, na raiz do ramo main: medir.ps1 <Navegador.exe> <pasta do motor> <foto.png> <endereço> [segundos]. Se houver a variável AJUSTES, ela vira o motor-rust.ini.
#>
param([Parameter(Mandatory)][string]$Exe, [Parameter(Mandatory)][string]$Motor, [Parameter(Mandatory)][string]$Foto, [Parameter(Mandatory)][string]$Endereco, [int]$Segundos = 50)
$ErrorActionPreference = 'Stop'
. ferramentas/motores.ps1
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$base = Join-Path $env:RUNNER_TEMP "medir-$([guid]::NewGuid().ToString('N').Substring(0, 8))"
$null = New-Item -ItemType Directory "$base/perfil", "$base/laudos"
Copy-Item $Exe "$base/Navegador.exe"
$null = New-Item -ItemType Junction "$base/motor" -Target (Resolve-Path $Motor).Path
"[destino]`nnome = Destino`nendereco = $Endereco" | Set-Content "$base/navegador.ini" -Encoding utf8NoBOM
if ($env:AJUSTES) { $env:AJUSTES -replace ';', "`n" | Set-Content "$base/perfil/motor-rust.ini" }
$p = Start-Process "$base/Navegador.exe" -PassThru
try {
    Start-Sleep $Segundos
    # O Windows pode informar o caminho pela junção ou pelo destino dela.
    $raiz = "$base\motor\", ((Resolve-Path $Motor).Path.TrimEnd('\') + '\') | Where-Object { Get-ProcessosDe $_ } | Select-Object -First 1
    $m = Get-Amostra $raiz
    $partes = ($m.detalhe | Group-Object { $_.tipo } | ForEach-Object { "$($_.Count)x $($_.Name) $([math]::Round(($_.Group | ForEach-Object { $_.ws_privado_mb } | Measure-Object -Sum).Sum))" }) -join ', '
    "MEDIDA $(Split-Path $Motor -Leaf) ${Endereco}: $($m.processos) processo(s), $($m.privada_mb) MB privados, $($m.ws_privado_mb) MB na RAM ($partes) $env:AJUSTES"
    if ($env:MOTOR_MEMORIA) {
        & "$PSScriptRoot/mapa.ps1" @(Get-ProcessosDe $raiz | ForEach-Object { [int]$_.ProcessId })
        if (Test-Path $env:MOTOR_MEMORIA) { Get-Content $env:MOTOR_MEMORIA | ForEach-Object { "RELATO $_" }; Remove-Item $env:MOTOR_MEMORIA }
    }
    $t = [Windows.Forms.SystemInformation]::VirtualScreen
    $b = [Drawing.Bitmap]::new($t.Width, $t.Height)
    [Drawing.Graphics]::FromImage($b).CopyFromScreen($t.Location, [Drawing.Point]::Empty, $t.Size)
    $b.Save((Join-Path $PWD $Foto))
} finally {
    if (Test-Path "$base/perfil/motor-rust.txt") { Get-Content "$base/perfil/motor-rust.txt" | Select-Object -Last 40 }
    if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force }
    if ($raiz) { Stop-Motor $raiz }
}
