#!/usr/bin/env python3
"""Confere se um .exe/.dll de 32 bits roda no Windows 7 SP1 num processador sem AVX.

Uso: python confere_win7.py arquivo.exe
Sai com 1 se algo impedir. O que não dá para saber vira aviso, nunca silêncio.
"""
import os
import re
import shutil
import struct
import subprocess
import sys
from pathlib import Path

AQUI = Path(__file__).resolve().parent

# DLLs que todo Windows 7 SP1 tem.
DLLS_WIN7 = {n + ".dll" for n in """
    advapi32 bcrypt cfgmgr32 comctl32 comdlg32 crypt32 dbghelp dwmapi gdi32 gdiplus imm32 iphlpapi
    kernel32 mpr msimg32 msvcrt netapi32 normaliz ntdll ole32 oleacc oleaut32 powrprof propsys psapi
    rpcrt4 secur32 setupapi shell32 shlwapi urlmon user32 userenv usp10 uxtheme version winhttp
    wininet winmm winspool ws2_32 wtsapi32""".split()} | {"winspool.drv"}
DLLS_WIN7.discard("winspool.dll")

# Os metadados da Microsoft não cobrem a msvcrt.dll. Isto é o C clássico, presente desde o XP.
MSVCRT = set("""
    __getmainargs __initenv __lconv_init __p___initenv __p__acmdln __p__commode __p__fmode __p__iob
    __set_app_type
    __setusermatherr _acmdln _amsg_exit _cexit _commode _controlfp _errno _exit _fmode _fpreset
    _initterm _iob _lock _onexit _unlock abort atexit atoi calloc exit fflush floor fprintf fputc free
    fwrite getenv localeconv malloc memchr memcmp memcpy memmove memset pow printf puts qsort raise
    realloc setlocale signal sprintf strchr strcmp strcpy strerror strlen strncmp strncpy strrchr
    strstr strtol strtoul vfprintf wcslen wcscmp wcscpy""".split())

# Sem versão nos metadados, mas do tempo do Windows 2000/XP. Lista mantida à mão: só acrescente
# depois de ver "Minimum supported client" na página da função em learn.microsoft.com.
ANTIGAS = {tuple(x.split("!")) for x in """
    kernel32.dll!GetConsoleMode kernel32.dll!WriteConsoleW kernel32.dll!GetStdHandle
    kernel32.dll!GetCurrentDirectoryW kernel32.dll!GetStartupInfoA kernel32.dll!GetStartupInfoW
    kernel32.dll!EncodePointer kernel32.dll!DecodePointer kernel32.dll!SetStdHandle
    kernel32.dll!GetConsoleOutputCP ntdll.dll!RtlGetVersion
    ntdll.dll!NtWriteFile ntdll.dll!NtReadFile ntdll.dll!NtClose
    ntdll.dll!RtlNtStatusToDosError""".split()}

# Mnemônicos com "v" que não são AVX: verificação de segmento e virtualização.
NAO_AVX = set("""verr verw vmcall vmclear vmfunc vmlaunch vmload vmmcall vmptrld vmptrst vmread
    vmresume vmrun vmsave vmwrite vmxoff vmxon""".split())

AVX_DA_CRT = {"vpxor", "vpcmpeqw", "vpcmpeqb", "vpmovmskb", "vzeroupper"}


