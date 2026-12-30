#!/bin/sh
# Monta baixar/Navegador-win7-<versão>.zip com os dois programas, configuração, reservas e LEIA-ME, sem o motor.
# Uso: empacota.sh <exe do MinGW> <exe da Microsoft>. Quem roda é o CI.
set -eu
gnu=$(realpath "$1"); msvc=$(realpath "$2")
cd "$(dirname "$0")/.."
versao=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
python3 ferramentas/confere_win7.py "$gnu"
python3 ferramentas/confere_win7.py "$msvc"
t=$(mktemp -d); n=$t/Navegador
mkdir -p "$n/motor64" "$n/motor" "$n/laudos" baixar
cp "$gnu" "$n/Navegador.exe"
cp "$msvc" "$n/Navegador2.exe"
cp navegador.ini pacote/LEIA-ME.txt LICENSE "$n/"
flags=$(grep '^--' motores/supermium.txt | tr -d '\r' | tr '\n' ' ' | sed 's/ $//')
for b in ABRIR-SEM-BARRA.bat SE-NAO-ABRIR.bat MEDIR-MEMORIA.bat medir-memoria.ps1; do
  sed "s|@FLAGS@|$flags|; s|@VERSAO@|$versao|; s|\r*\$|\r|" "pacote/$b" > "$n/$b"
done
printf 'Extraia aqui o Supermium de 64 bits (passo 3 do LEIA-ME).\r\n' > "$n/motor64/ponha-o-motor-de-64-bits-aqui.txt"
printf 'Só para Windows de 32 bits: extraia aqui o Supermium de 32 bits.\r\n' > "$n/motor/so-para-windows-de-32-bits.txt"
printf 'Ponha aqui os geradores de laudo (.html). Cada um vira um botão.\r\n' > "$n/laudos/ponha-os-geradores-aqui.txt"
rm -f baixar/*.zip
(cd "$t" && zip -qrX - Navegador) > "baixar/Navegador-win7-$versao.zip"
rm -rf "$t"
(cd baixar && sha256sum *.zip | tee SHA256SUMS.txt)
