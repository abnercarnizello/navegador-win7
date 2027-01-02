#!/usr/bin/env python3
"""Aplica traducao.tsv nos fontes. Uso: traduz.py PASTA_SRC"""
import re
import sys
from pathlib import Path

TABELA = Path(__file__).with_name("traducao.tsv")


def main(src):
    por_arquivo = {}
    for numero, linha in enumerate(TABELA.read_text("utf-8").splitlines(), 1):
        if not linha.strip() or linha.startswith("#"):
            continue
        campos = linha.split("\t")
        if len(campos) != 3:
            sys.exit(f"{TABELA.name}:{numero}: a linha precisa de 3 colunas")
        arquivo, ingles, portugues = campos
        aspas = '"' if arquivo.endswith(".rs") else ""
        antes, depois = (aspas + t.replace("⏎", "\n") + aspas for t in (ingles, portugues))
        trocas = por_arquivo.setdefault(arquivo, {})
        if antes in trocas:
            sys.exit(f"{TABELA.name}:{numero}: linha repetida: {arquivo}: {ingles}")
        trocas[antes] = (depois, numero, ingles)

    faltam, prontos = [], {}
    for arquivo, trocas in por_arquivo.items():
        caminho = Path(src, arquivo)
        texto = caminho.read_bytes().decode("utf-8") if caminho.is_file() else ""
        # Os testes do fim do arquivo ficam como estão.
        fim = re.search(r"^#\[cfg\(test\)\]\s*mod\s", texto, re.M) if arquivo.endswith(".rs") else None
        corte = fim.start() if fim else len(texto)
        vistos = set()

        def troca(achado):
            vistos.add(achado[0])
            return trocas[achado[0]][0]

        # Numa passada só, para que uma tradução nunca seja traduzida de novo.
        maiores = sorted(trocas, key=len, reverse=True)
        padrao = "|".join(map(re.escape, maiores))
        prontos[caminho] = re.sub(padrao, troca, texto[:corte]) + texto[corte:]
        faltam += [(n, arquivo, ingles) for a, (_, n, ingles) in trocas.items() if a not in vistos]

    if faltam:
        print("Textos em inglês que não existem mais nos fontes (nada foi alterado):", file=sys.stderr)
        for numero, arquivo, ingles in sorted(faltam):
            print(f"  {TABELA.name}:{numero}: {arquivo}: {ingles}", file=sys.stderr)
        sys.exit(1)
    for caminho, texto in prontos.items():
        caminho.write_bytes(texto.encode("utf-8"))
    print(f"{sum(map(len, por_arquivo.values()))} textos traduzidos em {len(prontos)} arquivos")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    main(sys.argv[1])