class PE:
    def __init__(self, dados):
        self.d = dados
        if dados[:2] != b"MZ":
            raise ValueError("não é um executável do Windows")
        pe = self.u32(0x3C)
        if dados[pe:pe + 4] != b"PE\0\0":
            raise ValueError("cabeçalho PE ausente")
        self.maquina, n_secoes = struct.unpack_from("<HH", dados, pe + 4)
        self.caracteristicas = self.u16(pe + 22)
        opc = pe + 24
        self.pe64 = self.u16(opc) == 0x20B
        self.ligador = dados[opc + 2]  # 14: link.exe da Microsoft; 2: ld do binutils
        self.base = struct.unpack_from("<Q", dados, opc + 24)[0] if self.pe64 else self.u32(opc + 28)
        self.versao_so = struct.unpack_from("<HH", dados, opc + 40)
        self.versao_subsistema = struct.unpack_from("<HH", dados, opc + 48)
        self.dll_flags = self.u16(opc + 70)
        self.tamanho = self.u32(opc + 56)
        tabela = opc + (112 if self.pe64 else 96)
        n_dirs = self.u32(tabela - 4)
        self.dirs = [struct.unpack_from("<II", dados, tabela + 8 * i) for i in range(n_dirs)]
        inicio = opc + self.u16(pe + 20)
        self.secoes = [struct.unpack_from("<IIII", dados, inicio + 40 * i + 8) for i in range(n_secoes)]

    def u16(self, p):
        return struct.unpack_from("<H", self.d, p)[0]

    def u32(self, p):
        return struct.unpack_from("<I", self.d, p)[0]

    def pos(self, rva):
        for tam_virtual, inicio, tam_arquivo, no_arquivo in self.secoes:
            if inicio <= rva < inicio + max(tam_virtual, tam_arquivo):
                return rva - inicio + no_arquivo
        raise ValueError(f"endereço {rva:#x} fora das seções")

    def texto(self, rva):
        p = self.pos(rva)
        return self.d[p:self.d.index(b"\0", p)].decode("latin-1")

    def dir(self, i):
        return self.dirs[i] if i < len(self.dirs) else (0, 0)

    def nomes(self, rva):
        """Percorre uma tabela de nomes; ordinais saem como '#123'."""
        p, passo = self.pos(rva), 8 if self.pe64 else 4
        while v := int.from_bytes(self.d[p:p + passo], "little"):
            yield f"#{v & 0xFFFF}" if v >> (passo * 8 - 1) else self.texto(v + 2)
            p += passo

    def importacoes(self):
        """Pares (dll, função), das importações normais e das adiadas."""
        if self.dir(1)[0]:
            p = self.pos(self.dir(1)[0])
            while self.u32(p + 12):
                dll = self.texto(self.u32(p + 12)).lower()
                for nome in self.nomes(self.u32(p) or self.u32(p + 16)):
                    yield dll, nome
                p += 20
        if self.dir(13)[0]:
            p = self.pos(self.dir(13)[0])
            while self.u32(p + 4):
                # Bit 0 dos atributos: endereços relativos. Sem ele (formato antigo), absolutos.
                desconto = 0 if self.u32(p) & 1 else self.base
                dll = self.texto(self.u32(p + 4) - desconto).lower()
                for nome in self.nomes(self.u32(p + 16) - desconto):
                    yield dll, nome
                p += 32

    def realocacoes(self):
        """Endereços (RVA) dos ponteiros de 32 bits que o Windows ajusta ao carregar."""
        rva, tamanho = self.dir(5)
        p = fim = self.pos(rva) if tamanho else 0
        fim += tamanho
        while p < fim and (bloco := self.u32(p + 4)):
            pagina = self.u32(p)
            for q in range(p + 8, p + bloco, 2):
                if self.u16(q) >> 12 == 3:
                    yield pagina + (self.u16(q) & 0xFFF)
            p += bloco


def listas():
    def ler(nome):
        for linha in (AQUI / nome).read_text(encoding="utf-8").splitlines():
            if linha and not linha.startswith("#"):
                yield linha.split()
    return ({(d, f): v for d, f, v in ler("apis_pos_win7.txt")},
            {(d, f) for d, f in ler("apis_ate_win7.txt")})


def confere_importacoes(pe):
    erros, avisos = [], []
    pos, ate = listas()
    pos_nome = {}
    for (_, funcao), versao in pos.items():
        pos_nome[funcao] = versao
    ate_nome = {funcao for _, funcao in ate}
    importadas = sorted(set(pe.importacoes()))
    for dll in sorted({d for d, _ in importadas}):
        if dll.startswith(("api-ms-win-", "ext-ms-", "ucrtbase", "vcruntime", "msvcp")):
            erros.append(f"{dll}: o alvo é estático, esta DLL não pode aparecer")
        elif dll not in DLLS_WIN7:
            erros.append(f"{dll}: fora da lista de DLLs do Windows 7")
    for dll, funcao in importadas:
        if dll not in DLLS_WIN7:
            continue
        # A DLL exata vale mais; o nome sozinho cobre funções que os metadados põem em outra DLL.
        if (dll, funcao) in ate or (dll == "msvcrt.dll" and funcao in MSVCRT) \
                or (dll, funcao) in ANTIGAS:
            continue
        if versao := pos.get((dll, funcao)):
            erros.append(f"{dll}!{funcao}: só existe a partir do Windows {versao}")
        elif funcao in ate_nome:
            continue
        elif versao := pos_nome.get(funcao):
            erros.append(f"{dll}!{funcao}: só existe a partir do Windows {versao}")
        else:
            avisos.append(f"{dll}!{funcao}: em nenhuma lista, confira à mão")
    return erros, avisos, len(importadas)


