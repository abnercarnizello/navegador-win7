#!/bin/bash
# Junta o motor e as DLLs que ele leva ao lado. Uso, no Git Bash do Windows: empacota.sh <pasta target/release> <saída>
set -euo pipefail
rel=$1 saida=$2; mkdir -p "$saida"
cp "$rel/motor-rust.exe" "$saida/"
for d in libEGL libGLESv2; do cp "$(find "$rel/build" -name $d.dll | head -1)" "$saida/"; done
kits="/c/Program Files (x86)/Windows Kits/10/Redist"
# O 7 sem atualizações não tem a UCRT nem o compilador de sombreadores: vão as cópias redistribuíveis da Microsoft.
cp "$kits/D3D/x64/d3dcompiler_47.dll" "$saida/"
cp "$(ls -d "$kits"/10.*/ucrt/DLLs/x64 | sort -V | tail -1)"/*.dll "$saida/"
vc=$(ls -d /c/Program\ Files*/Microsoft\ Visual\ Studio/2022/*/VC/Redist/MSVC/14.*/x64/Microsoft.VC143.CRT | sort -V | tail -1)
cp "$vc"/{msvcp140,vcruntime140,vcruntime140_1}.dll "$saida/"
ls -l "$saida" | awk '{s+=$5} END {print s/1048576 " MB"}'
