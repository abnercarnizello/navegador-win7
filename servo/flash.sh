#!/bin/bash
# Compila o Ruffle (emulador de Flash em Rust, MIT ou Apache-2.0) com as mudanças de ruffle/*.patch: o AMF3 do NetConnection, que as telas em
# Flex usam para falar com o servidor, e os objetos externalizáveis do Flex. Precisa de Rust, Node 24, Java e curl. Uso: flash.sh <obra> <saída>
set -euo pipefail
aqui=$(cd "$(dirname "$0")" && pwd); mkdir -p "$1" "$2"; obra=$(cd "$1" && pwd); saida=$(cd "$2" && pwd)
RUFFLE=ef443776ce7bb798cfb94a3486b79fd20fb3e27f LSO=11a0836a52c4aacbca96d8299bffd12f9715eec2
traz() { # pasta, endereço, commit, alteração
  git init -q "$obra/$1"; git -C "$obra/$1" fetch -q --depth 1 "https://github.com/ruffle-rs/$2" "$3"
  git -C "$obra/$1" checkout -qf FETCH_HEAD; git -C "$obra/$1" apply "$aqui/ruffle/$4"
}
traz lso rust-flash-lso $LSO flash-lso.patch; traz ruffle ruffle $RUFFLE ruffle.patch
cd "$obra/ruffle"
printf '\n[patch."https://github.com/ruffle-rs/rust-flash-lso"]\nflash-lso = { path = "../lso/flash-lso" }\n' >> Cargo.toml
sed -i '\#^source = "git+https://github.com/ruffle-rs/rust-flash-lso#d' Cargo.lock
(cd tests && cargo test --release --locked -p tests --test tests -- avm2/amf)
rustup target add wasm32-unknown-unknown
cargo install --locked wasm-bindgen-cli --version "$(grep -A1 '^name = "wasm-bindgen"$' Cargo.lock | sed -n 's/version = "\(.*\)"/\1/p')"
cd web; npm ci --ignore-scripts
# Menos memória na página: os nomes das funções só servem para depurar, e o código ligado de uma vez sai menor.
sed -i 's/\["--omit-default-module-path"\]/["--omit-default-module-path", "--remove-name-section", "--remove-producers-section"]/' packages/core/tools/build_wasm.ts
export CARGO_PROFILE_WEB_WASM_EXTENSIONS_LTO=fat CARGO_PROFILE_WEB_WASM_EXTENSIONS_CODEGEN_UNITS=1
npm run build --workspace=ruffle-core; npm run build --workspace=ruffle-selfhosted
cp packages/selfhosted/dist/{ruffle.js,*.wasm,LICENSE_*} "$saida/"
# A tela de teste, com as mesmas mensagens do Flex; o servidor dela está em ruffle/teste.
cd "$aqui/ruffle/teste/as"; imp=$(find "$obra/ruffle/target" -name playerglobal_import.abc | head -1); mkdir -p "$obra/teste"; cp ./*.as "$obra/teste/"; cd "$obra/teste"
java -jar "$obra/ruffle/tools/asc/asc.jar" -AS3 -strict -import "$imp" $(for f in *.as; do [ "$f" = Main.as ] || echo -in "$f"; done) -swf Main,550,400,24 Main.as
