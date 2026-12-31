#!/usr/bin/env python3
"""Compila o mesmo motor num Linux de muitos núcleos (compilação cruzada, docs/win_cross.md do Chromium).

linux.py fonte      baixa Chromium e ferramentas do Google e aplica os patches
linux.py kit        baixa da Microsoft o CRT e o SDK (xwin; exige XWIN_ACCEPT_LICENSE=true) e liga ao Chromium
linux.py gn         gera o build
linux.py ninja ALVOS...   compila

Aproveita motor.py: os patches, o args.gn e a versão são os mesmos do build em Windows.
"""
import hashlib
import json
import os
import re
import shutil
import struct
import subprocess
import sys
import urllib.request
from pathlib import Path

os.environ.setdefault("MOTOR_BASE", "/content/m")
sys.path.insert(0, str(Path(__file__).resolve().parent))
import motor as m  # noqa: E402

AMBIENTE = m.ambiente


def ambiente():
    e = AMBIENTE()
    # Aqui o SDK vem de build/win_toolchain.json, escrito por sdk(), não de um Visual Studio instalado.
    e.update(DEPOT_TOOLS_WIN_TOOLCHAIN="1", HOME=os.environ.get("HOME", "/root"))
    return e


m.ambiente = ambiente


def fonte():
    versao = json.loads((m.AQUI / "versao.json").read_text(encoding="utf-8"))["chromium"]
    m.BASE.mkdir(parents=True, exist_ok=True)
    m.le_args(), m.le_serie()
    do_win7 = m.busca_win7()
    m.roda("git", "clone", "--quiet", "--depth=2", "-b", versao, m.CHROMIUM, m.SRC, tentativas=3)
    deps = (m.SRC / "DEPS").read_text(encoding="utf-8")
    commit = re.search(r"depot_tools\.git'\s*\+\s*'@'\s*\+\s*'([0-9a-f]{40})'", deps).group(1)
    m.DEPOT.mkdir()
    m.roda("git", "init", "-q", cwd=m.DEPOT)
    m.roda("git", "fetch", "-q", "--depth=1", m.DEPOT_URL, commit, cwd=m.DEPOT, tentativas=3)
    m.roda("git", "checkout", "-q", "FETCH_HEAD", cwd=m.DEPOT)
    m.roda(m.DEPOT / "ensure_bootstrap", cwd=m.DEPOT, tentativas=2)
    solucao = {"name": "src", "url": m.CHROMIUM + ".git", "managed": False,
               "custom_deps": {f"src/{p}": None for p in m.SEM_ESTES},
               "custom_vars": {"checkout_configuration": "small", "checkout_pgo_profiles": False,
                               "checkout_js_coverage_modules": False}}
    # Sem target_os_only: as ferramentas que rodam no próprio Linux precisam das dependências dele.
    (m.BASE / ".gclient").write_text(f"solutions = [{solucao!r}]\ntarget_os = ['win']\ntarget_cpu = ['x64']\n",
                                     encoding="utf-8")
    m.roda(m.DEPOT / "gclient", "sync", "--no-history", "--nohooks", "--jobs=16", cwd=m.BASE, tentativas=3)

    lc = [m.DEPOT / "python3", m.SRC / "build/util/lastchange.py"] if (m.DEPOT / "python3").exists() else [
        sys.executable, m.SRC / "build/util/lastchange.py"]
    m.roda(*lc, "-o", m.SRC / "build/util/LASTCHANGE", cwd=m.BASE)
    m.roda(*lc, "-m", "GPU_LISTS_VERSION", "--revision-id-only", "--header", m.SRC / "gpu/config/gpu_lists_version.h",
           cwd=m.BASE)
    m.roda(*lc, "-m", "SKIA_COMMIT_HASH", "-s", m.SRC / "third_party/skia", "--header",
           m.SRC / "skia/ext/skia_commit_hash.h", cwd=m.BASE)
    m.roda(*lc, "-m", "DAWN_COMMIT_HASH", "-s", m.SRC / "third_party/dawn", "--revision",
           m.SRC / "gpu/webgpu/DAWN_VERSION", "--header", m.SRC / "gpu/webgpu/dawn_commit_hash.h", cwd=m.BASE)
    for balde, sha in (("chromium-browser-clang/rc", "build/toolchain/win/rc/linux64/rc.sha1"),
                       ("chromium-browser-clang/ciopfs", "build/ciopfs.sha1")):
        m.roda(sys.executable, m.DEPOT / "download_from_google_storage.py", "--no_resume", "--bucket", balde,
               "-s", m.SRC / sha, cwd=m.BASE, tentativas=3)
        os.chmod(m.SRC / sha.removesuffix(".sha1"), 0o755)

    m.roda(sys.executable, "scripts/deps/sync_rollup_libs.py", cwd=m.SRC / "third_party/devtools-frontend/src")

    serie = m.le_serie()
    m.aplica_win7(do_win7)
    m.aplica_lista(serie)


