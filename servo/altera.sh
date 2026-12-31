#!/bin/bash
# Baixa do crates.io as bibliotecas alteradas, confere e aplica alteracoes/*.patch em motor/alterado/. Rodar antes do cargo.
set -euo pipefail
cd "$(dirname "$0")"
rm -rf motor/alterado; mkdir -p motor/alterado
while read -r soma nome versao; do
  a=$(mktemp)
  curl -fsSL --retry 3 -o "$a" "https://static.crates.io/crates/$nome/$nome-$versao.crate"
  echo "$soma  $a" | sha256sum -c --quiet
  tar -xzf "$a" -C motor/alterado; mv "motor/alterado/$nome-$versao" "motor/alterado/$nome"
  patch -s -p1 -d "motor/alterado/$nome" < "alteracoes/$nome.patch"
  rm -f "$a"
done < alteracoes/SOMAS
