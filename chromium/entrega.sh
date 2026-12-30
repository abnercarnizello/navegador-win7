#!/usr/bin/env bash
# Espera colab.sh empacotar e deixa no Drive o zip que troca o motor num PC que já tem o Navegador, e as partes de 8 MB.
set -euo pipefail
M=${MOTOR_BASE:-/content/m}; D=${1:-/content/drive/MyDrive/navegador-motor}; aqui=$(cd "$(dirname "$0")/.." && pwd)
while [ ! -e "$M/motor-win64.zip.sha256" ]; do sleep 2; done
# colab_fim.py só desmonta o Drive quando não vê mais um processo com este nome.
(exec -a 'bash /content/nav/chromium/colab.sh entrega' sleep 900) & segura=$!
trap 'kill $segura' EXIT
T=$(mktemp -d)
unzip -q "$M/motor-win64.zip" -d "$T"
mv "$T/motor64" "$T/motor64-novo"
cp "$aqui/pacote/TROCAR-MOTOR.bat" "$T/"
(cd "$T" && python3 -c "import shutil; shutil.make_archive('$M/Motor-novo-win7', 'zip', '.')")
cp "$M/Motor-novo-win7.zip" "$D/"
split -b 8000000 "$M/motor-win64.zip" "$D/parte-"
echo "entrega ok: $(du -m "$M/Motor-novo-win7.zip" | cut -f1) MB"
