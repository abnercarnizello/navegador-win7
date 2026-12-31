#!/bin/bash
# Junta o motor e o Ruffle. Uso: empacota.sh <pasta target/release> <saída>
set -euo pipefail
mkdir -p "$2"; cp "$1/chrome.exe" "$2/"
bash "$(dirname "$0")/flash.sh" "$2"
du -sm "$2"
