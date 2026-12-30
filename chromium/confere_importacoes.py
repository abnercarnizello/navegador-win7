#!/usr/bin/env python3
"""Confere se .exe/.dll de 64 bits só pedem ao Windows funções que o Windows 7 SP1 tem.

Uso: confere_importacoes.py pasta-das-listas arquivo...
A pasta tem apis_ate_win7.txt e apis_pos_win7.txt (ferramentas/ do navegador-win7).
Sai com 1 se a importação direta de alguma função impedir o programa de abrir. As de carga adiada só falham se
forem chamadas, então viram aviso. O que não está nas listas também é aviso, nunca silêncio.
"""
import re
import struct
import sys
from pathlib import Path


# Existem no Windows 7, mas as listas não cobrem as funções delas.
DLLS_SEM_LISTA = {"ntdll.dll", "msvcrt.dll", "dbghelp.dll", "esent.dll"}


class PE:
    def __init__(self, dados):
        self.d = dados
        pe = struct.unpack_from("<I", dados, 0x3C)[0]
        if dados[pe:pe + 4] != b"PE\0\0":
            raise ValueError("não é PE")
        n, tam = struct.unpack_from("<H12xH", dados, pe + 6)
        opc = pe + 24
        if struct.unpack_from("<H", dados, opc)[0] != 0x20B:
            raise ValueError("não é de 64 bits")
        self.versao = struct.unpack_from("<HH", dados, opc + 48)   # subsistema mínimo
        self.dirs = opc + 112
        self.secoes = [struct.unpack_from("<IIII", dados, opc + tam + 40 * i + 8) for i in range(n)]

    def pos(self, rva):
        for vs, va, rs, rp in self.secoes:
            if va <= rva < va + max(vs, rs):
                return rva - va + rp
        raise ValueError(f"endereço {rva:#x} fora das seções")

    def texto(self, rva):
        p = self.pos(rva)
        return self.d[p:self.d.index(b"\0", p)].decode("latin-1")

    def importa(self):
        """Gera (dll, função, adiada)."""
        for indice, passo, campo_nome, campo_tabela, adiada in ((1, 20, 12, 0, False), (13, 32, 4, 16, True)):
            rva = struct.unpack_from("<I", self.d, self.dirs + 8 * indice)[0]
            if not rva:
                continue
            p = self.pos(rva)
            while True:
                nome = struct.unpack_from("<I", self.d, p + campo_nome)[0]
                if not nome:
                    break
                tabela = struct.unpack_from("<I", self.d, p + campo_tabela)[0]
                if not tabela and not adiada:
                    tabela = struct.unpack_from("<I", self.d, p + 16)[0]
                t = self.pos(tabela)
                dll = self.texto(nome).lower()
                while (v := struct.unpack_from("<Q", self.d, t)[0]):
                    yield dll, f"#{v & 0xFFFF}" if v >> 63 else self.texto(v + 2), adiada
                    t += 8
                p += passo


def le_lista(arq):
    return {(c[0].lower(), c[1]): c[2] if len(c) > 2 else "" for c in
            (l.split() for l in arq.read_text(encoding="utf-8").splitlines() if l and l[0] != "#")}


def main():
    if len(sys.argv) < 3:
        sys.exit(__doc__)
    sys.stdout.reconfigure(encoding="utf-8")
    listas = Path(sys.argv[1])
    antes, depois = le_lista(listas / "apis_ate_win7.txt"), le_lista(listas / "apis_pos_win7.txt")
    dlls_win7 = {d for d, _ in antes} | DLLS_SEM_LISTA
    arquivos = [Path(a) for a in sys.argv[2:]]
    nossos = {p.name.lower() for a in arquivos for p in a.parent.glob("*") if p.suffix.lower() in (".dll", ".exe")}
    ruim = False
    for a in arquivos:
        pe = PE(a.read_bytes())
        erros, avisos, sem = [], [], 0
        if pe.versao > (6, 1):
            erros.append(f"o cabeçalho pede Windows {pe.versao[0]}.{pe.versao[1]}")
        for dll, funcao, adiada in pe.importa():
            if dll in nossos:
                continue
            motivo = ""
            if (dll, funcao) in depois:
                motivo = f"{dll}!{funcao} só existe a partir do Windows {depois[dll, funcao]}"
            elif re.match(r"(api|ext)-ms-", dll):
                motivo = f"{dll}!{funcao}: conjunto de APIs, em geral ausente no Windows 7"
            elif dll not in dlls_win7:
                motivo = f"{dll}!{funcao}: DLL que a lista do Windows 7 não tem"
            elif (dll, funcao) not in antes:
                sem += 1
            if motivo:
                (avisos if adiada else erros).append(motivo)
        print(f"{a.name}: {len(erros)} impedem de abrir, {len(avisos)} em carga adiada, {sem} sem informação")
        for e in erros:
            print("  ERRO  ", e)
        for v in avisos:
            print("  aviso ", v)
        ruim |= bool(erros)
    sys.exit(ruim)


if __name__ == "__main__":
    main()
