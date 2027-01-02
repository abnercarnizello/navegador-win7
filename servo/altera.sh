#!/bin/bash
# Traz a base do motor (o Servo 0.9.0 do Sanderling, já sem C nem C++), no commit fixo abaixo, e aplica alteracoes/*.patch. Rodar antes do cargo.
set -euo pipefail
cd "$(dirname "$0")"
COMMIT=ec34efeeb6f1f73e58e14a9e04446cfe224be10f
rm -rf motor/base; git init -q motor/base
git -C motor/base fetch -q --depth 1 "${BASE:-https://github.com/sanderlingbrowser/sanderling}" "$COMMIT"
git -C motor/base checkout -q FETCH_HEAD
shopt -s nullglob; for p in alteracoes/*.patch; do git -C motor/base apply "$PWD/$p"; done
# Do navegador completo: o Flash, o calendário e a Cache API são os mesmos do motor, e o ícone é o nosso.
cp motor/src/{uso.rs,flash.rs,flash.js,campos.js,caches.js} motor/base/src/; cp ../recursos/navegador.ico motor/base/packaging/
