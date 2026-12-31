"""Junta os textos de licença das bibliotecas que entram no executável. Uso, na pasta do motor: licencas.py <saida.txt>"""
import json, pathlib, subprocess, sys

m = json.loads(subprocess.check_output(["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", "x86_64-pc-windows-msvc"]))
usados = {n["id"] for n in m["resolve"]["nodes"]}
textos = {}
for p in sorted((p for p in m["packages"] if p["id"] in usados and (p["source"] or "alterado" in p["manifest_path"])), key=lambda p: p["name"]):
    pasta = pathlib.Path(p["manifest_path"]).parent
    nome = f'{p["name"]} {p["version"]} ({p["license"] or "ver o texto"})'
    achados = [f for f in sorted(pasta.rglob("*")) if f.is_file() and f.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE"))
               and f.suffix.lower() in ("", ".txt", ".md", ".mit", ".apache") and f.stat().st_size < 200_000]
    for f in achados:
        textos.setdefault(f.read_text(encoding="utf-8", errors="replace").strip(), []).append(nome)
    if not achados:
        textos.setdefault("(sem arquivo de licença no pacote)", []).append(nome)
with open(sys.argv[1], "w", encoding="utf-8-sig", newline="\r\n") as s:
    s.write("Motor em Rust: MPL-2.0. Código: https://github.com/abnercarnizello/navegador-win7, ramo servo.\n"
            "servo-fonts, servo-pixels, servo-script e stylo foram alteradas; as mudanças estão em servo/alteracoes, no mesmo ramo.\n"
            "Baseado no Servo (MPL-2.0): https://github.com/servo/servo. As demais bibliotecas, com suas licenças:\n")
    for texto, nomes in textos.items():
        s.write("\n" + "=" * 78 + "\n" + "\n".join(dict.fromkeys(nomes)) + "\n" + "-" * 78 + "\n" + texto + "\n")
