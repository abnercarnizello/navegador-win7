#!/usr/bin/env bash
# ponto.sh salva: guarda no Drive o que já compilou. ponto.sh volta: noutra máquina, prepara a fonte e continua daquele ponto.
set -euo pipefail
S=/content/m/src; O=out/Default; F=/content/drive/MyDrive/navegador-motor/ponto.tar.gz
case ${1:-} in
salva)
  # O registro do ninja entra primeiro: o que terminar depois dele só é refeito, nunca aproveitado pela metade.
  cd $S; { tar -cf - --warning=no-file-changed --ignore-failed-read $O/.ninja_log $O/.ninja_deps \
    --exclude=$O/.ninja_log --exclude=$O/.ninja_deps --exclude=$O/.ninja_lock $O || true; } | nice -n 5 pigz -1 -p 4 > $F.parcial
  mv $F.parcial $F; ls -l $F ;;
volta)
  cd /content; aqui=$(cd "$(dirname "$0")" && pwd)
  [ -e m/marcos/ponto ] || {
    # O Drive pode ser conectado enquanto a fonte baixa.
    (until [ -s $F ]; do sleep 3; done; cp $F /tmp/ponto.tar.gz; pigz -t /tmp/ponto.tar.gz) & copia=$!
    mkdir -p m/marcos
    [ -e m/marcos/apt ] || { apt-get update -qq; apt-get install -y -qq libfuse2t64 fuse pigz >/dev/null; touch m/marcos/apt; }
    for e in fonte kit gn; do [ -e m/marcos/$e ] || { echo "=== $e $(date -u +%H:%M:%S)"; python3 "$aqui/linux.py" $e; touch m/marcos/$e; }; done
    wait $copia; rm -rf $S/$O; tar -C $S -I pigz -xf /tmp/ponto.tar.gz
    # A fonte acabou de ser baixada, mas é a mesma: com data antiga, o ninja não refaz o que já está pronto.
    find $S -path $S/$O -prune -o -type f -print0 | xargs -0 -P 16 -n 2000 touch -h -d '2026-12-30 20:00:00Z'
    touch m/marcos/ponto
  }
  exec bash "$aqui/colab.sh" ;;
*) sed -n 2p "$0"; exit 1 ;;
esac
