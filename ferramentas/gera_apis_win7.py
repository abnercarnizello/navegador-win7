#!/usr/bin/env python3
"""Gera apis_pos_win7.txt e apis_ate_win7.txt a partir dos metadados oficiais da Microsoft.

Uso: python gera_apis_win7.py [pacote.nupkg]
Sem argumento, baixa o pacote do nuget.org. O SHA-256 é conferido nos dois casos.
Só é preciso rodar de novo para atualizar as listas; o confere_win7.py não depende disto.
"""
import hashlib
import io
import re
import struct
import sys
import urllib.request
import zipfile
from pathlib import Path

PACOTE = "microsoft.windows.sdk.win32metadata"
VERSAO = "71.0.60-preview"  # o pacote só é publicado como preview
SHA256 = "4ed9996a959a819b6e81b86f6a394319aec0cc4d0e54c216daef12e95694c712"
URL = f"https://api.nuget.org/v3-flatcontainer/{PACOTE}/{VERSAO}/{PACOTE}.{VERSAO}.nupkg"
AQUI = Path(__file__).resolve().parent
WIN7_SP1 = (6, 1, 7601)


def metadados():
    dados = Path(sys.argv[1]).read_bytes() if len(sys.argv) > 1 else urllib.request.urlopen(URL).read()
    if hashlib.sha256(dados).hexdigest() != SHA256:
        sys.exit("SHA-256 do pacote não confere")
    return zipfile.ZipFile(io.BytesIO(dados)).read("Windows.Win32.winmd")


# Colunas das tabelas 0 a 28 (ECMA-335, II.22). Número: bytes fixos; S, G, B: índice nos textos,
# GUIDs e blobs; "tN": índice na tabela N; tupla: índice codificado (bits do rótulo, tabelas).
_TIPO = (2, (2, 1, 27))
_ATRIB = (5, (6, 4, 1, 2, 8, 9, 10, 0, 14, 23, 20, 17, 26, 27, 32, 35, 38, 39, 40, 42, 44, 43))
COLUNAS = [
    [2, "S", "G", "G", "G"], [(2, (0, 26, 35, 1)), "S", "S"], [4, "S", "S", _TIPO, "t4", "t6"],
    ["t4"], [2, "S", "B"], ["t6"], [4, 2, 2, "S", "B", "t8"], ["t8"], [2, 2, "S"], ["t2", _TIPO],
    [(3, (2, 1, 26, 6, 27)), "S", "B"], [2, (2, (4, 8, 23)), "B"], [_ATRIB, (3, (6, 10)), "B"],
    [(1, (4, 8)), "B"], [2, (2, (2, 6, 32)), "B"], [2, 4, "t2"], [4, "t4"], ["B"], ["t2", "t20"],
    ["t20"], [2, "S", _TIPO], ["t2", "t23"], ["t23"], [2, "S", "B"], [2, "t6", (1, (20, 23))],
    ["t2", (1, (6, 10)), (1, (6, 10))], ["S"], ["B"], [2, (1, (4, 6)), "S", "t26"],
]


