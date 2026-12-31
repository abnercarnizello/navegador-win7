"""Junta os textos de licença das bibliotecas que entram no executável. Uso, na pasta do motor: licencas.py <saida.txt>"""
import json, pathlib, subprocess, sys

m = json.loads(subprocess.check_output(["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", "x86_64-pc-windows-msvc"]))
usados = {n["id"] for n in m["resolve"]["nodes"]}
textos = {}
for p in sorted((p for p in m["packages"] if p["id"] in usados and (p["source"] or "/base/" in p["manifest_path"].replace("\\", "/"))), key=lambda p: p["name"]):
    pasta = pathlib.Path(p["manifest_path"]).parent
    nome = f'{p["name"]} {p["version"]} ({p["license"] or "ver o texto"})'
    achados = [f for f in sorted(pasta.rglob("*")) if f.is_file() and f.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE"))
               and f.suffix.lower() in ("", ".txt", ".md", ".mit", ".apache") and f.stat().st_size < 200_000]
    while not achados and "base" in pasta.parts:  # as bibliotecas do Sanderling dividem o texto de uma pasta acima
        achados = [f for f in sorted(pasta.glob("LICENSE*")) if f.is_file()]
        pasta = pasta.parent
    for f in achados:
        textos.setdefault(f.read_text(encoding="utf-8", errors="replace").strip(), []).append(nome)
    if not achados:
        textos.setdefault("(sem arquivo de licença no pacote)", []).append(nome)
textos.setdefault((pathlib.Path(__file__).parent / "licenca-v8.txt").read_text(encoding="utf-8").strip(), []).append(
    "O motor de JavaScript (j8) diz ser o V8 reescrito em Rust. Este é o aviso do V8:")
with open(sys.argv[1], "w", encoding="utf-8-sig", newline="\r\n") as s:
    s.write("Motor em Rust: MPL-2.0. Código: https://github.com/abnercarnizello/navegador-win7, ramo rust-puro.\n"
            "Feito sobre o Sanderling (MIT; motor de JavaScript BSD-3-Clause; partes do Servo MPL-2.0): https://github.com/sanderlingbrowser/sanderling, "
            "no commit que está em servo/altera.sh.\nO Sanderling parte do Servo (MPL-2.0): https://github.com/servo/servo.\n"
            "O Flash é do Ruffle (MIT ou Apache-2.0), com as mudanças de servo/ruffle: https://github.com/ruffle-rs/ruffle. Partes dele: flash-lso (MIT, CUB3D), nihav-vp6 (MIT, Kostya Shishkov) e um recorte da fonte Noto Sans (OFL-1.1).\nAs demais bibliotecas, com suas licenças:\n")
    for texto, nomes in textos.items():
        s.write("\n" + "=" * 78 + "\n" + "\n".join(dict.fromkeys(nomes)) + "\n" + "-" * 78 + "\n" + texto + "\n")
