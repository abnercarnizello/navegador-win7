#!/usr/bin/env python3
"""Faz a chrome.dll colidir com o chrome.exe, para o Windows ter de realocá-la em cada processo.

Reproduz o que se viu num Windows 7: a DLL deixa de ser dividida entre os processos e cada um fica com a sua cópia.
Só para medir, sobre uma cópia do motor. Uso: python forca_realocacao.py pasta-do-motor
"""
import struct
import sys
from pathlib import Path

pasta = Path(sys.argv[1])


def ajusta(arquivo, base):
    d = bytearray(arquivo.read_bytes())
    opc = struct.unpack_from("<I", d, 0x3C)[0] + 24
    pe64 = struct.unpack_from("<H", d, opc)[0] == 0x20B
    flags = struct.unpack_from("<H", d, opc + 70)[0]
    struct.pack_into("<H", d, opc + 70, flags & ~0x60)  # sem ASLR: vale o endereço pedido
    onde, forma = (opc + 24, "<Q") if pe64 else (opc + 28, "<I")
    atual = struct.unpack_from(forma, d, onde)[0]
    if base is not None and base != atual:
        desloca(d, opc, pe64, base - atual)
        struct.pack_into(forma, d, onde, base)
    arquivo.write_bytes(d)
    return base or atual


def desloca(d, opc, pe64, delta):
    """Corrige os ponteiros do arquivo para o novo endereço pedido."""
    pe = opc - 24
    n, tam = struct.unpack_from("<H", d, pe + 6)[0], struct.unpack_from("<H", d, pe + 20)[0]
    secoes = [struct.unpack_from("<IIII", d, opc + tam + 40 * i + 8) for i in range(n)]
    rva, tamanho = struct.unpack_from("<II", d, opc + (112 if pe64 else 96) + 40)

    def pos(r):
        return next(p + r - va for vs, va, sz, p in secoes if va <= r < va + max(vs, sz))

    p = pos(rva)
    fim = p + tamanho
    while p < fim:
        pagina, bloco = struct.unpack_from("<II", d, p)
        if not bloco:
            break
        base = pos(pagina)
        for (e,) in struct.iter_unpack("<H", bytes(d[p + 8:p + bloco])):
            tipo, onde = e >> 12, base + (e & 0xFFF)
            if tipo == 3:
                struct.pack_into("<I", d, onde, (struct.unpack_from("<I", d, onde)[0] + delta) & 0xFFFFFFFF)
            elif tipo == 10:
                struct.pack_into("<Q", d, onde, (struct.unpack_from("<Q", d, onde)[0] + delta) & (2**64 - 1))
        p += bloco


exe = ajusta(pasta / "chrome.exe", None)
dll = next(p for p in pasta.rglob("chrome.dll"))
ajusta(dll, exe)
sys.stdout.reconfigure(encoding="utf-8")
print(f"{dll}: agora pede {exe:#x}, o mesmo do chrome.exe")
