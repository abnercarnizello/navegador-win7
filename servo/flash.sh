#!/bin/bash
# Baixa o Ruffle (emulador de Flash em Rust, MIT ou Apache-2.0) do npm, confere e põe em <saída>/flash. Uso: flash.sh <pasta do programa>
set -euo pipefail
V=0.8.0 SOMA=ccdde2d471634ab1f4561754973d1ce45776695a98cf8a604385259a6789fc6742708760225e2e58e74fc06f8ba14ff826eb8d0273de723b682db8224934420b
t=$(mktemp -d); curl -fsSL --retry 3 -o "$t/r.tgz" "https://registry.npmjs.org/@ruffle-rs/ruffle/-/ruffle-$V.tgz"
echo "$SOMA *$t/r.tgz" | sha512sum -c --quiet
tar -xzf "$t/r.tgz" -C "$t"
mkdir -p "$1/flash"; cp "$t"/package/{ruffle.js,*.wasm,LICENSE_*} "$1/flash/"; rm -rf "$t"