XWIN = ("https://github.com/Jake-Shadle/xwin/releases/download/0.10.0/xwin-0.10.0-x86_64-unknown-linux-musl.tar.gz",
        "d870eb4b2f390878af6da1ccd3cf321d22fcb72720984853b4be732ae597fc88")


def converte_gfids(lib):
    """A biblioteca C nova lista os destinos de chamada indireta em .gfids$x, com relocações, e o lld só lê .gfids$y,
    com o número do símbolo. Sem converter, o Windows 8.1 ou mais novo derruba o programa ao abrir (Control Flow Guard)."""
    b, pos, n = bytearray(lib.read_bytes()), 8, 0
    if b[:8] != b"!<arch>\n":
        m.erro(f"{lib} não é uma biblioteca")
    while pos + 60 <= len(b):
        tam, o = int(b[pos + 48:pos + 58]), pos + 60
        maquina, secoes = struct.unpack_from("<HH", b, o)
        if maquina == 0x8664:   # os objetos grandes (bigobj) têm outro cabeçalho e não aparecem na biblioteca C
            opcional = struct.unpack_from("<H", b, o + 16)[0]
            for s in range(o + 20 + opcional, o + 20 + opcional + 40 * secoes, 40):
                if b[s:s + 8] != b".gfids$x":
                    continue
                dados, reloc = struct.unpack_from("<II", b, s + 20)
                quantas = struct.unpack_from("<H", b, s + 32)[0]
                if struct.unpack_from("<I", b, s + 16)[0] != 4 * quantas:
                    m.erro(f"{lib}: .gfids$x num formato que não conheço")
                for r in range(o + reloc, o + reloc + 10 * quantas, 10):
                    onde, simbolo = struct.unpack_from("<II", b, r)
                    struct.pack_into("<I", b, o + dados + onde, simbolo)
                b[s + 7:s + 8] = b"y"
                struct.pack_into("<I", b, s + 24, 0)
                struct.pack_into("<H", b, s + 32, 0)
                n += 1
        pos = o + tam + (tam & 1)
    if n:
        lib.write_bytes(b)
    print(f"{lib.name}: {n} tabelas convertidas")