def confere_cabecalho(pe):
    erros = []
    if pe.maquina != 0x14C:
        erros.append(f"máquina {pe.maquina:#x}, esperava i386 (0x14c)")
    for nome, versao in (("subsistema", pe.versao_subsistema), ("sistema", pe.versao_so)):
        if versao > (6, 1):
            erros.append(f"versão de {nome} {versao[0]}.{versao[1]}, acima de 6.1")
    if not pe.dll_flags & 0x40:
        erros.append("sem ASLR (DYNAMICBASE)")
    elif pe.caracteristicas & 1 or not pe.dir(5)[1]:
        erros.append("ASLR marcado, mas sem tabela de realocação: não tem efeito")
    if not pe.dll_flags & 0x100:
        erros.append("sem DEP (NXCOMPAT)")
    return erros


def confere_realocacoes(pe):
    """O ld do binutils 2.41 realoca os deslocamentos de TLS (SECREL32): com ASLR o programa cai ao abrir."""
    fora = [r for r in pe.realocacoes() if not pe.base <= pe.u32(pe.pos(r)) <= pe.base + pe.tamanho]
    return [f"{len(fora)} realocações apontam para fora do programa, a primeira em {pe.base + fora[0]:#x}: "
            "use um binutils mais novo"] if fora else []


def confere_avx(arquivo, da_microsoft):
    objdump = os.environ.get("OBJDUMP") or shutil.which("i686-w64-mingw32-objdump") or shutil.which("objdump")
    if not objdump:
        return ["objdump não encontrado: não deu para procurar AVX"]
    r = subprocess.run([objdump, "-d", "--no-show-raw-insn", str(arquivo)],
                       capture_output=True, text=True, errors="replace")
    achadas, total, vezes = {}, 0, 0
    for linha in r.stdout.splitlines():
        m = re.match(r"\s*([0-9a-f]+):\s+(\S+)(.*)", linha)
        if not m:
            continue
        total += 1
        endereco, instrucao, resto = m.groups()
        if (instrucao[0] == "v" and instrucao not in NAO_AVX) or re.search(r"%[yz]mm", resto):
            achadas.setdefault(instrucao, endereco)
            vezes += 1
    if r.returncode or not total:
        return [f"objdump não leu o código: {r.stderr.strip()[:200]}"]
    # A CRT estática da Microsoft traz uma busca de texto em AVX2, chamada só depois de consultar o processador.
    if da_microsoft and vezes <= 24 and set(achadas) <= AVX_DA_CRT:
        print(f"AVISO  {vezes} instruções AVX da CRT da Microsoft, usadas só se o processador tiver")
        return []
    return [f"instrução AVX {i}, a primeira em 0x{e}" for i, e in sorted(achadas.items())]


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    sys.stdout.reconfigure(encoding="utf-8")
    arquivo = Path(sys.argv[1])
    try:
        pe = PE(arquivo.read_bytes())
        erros, avisos, n = confere_importacoes(pe)
    except (OSError, ValueError, struct.error) as e:
        sys.exit(f"ERRO   {arquivo}: {e}")
    erros += confere_cabecalho(pe) + confere_realocacoes(pe) + confere_avx(arquivo.resolve(), pe.ligador >= 14)
    for a in avisos:
        print("AVISO ", a)
    for e in erros:
        print("ERRO  ", e)
    print(f"{arquivo.name}: {n} funções importadas, {len(erros)} erro(s), {len(avisos)} aviso(s)")
    sys.exit(1 if erros else 0)


if __name__ == "__main__":
    main()
