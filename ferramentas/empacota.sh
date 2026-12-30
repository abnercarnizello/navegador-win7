#!/bin/sh
# Monta baixar/Navegador-win7-<versão>.zip: programa, configuração e LEIA-ME, sem o motor.
# Quem roda é o CI; em casa precisa de binutils 2.45 ou mais novo (a conferência barra o antigo).
set -eu
cd "$(dirname "$0")/.."
alvo=i686-win7-windows-gnu
versao=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
RUSTFLAGS="-C target-feature=+crt-static --remap-path-prefix=$PWD=. --remap-path-prefix=$HOME=~" \
  cargo build --release --locked --target $alvo -Zbuild-std=std,panic_abort
python3 ferramentas/confere_win7.py target/$alvo/release/navegador.exe
t=$(mktemp -d); n=$t/Navegador
mkdir -p "$n/motor" "$n/laudos" baixar
cp target/$alvo/release/navegador.exe "$n/Navegador.exe"
cp navegador.ini pacote/LEIA-ME.txt LICENSE "$n/"
printf 'Extraia aqui o Supermium de 32 bits (passo 3 do LEIA-ME).\r\n' > "$n/motor/ponha-o-motor-aqui.txt"
printf 'Ponha aqui os geradores de laudo (.html). Cada um vira um botão.\r\n' > "$n/laudos/ponha-os-geradores-aqui.txt"
rm -f baixar/*.zip
(cd "$t" && zip -qrX - Navegador) > "baixar/Navegador-win7-$versao.zip"
rm -rf "$t"
(cd baixar && sha256sum *.zip | tee SHA256SUMS.txt)
