#!/usr/bin/env python3
"""Copia um exe trocando o nome das funções posteriores ao Windows 7 que ele procura em tempo de execução.

Num Windows novo, a cópia passa pelos mesmos caminhos de reserva que passaria no Windows 7.
Uso: python simula_win7.py entrada.exe saida.exe
"""
import re
import sys
from pathlib import Path

sys.stdout.reconfigure(encoding="utf-8")
lista = Path(__file__).resolve().parent / "apis_pos_win7.txt"
nomes = {l.split()[1] for l in lista.read_text(encoding="utf-8").splitlines() if l and not l.startswith("#")}
nomes |= {"SetThreadDescription", "GetThreadDescription", "GetTempPath2W", "FlsGetValue2"}
dados = Path(sys.argv[1]).read_bytes()
trocados = set()


def troca(m):
    nome = m[0].decode()
    if nome in nomes:
        trocados.add(nome)
        return m[0][:-1] + b"_"
    if nome.startswith("api-ms-win-"):
        trocados.add(nome)
        return b"x" + m[0][1:]
    return m[0]


# Letra minúscula ou api-ms: nomes de função e de DLL, terminados em zero.
saida = re.sub(rb"(?:[A-Z][A-Za-z0-9]{5,60}|api-ms-win-[a-z0-9-]+)(?=\0)", troca, dados)
assert len(saida) == len(dados)
Path(sys.argv[2]).write_bytes(saida)
print(f"{sys.argv[2]}: {len(trocados)} trocados: {' '.join(sorted(trocados))}")