class Metadados:
    """Leitor mínimo de metadados .NET: só o que esta ferramenta usa."""

    def __init__(self, dados):
        raiz = dados.index(b"BSJB")
        p = raiz + 16 + struct.unpack_from("<I", dados, raiz + 12)[0]
        fluxos = {}
        for _ in range(struct.unpack_from("<H", dados, p + 2)[0]):
            inicio, tamanho = struct.unpack_from("<II", dados, p + 4)
            fim = dados.index(b"\0", p + 12)
            fluxos[dados[p + 12:fim].decode()] = dados[raiz + inicio:raiz + inicio + tamanho]
            p += 8 + (fim - (p + 12)) // 4 * 4 + 4
        self.textos, self.blobs = fluxos["#Strings"], fluxos["#Blob"]
        t = fluxos["#~"]
        largo, presentes = t[6], struct.unpack_from("<Q", t, 8)[0]
        p, self.linhas = 24, [0] * 64
        for i in range(64):
            if presentes >> i & 1:
                self.linhas[i] = struct.unpack_from("<I", t, p)[0]
                p += 4
        self.tabelas = {}
        for i, colunas in enumerate(COLUNAS):
            formato = "<" + "".join(self.formato(c, largo) for c in colunas)
            tamanho = struct.calcsize(formato) * self.linhas[i]
            self.tabelas[i] = list(struct.iter_unpack(formato, t[p:p + tamanho]))
            p += tamanho

    def formato(self, c, largo):
        if isinstance(c, int):
            return "I" if c == 4 else "H"
        if isinstance(c, tuple):
            return "I" if max(self.linhas[t] for t in c[1]) >= 1 << (16 - c[0]) else "H"
        if c[0] == "t":
            return "I" if self.linhas[int(c[1:])] >= 1 << 16 else "H"
        return "I" if largo >> "SGB".index(c) & 1 else "H"

    def texto(self, i):
        return self.textos[i:self.textos.index(b"\0", i)].decode()

    def valor(self, i):
        """Primeiro argumento de texto de um atributo (tamanhos de um byte bastam aqui)."""
        tamanho, b = self.blobs[i], self.blobs[i + 1:i + 1 + self.blobs[i]]
        return b[3:3 + b[2]].decode() if tamanho < 0x80 and b[:2] == b"\x01\0" else ""


def numero(plataforma):
    """'windows6.1' vira (6, 1); 'windowsserver...' não vale para o cliente e vira None."""
    m = re.fullmatch(r"windows(\d+(?:\.\d+)*)", plataforma)
    return tuple(map(int, m[1].split("."))) if m else None


def main():
    m = Metadados(metadados())
    # Construtores do SupportedOSPlatformAttribute: MemberRef cujo pai é esse TypeRef.
    tipos = {i for i, (_, nome, _) in enumerate(m.tabelas[1], 1)
             if m.texto(nome) == "SupportedOSPlatformAttribute"}
    construtores = {i for i, (pai, _, _) in enumerate(m.tabelas[10], 1) if pai & 7 == 1 and pai >> 3 in tipos}
    plataforma = {}
    for pai, tipo, valor in m.tabelas[12]:
        if pai & 31 == 0 and tipo & 7 == 3 and tipo >> 3 in construtores:  # num MethodDef
            plataforma[pai >> 5] = m.valor(valor)

    versoes = {}
    for _, metodo, nome, modulo in m.tabelas[28]:
        dll = m.texto(m.tabelas[26][modulo - 1][0]).lower()
        dll = dll if "." in dll else dll + ".dll"
        versoes.setdefault((dll, m.texto(nome)), []).append(plataforma.get(metodo >> 1, ""))

    pos, ate, sem = [], [], 0
    for (dll, nome), lista in sorted(versoes.items()):
        numeros = [n for n in map(numero, lista) if n]
        if not numeros:
            sem += 1  # sem versão declarada: o confere_win7.py avisa se aparecer
        elif min(numeros) > WIN7_SP1:
            pos.append(f"{dll} {nome} {'.'.join(map(str, min(numeros)))}")
        else:
            ate.append(f"{dll} {nome}")

    origem = (f"# Fonte: {PACOTE} {VERSAO} (nuget.org), Windows.Win32.winmd,\n"
              f"# atributo SupportedOSPlatform. SHA-256 do pacote: {SHA256}\n"
              "# Gerado por gera_apis_win7.py; não edite à mão.\n")
    (AQUI / "apis_pos_win7.txt").write_text(
        "# Funções do Windows introduzidas DEPOIS do Windows 7 SP1: dll função versão_mínima\n"
        + origem + "\n".join(pos) + "\n", encoding="utf-8", newline="\n")
    (AQUI / "apis_ate_win7.txt").write_text(
        "# Funções do Windows que o Windows 7 SP1 já tem: dll função\n"
        + origem + "\n".join(ate) + "\n", encoding="utf-8", newline="\n")
    print(f"{len(pos)} depois do Windows 7, {len(ate)} até o Windows 7, {sem} sem versão declarada")


if __name__ == "__main__":
    main()