def kit():
    """O SDK fica numa pasta que não distingue maiúsculas (ciopfs, o mesmo recurso que o Chromium usa)."""
    if os.environ.get("XWIN_ACCEPT_LICENSE") != "true":
        m.erro("falta XWIN_ACCEPT_LICENSE=true: baixar o kit aceita a licença da Microsoft")
    tar = m.BASE / "xwin.tar.gz"
    dados = urllib.request.urlopen(XWIN[0], timeout=120).read()
    if hashlib.sha256(dados).hexdigest() != XWIN[1]:
        m.erro("xwin: SHA-256 não confere")
    tar.write_bytes(dados)
    xwin = m.BASE / "xwin"
    xwin.mkdir(exist_ok=True)
    m.roda("tar", "xzf", tar, "-C", xwin, "--strip-components=1")
    # A biblioteca C (ucrt) vem do 22621: a do 26100 pede funções que o Windows 7 não tem. Ver motor.ajusta_ucrt.
    for v in ("10.0.26100", "10.0.22621"):
        m.roda(xwin / "xwin", "--sdk-version", v, "--include-atl", "--cache-dir", m.BASE / f"xwin-cache-{v}", "splat",
               "--use-winsysroot-style", "--preserve-ms-arch-notation", "--disable-symlinks",
               "--output", m.BASE / f"splat-{v}", tentativas=3)

    guarda, raiz = m.BASE / "win.ciopfs", m.BASE / "win"
    guarda.mkdir()
    raiz.mkdir()
    m.roda(m.SRC / "build/ciopfs", "-o", "use_ino", guarda, raiz)
    novo, velho = m.BASE / "splat-10.0.26100", m.BASE / "splat-10.0.22621"
    for nome in ("VC", "Windows Kits"):
        m.roda("cp", "-r", novo / nome, raiz)
    k = raiz / "Windows Kits/10"
    for nome in ("Include", "Lib"):
        for p in (k / nome).glob("10.0.26100"):
            p.rename(p.with_name("10.0.26100.0"))
    ucrt = k / "Lib/10.0.26100.0/ucrt/x64"
    shutil.rmtree(ucrt)
    m.roda("cp", "-r", next((velho / "Windows Kits/10/Lib").glob("10.0.22621*")) / "ucrt/x64", ucrt)

    converte_gfids(ucrt / "libucrt.lib")

    vc = sorted((raiz / "VC/Tools/MSVC").glob("14.*"))[-1].name
    v = "10.0.26100.0"
    vcd, inc, lib = ["VC", "Tools", "MSVC", vc], ["Windows Kits", "10", "Include", v], ["Windows Kits", "10", "Lib", v]
    # O threads.h deste compilador usa duas macros que só o SDK 26100 mais novo define.
    threads = raiz.joinpath(*vcd, "include", "threads.h")
    texto = threads.read_text(encoding="utf-8")
    macros = "".join(f"#ifndef {n}\n#define {n}\n#endif\n" for n in
                     ("_UCRT_DISABLE_CLANG_WARNINGS", "_UCRT_RESTORE_CLANG_WARNINGS"))
    threads.write_text(texto.replace("#include <time.h>\n", "#include <time.h>\n" + macros, 1), encoding="utf-8")
    env = {"VSINSTALLDIR": [["."]], "VCINSTALLDIR": [["VC"]],
           "INCLUDE": [vcd + ["include"]] + [inc + [d] for d in ("um", "shared", "winrt", "ucrt")],
           "LIB": [vcd + ["lib", "x64"], lib + ["um", "x64"], lib + ["ucrt", "x64"]],
           "PATH": [vcd + ["bin", "Hostx64", "x64"]]}
    for nome in ("INCLUDE", "LIB"):
        falta = [str(raiz.joinpath(*p)) for p in env[nome] if not raiz.joinpath(*p).is_dir()]
        if falta:
            m.erro(f"o SDK extraído não tem {falta}")
    (k / "bin").mkdir(exist_ok=True)
    for cpu in ("x64", "x86"):   # o gn lê os dois; nada de 32 bits é compilado
        (k / f"bin/SetEnv.{cpu}.json").write_text(json.dumps({"env": env}), encoding="utf-8")
    # O gn só procura a pasta do cl.exe (quem compila é o clang) e copia a d3dcompiler_47.dll: aqui vai vazia, e
    # empacotar() a deixa fora. Ela vem do Supermium que já está no PC.
    for vazio in (raiz.joinpath(*vcd, "bin", "Hostx64", "x64", "cl.exe"), k / "Redist/D3D/x64/d3dcompiler_47.dll"):
        vazio.parent.mkdir(parents=True, exist_ok=True)
        vazio.touch()
    runtime = m.BASE / "runtime"
    runtime.mkdir(exist_ok=True)
    (m.SRC / "build/win_toolchain.json").write_text(json.dumps({
        "path": str(raiz), "version": "2026", "win_sdk": str(k), "wdk": str(raiz / "wdk"),
        "runtime_dirs": [str(runtime), str(runtime), str(runtime)]}), encoding="utf-8")
    # Runtimes e depuradores só servem para testes: o Chrome liga a biblioteca C estática.
    arq = m.SRC / "build/vs_toolchain.py"
    texto = arq.read_text(encoding="utf-8")
    alvo = "  vs_runtime_dll_dirs = SetEnvironmentAndGetRuntimeDllDirs()\n  if not vs_runtime_dll_dirs:\n    return\n"
    if "motor: sem runtimes" not in texto:
        if texto.count(alvo) != 1:
            m.erro("vs_toolchain.py mudou: não achei CopyDlls")
        arq.write_text(texto.replace(alvo, alvo + "  return  # motor: sem runtimes\n"), encoding="utf-8")


