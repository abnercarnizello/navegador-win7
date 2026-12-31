#!/usr/bin/env bash
# Compila o motor num Linux com root e muitos núcleos (Google Colab). Uso: XWIN_ACCEPT_LICENSE=true bash chromium/colab.sh
# Cada etapa pronta deixa um marco; rodar de novo continua da que falhou.
set -euo pipefail
export MOTOR_BASE=${MOTOR_BASE:-/content/m} PYTHONUTF8=1 DEBIAN_FRONTEND=noninteractive
aqui=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$MOTOR_BASE/marcos"
etapa() {
  local nome=$1; shift
  [ -e "$MOTOR_BASE/marcos/$nome" ] && return
  echo "=== $nome $(date -u +%H:%M:%S)"
  "$@"
  touch "$MOTOR_BASE/marcos/$nome"
}
etapa apt bash -c 'apt-get update -qq && apt-get install -y -qq libfuse2t64 fuse >/dev/null'
for e in fonte kit gn; do etapa $e python3 "$aqui/linux.py" $e; done
etapa ninja python3 "$aqui/linux.py" ninja chrome
etapa pacote python3 "$aqui/motor.py" empacotar
echo "=== fim $(date -u +%H:%M:%S)"
