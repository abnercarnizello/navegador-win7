"""Página sintética do tamanho de uma tela de sistema web grande: 8 MB de CSS em 26 arquivos e mil elementos.
Uso: pesada.py <pasta>"""
import pathlib, sys

pasta = pathlib.Path(sys.argv[1])
pasta.mkdir(parents=True, exist_ok=True)
elos = []
for a in range(26):
    regras = []
    for i in range(2000):
        r = (f".mod{a}-painel .item-{i}:not(.oculto)>a.botao-{i % 97}:hover,.mod{a}-lista .linha-{i} span"
             f"{{color:#{i * 7919 % 0xffffff:06x};margin:0 {i % 9}px;border-radius:{i % 5}px;background-color:rgba(0,0,0,.{i % 10})}}")
        regras.append(f"@media (min-width:{600 + i % 700}px){{{r}}}" if i % 100 == 0 else r)
    (pasta / f"m{a}.css").write_text("\n".join(regras), encoding="utf-8")
    elos.append(f'<link rel="stylesheet" href="m{a}.css">')
linhas = "".join(f'<div class="mod{n % 26}-lista"><p class="linha-{n}"><b>Linha {n}</b> <span>texto</span> <a class="botao-{n % 97}" href="#">abrir</a></p></div>'
                 for n in range(200))
(pasta / "index.html").write_text(f'<!doctype html><meta charset="utf-8"><title>Pesada</title>{"".join(elos)}<body>{linhas}', encoding="utf-8")