def gn():
    # O xwin não traz os PDBs da biblioteca C; sem isto o ligador trata a falta deles como erro.
    arq = m.SRC / "build/config/win/BUILD.gn"
    texto = arq.read_text(encoding="utf-8")
    if "/ignore:4099" not in texto:
        if texto.count('"/ignore:4199",') != 1:
            m.erro("build/config/win/BUILD.gn mudou: não achei onde calar o aviso 4099")
        arq.write_text(texto.replace('"/ignore:4199",', '"/ignore:4099",\n    "/ignore:4199",'), encoding="utf-8")
    m.SAIDA.mkdir(parents=True, exist_ok=True)
    (m.SAIDA / "args.gn").write_text(m.le_args(), encoding="utf-8")
    m.roda(m.SRC / "buildtools/linux64/gn", "gen", m.SAIDA, "--fail-on-unused-args", cwd=m.SRC)


# Trechos dos patches do Windows 7 que só compilavam num Windows: (arquivo, como está, como fica).
CONSERTOS = [
    # No Linux o nome do arquivo diferencia maiúscula: o cabeçalho se chama Wow64.h.
    ("sandbox/win/src/Wow64_64.cc", '"sandbox/win/src/wow64.h"', '"sandbox/win/src/Wow64.h"'),
    ("sandbox/win/src/interception.cc", '"sandbox/win/src/wow64.h"', '"sandbox/win/src/Wow64.h"'),
    # Estes dois também entram em ferramentas que rodam no próprio Linux.
    ("third_party/libxml/src/threads.c", "\nstatic int fake_pthread_once(", "\n#ifdef HAVE_WIN32_THREADS\nstatic int fake_pthread_once("),
    ("third_party/libxml/src/threads.c", "        }\n    }\n    return 0;\n}\n\n/**\n * Initialization function",
     "        }\n    }\n    return 0;\n}\n#endif\n\n/**\n * Initialization function"),
    ("net/third_party/quiche/src/quiche/common/quiche_ip_address.cc",
     "const struct in_addr* as_in_addr =\n      reinterpret_cast<const struct in_addr*>(src);",
     "const unsigned char* as_bytes = reinterpret_cast<const unsigned char*>(src);"),
    *(("net/third_party/quiche/src/quiche/common/quiche_ip_address.cc", f"as_in_addr->S_un.S_un_b.s_b{n + 1}",
       f"as_bytes[{n}]") for n in range(4)),
    ("net/base/ip_endpoint.cc", "\ntypedef PCHAR (NETIOAPI_API_ *PGNSI)", "\n#if BUILDFLAG(IS_WIN)\ntypedef PCHAR (NETIOAPI_API_ *PGNSI)"),
    ("net/base/ip_endpoint.cc", "    name = pGNSI(scope_id.value(), buf);\n   }\n",
     "    name = pGNSI(scope_id.value(), buf);\n   }\n#else\n    name = if_indextoname(scope_id.value(), buf);\n#endif\n"),
]


def conserta():
    for nome, antes, depois in CONSERTOS:
        arq = m.SRC / nome
        texto = arq.read_text(encoding="utf-8")
        if depois in texto:
            continue
        if texto.count(antes) != 1:
            m.erro(f"{nome} mudou: não achei o trecho a consertar")
        arq.write_text(texto.replace(antes, depois), encoding="utf-8")


def ninja(alvos):
    conserta()
    e = ambiente() | {"NINJA_STATUS": "[%f/%t %es] "}
    sys.exit(subprocess.run([m.SRC / "third_party/ninja/ninja", "-C", m.SAIDA, "-k", "200", *alvos], cwd=m.SRC, env=e)
             .returncode)


if __name__ == "__main__":
    comando, *resto = sys.argv[1:] or [""]
    {"fonte": fonte, "kit": kit, "gn": gn, "ninja": lambda: ninja(resto)}.get(
        comando, lambda: sys.exit(__doc__))()
