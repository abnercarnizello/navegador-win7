#!/usr/bin/env python3
"""Compila o motor (Chromium com os nossos patches) em etapas de até 6 horas. Usado pelo motor.yml, só com a biblioteca padrão.

motor.py preparar                      baixa fonte e ferramentas do Google, aplica os patches e roda o gn
motor.py compilar --alvos chrome       roda o ninja até o prazo; escreve estado=pronto|continua|falhou em GITHUB_OUTPUT
motor.py guardar fonte|saida           compacta para o artifact, sem arquivos da Microsoft
motor.py restaurar                     extrai fonte.zip e saida.zip e deixa a árvore pronta para o ninja continuar
motor.py empacotar                     junta os arquivos do navegador em motor-win64.zip

Pastas: MOTOR_BASE (padrão C:\\m) tem src, depot_tools, fonte.zip e saida.zip.
"""
import argparse
import hashlib
import json
import os
import re
import shutil
import signal
import subprocess
import sys
import threading
import time
import zipfile
from pathlib import Path

AQUI = Path(__file__).resolve().parent
BASE = Path(os.environ.get("MOTOR_BASE", r"C:\m"))
SRC = BASE / "src"
DEPOT = BASE / "depot_tools"
SAIDA = SRC / "out" / "Default"
CHROMIUM = "https://chromium.googlesource.com/chromium/src"
DEPOT_URL = "https://chromium.googlesource.com/chromium/tools/depot_tools"

# Runtimes e depuradores que o gn copia do Visual Studio e do SDK da máquina (build/vs_toolchain.py). Nunca vão
# para o artifact público: cada etapa copia de novo da máquina dela. .pch e .pcm levam cabeçalhos do SDK dentro.
MICROSOFT = re.compile(
    r"(msvcp140.*|vccorlib140.*|vcruntime140.*|concrt140.*|ucrtbased?|api-ms-win-.*|dbghelp|dbgcore|dbgeng"
    r"|dbgmodel|symsrv|msdia140|d3dcompiler_47|dxil)\.dll|cdb\.exe|.*\.(pch|pcm)", re.I)
# Obrigatório no args.gn. São as escolhas das quais as etapas dependem.
ARGS_FIXOS = {
    "target_cpu": '"x64"', "is_component_build": "false", "is_debug": "false", "symbol_level": "0",
    "enable_precompiled_headers": "false", "use_siso": "false", "use_remoteexec": "false",
    "use_thin_lto": "false", "chrome_pgo_phase": "0"}

# O que não entra: programas prontos e fechados do Google e dados de teste grandes. O canário diz se faz falta.
SEM_ESTES = [
    "content/test/data/gpu/meet_effects", "content/test/data/gpu/meet_effects_videos",
    "third_party/apache-windows-arm64", "third_party/screen-ai/windows_386", "third_party/screen-ai/windows_amd64",
    "third_party/opus/tests/resources", "third_party/angle/third_party/VK-GL-CTS/src",
    "third_party/updater/chrome_win_arm64/cipd", "third_party/updater/chrome_win_x86/cipd",
    "third_party/updater/chrome_win_x86_64/cipd", "third_party/updater/chrome_win_arm64_sans_iid/cipd",
    "third_party/updater/chrome_win_x86_sans_iid/cipd", "third_party/updater/chrome_win_x86_64_sans_iid/cipd"]


def erro(msg):
    print(f"::error::{msg}", flush=True)
    sys.exit(1)


def aviso(msg):
    print(f"::warning::{msg}", flush=True)


def resumo(texto):
    print(texto, flush=True)
    if os.environ.get("GITHUB_STEP_SUMMARY"):
        with open(os.environ["GITHUB_STEP_SUMMARY"], "a", encoding="utf-8") as f:
            f.write(texto + "\n\n")


def ambiente():
    e = dict(os.environ)
    e["PATH"] = str(DEPOT) + os.pathsep + e["PATH"]
    e.update(DEPOT_TOOLS_WIN_TOOLCHAIN="0",   # usa o Visual Studio e o SDK da máquina
             DEPOT_TOOLS_UPDATE="0",          # versão fixa, a do DEPS
             DEPOT_TOOLS_METRICS="0", GYP_MSVS_VERSION="2022", PYTHONDONTWRITEBYTECODE="1", PYTHONIOENCODING="utf-8",
             GIT_CONFIG_COUNT="4",
             GIT_CONFIG_KEY_0="core.autocrlf", GIT_CONFIG_VALUE_0="false",
             GIT_CONFIG_KEY_1="core.longpaths", GIT_CONFIG_VALUE_1="true",
             GIT_CONFIG_KEY_2="core.filemode", GIT_CONFIG_VALUE_2="false",
             GIT_CONFIG_KEY_3="advice.detachedHead", GIT_CONFIG_VALUE_3="false")
    return e


def roda(*cmd, cwd=None, tentativas=1, **k):
    cmd = [str(c) for c in cmd]
    for n in range(1, tentativas + 1):
        print("+", " ".join(cmd), flush=True)
        inicio = time.time()
        r = subprocess.run(cmd, cwd=cwd, env=ambiente(), **k)
        print(f"  saiu com {r.returncode} em {time.time() - inicio:.0f} s", flush=True)
        if r.returncode == 0:
            return r
        if n < tentativas:
            time.sleep(30 * n)
    erro(f"falhou: {' '.join(cmd)}")


def bat(caminho, *args, **k):
    return roda("cmd.exe", "/d", "/c", caminho, *args, **k)


def disco(quando):
    u = shutil.disk_usage(BASE.anchor or "/")
    resumo(f"Disco {quando}: {u.free / 2**30:.0f} GB livres de {u.total / 2**30:.0f} GB")


# ---------- Patches ----------

def win7():
    """patches/win7.json: os patches que devolvem o Windows 7 ao Chromium. São de outro repositório público, sem arquivo
    de licença, então não ficam copiados aqui: cada compilação os busca no commit fixado, que o git confere."""
    texto = (AQUI / "patches" / "win7.json").read_text(encoding="utf-8")
    return json.loads(texto) | {"sha256": hashlib.sha256(texto.encode()).hexdigest()}


def busca_win7():
    w, pasta = win7(), BASE / "win7"
    pasta.mkdir()
    roda("git", "init", "-q", cwd=pasta)
    roda("git", "sparse-checkout", "set", "--no-cone", f"/{w['pasta']}/*.diff", f"/{w['pasta']}/commit_hashes.txt",
         cwd=pasta)
    roda("git", "remote", "add", "origin", w["repo"], cwd=pasta)
    roda("git", "fetch", "-q", "--depth=1", "--filter=blob:none", "origin", w["commit"], cwd=pasta, tentativas=3)
    roda("git", "checkout", "-q", "FETCH_HEAD", cwd=pasta, tentativas=3)
    # O autor lista do mais novo para o mais velho; aplica-se ao contrário.
    nomes = (pasta / w["pasta"] / "commit_hashes.txt").read_text(encoding="utf-8").split()[::-1]
    if len(nomes) != w["quantos"]:
        erro(f"win7.json espera {w['quantos']} patches e vieram {len(nomes)}")
    return [{"nome": n, "arquivo": pasta / w["pasta"] / f"{n}.diff"} for n in nomes]


def aplica_win7(lista):
    w, falhas, entrou = win7(), [], 0
    for p in lista:
        texto = p["arquivo"].read_text(encoding="utf-8", errors="surrogateescape")
        toca = set(re.findall(r"^(?:\+\+\+ b|--- a)/([^\t\r\n]+)", texto, re.M))
        if p["nome"] in w["pular"] or (toca and all(t.startswith(tuple(w["pular_pastas"])) for t in toca)):
            print(f"pulado {p['nome']}", flush=True)
            continue
        if any(t.startswith("/") or ".." in t.split("/") for t in toca):
            erro(f"{p['nome']} mexe fora da fonte")
        fora = [f"--exclude={c}" for c in w["sem_estes_arquivos"].get(p["nome"], [])]
        r = subprocess.run(["git", "apply", "--whitespace=nowarn", "--ignore-space-change", *fora, str(p["arquivo"])],
                           cwd=SRC, env=ambiente(), capture_output=True, text=True, errors="replace")
        if r.returncode or "Skipped patch" in r.stderr:
            falhas.append(p["nome"])
            print(f"FALHA  {p['nome']}\n{r.stderr[-3000:]}", flush=True)
        else:
            entrou += 1
    resumo(f"Windows 7: {entrou} patches entraram, {len(lista) - entrou - len(falhas)} pulados, {len(falhas)} falharam")
    if falhas:
        erro(f"patches do Windows 7 que não entraram: {', '.join(falhas)}")


def le_serie():
    """patches/series: 'arquivo.patch' ou 'arquivo.patch pasta/do/repositorio' (ex.: third_party/pdfium), na ordem."""
    serie = []
    for linha in (AQUI / "patches" / "series").read_text(encoding="utf-8").splitlines():
        linha = linha.split("#")[0].split()
        if not linha:
            continue
        arquivo = AQUI / "patches" / linha[0]
        serie.append({"nome": linha[0], "pasta": linha[1] if len(linha) > 1 else ".", "arquivo": arquivo,
                      "sha256": hashlib.sha256(arquivo.read_bytes()).hexdigest()})
    return serie


def arquivos_do_patch(p):
    texto = p["arquivo"].read_text(encoding="utf-8", errors="surrogateescape")
    nomes = re.findall(r"^\+\+\+ b/([^\t\r\n]+)", texto, re.M) + re.findall(r"^rename to (.+)$", texto, re.M)
    return [SRC / p["pasta"] / n for n in nomes]


def aplica(p):
    cmd = ["git", "apply", "--whitespace=nowarn", "-v", str(p["arquivo"])]
    r = subprocess.run(cmd, cwd=SRC / p["pasta"], env=ambiente(), capture_output=True, text=True, errors="replace")
    # Dentro de um repositório, o git apply pula em silêncio o que está fora dele: conta como falha.
    ok = r.returncode == 0 and "Skipped patch" not in r.stderr
    print(f"{'ok    ' if ok else 'FALHA '} {p['nome']}", flush=True)
    if not ok:
        print(r.stderr[-6000:], flush=True)
    return ok


def aplica_lista(lista):
    falhas = [p["nome"] for p in lista if not aplica(p)]
    if falhas:
        erro(f"patches que não entraram: {', '.join(falhas)}")


def registro(lista):
    return [{"nome": "win7.json", "sha256": win7()["sha256"]}] + [{"nome": p["nome"], "sha256": p["sha256"]} for p in lista]


def patches_tardios():
    """Correções acrescentadas no fim da série depois da etapa 0. A hora de cada uma fica em out/, para que só a
    primeira etapa que a vê recompile os arquivos dela."""
    serie = le_serie()
    antes = json.loads((SRC / "motor-patches.json").read_text(encoding="utf-8"))
    if registro(serie[:len(antes) - 1]) != antes:
        erro("mudou um patch que já está dentro da fonte guardada. Ponha a correção num patch novo, no fim da série, "
             "ou comece da etapa 0.")
    horas_arq = SAIDA / "patches-tardios.json"
    horas = json.loads(horas_arq.read_text(encoding="utf-8")) if horas_arq.exists() else {}
    novos = serie[len(antes) - 1:]
    if set(horas) - {p["sha256"] for p in novos}:
        erro("sumiu ou mudou um patch já compilado numa etapa anterior. Acrescente outro no fim, sem mexer nos antigos.")
    aplica_lista(novos)
    for p in novos:
        hora = horas.setdefault(p["sha256"], int(time.time()))
        for a in arquivos_do_patch(p):
            if a.exists():
                os.utime(a, (hora, hora))
    horas_arq.write_text(json.dumps(horas, indent=1), encoding="utf-8")


# ---------- gn ----------

def le_args():
    texto = (AQUI / "args.gn").read_text(encoding="utf-8")
    valores = dict(re.findall(r"^\s*(\w+)\s*=\s*(.+?)\s*(?:#.*)?$", texto, re.M))
    for nome, valor in ARGS_FIXOS.items():
        if nome not in valores:
            texto = texto.rstrip() + f"\n{nome}={valor}\n"
        elif valores[nome] != valor:
            erro(f"args.gn: {nome} precisa ser {valor} para caber nas etapas (veio {valores[nome]}).")
    return texto


def roda_gn():
    """Só quando faltar o build.ninja ou o args.gn mudar: gn de novo sem motivo pode recompilar coisas."""
    texto, arq = le_args(), SAIDA / "args.gn"
    if (SAIDA / "build.ninja").exists() and arq.exists() and arq.read_text(encoding="utf-8") == texto:
        return
    SAIDA.mkdir(parents=True, exist_ok=True)
    arq.write_text(texto, encoding="utf-8", newline="\n")
    roda(SRC / "buildtools/win/gn.exe", "gen", SAIDA, "--fail-on-unused-args", cwd=SRC)


def maquina():
    """Compilador e SDK desta máquina. Se a imagem do GitHub mudar no meio, o que já foi compilado pode não valer."""
    pf, pf86 = os.environ.get("ProgramFiles", ""), os.environ.get("ProgramFiles(x86)", "")
    lista = lambda raiz, padrao: sorted(p.name for p in Path(raiz).glob(padrao))
    return {"msvc": lista(pf, "Microsoft Visual Studio/2022/*/VC/Tools/MSVC/*"),
            "sdk": lista(pf86, "Windows Kits/10/Include/10.*")}


def ajusta_ucrt():
    """A biblioteca C do SDK 26100 pede funções que o Windows 7 não tem; a do 22621, não. As duas já vêm na máquina do
    GitHub: troca-se só nela, a cada etapa. Nada disso sai para artifact."""
    if os.name != "nt":
        return
    lib = Path(os.environ["ProgramFiles(x86)"], "Windows Kits/10/Lib")
    nova, velha, guardada = lib / "10.0.26100.0/ucrt", lib / "10.0.22621.0/ucrt", lib / "10.0.26100.0/ucrt.original"
    if guardada.exists():
        return
    if not velha.is_dir():
        erro("falta a biblioteca C do SDK 10.0.22621.0 nesta máquina")
    nova.rename(guardada)
    shutil.copytree(velha, nova)


# ---------- Comandos ----------

def preparar(_):
    versao = json.loads((AQUI / "versao.json").read_text(encoding="utf-8"))["chromium"]
    if not re.fullmatch(r"\d+\.\d+\.\d+\.\d+", versao):
        erro("versao.json: versão do Chromium inválida")
    BASE.mkdir(parents=True, exist_ok=True)
    disco("no começo")
    texto_args, serie = le_args(), le_serie()   # falha cedo, antes de baixar
    maq = maquina()
    if "10.0.26100.0" not in maq["sdk"]:
        erro(f"o Chromium 150 pede o SDK 10.0.26100.0; a máquina tem {maq['sdk']}")
    ajusta_ucrt()
    do_win7 = busca_win7()

    # Duas revisões: o lastchange.py precisa da anterior (mesma receita do ungoogled-chromium).
    roda("git", "clone", "--quiet", "--depth=2", "-b", versao, CHROMIUM, SRC, tentativas=3)

    deps = (SRC / "DEPS").read_text(encoding="utf-8")
    commit = re.search(r"depot_tools\.git'\s*\+\s*'@'\s*\+\s*'([0-9a-f]{40})'", deps).group(1)
    DEPOT.mkdir()
    roda("git", "init", "-q", cwd=DEPOT)
    roda("git", "fetch", "-q", "--depth=1", DEPOT_URL, commit, cwd=DEPOT, tentativas=3)
    roda("git", "checkout", "-q", "FETCH_HEAD", cwd=DEPOT)
    bat(DEPOT / "bootstrap" / "win_tools.bat", cwd=DEPOT, tentativas=2)   # Python e git do Google, via CIPD

    solucao = {"name": "src", "url": CHROMIUM + ".git", "managed": False,
               "custom_deps": {f"src/{p}": None for p in SEM_ESTES},
               "custom_vars": {"checkout_configuration": "small", "checkout_pgo_profiles": False,
                               "checkout_js_coverage_modules": False}}
    (BASE / ".gclient").write_text(f"solutions = [{solucao!r}]\ntarget_os = ['win']\ntarget_os_only = True\n"
                                   "target_cpu = ['x64']\ntarget_cpu_only = True\n", encoding="utf-8")
    bat(DEPOT / "gclient.bat", "sync", "--no-history", "--nohooks", "--jobs=8", cwd=BASE, tentativas=3)

    # Só os hooks de que a compilação precisa; os outros baixam coisas de teste.
    py = DEPOT / "python3.bat"
    lc = SRC / "build/util/lastchange.py"
    bat(py, lc, "-o", SRC / "build/util/LASTCHANGE", cwd=BASE)
    bat(py, lc, "-m", "GPU_LISTS_VERSION", "--revision-id-only", "--header",
        SRC / "gpu/config/gpu_lists_version.h", cwd=BASE)
    bat(py, lc, "-m", "SKIA_COMMIT_HASH", "-s", SRC / "third_party/skia", "--header",
        SRC / "skia/ext/skia_commit_hash.h", cwd=BASE)
    bat(py, lc, "-m", "DAWN_COMMIT_HASH", "-s", SRC / "third_party/dawn", "--revision",
        SRC / "gpu/webgpu/DAWN_VERSION", "--header", SRC / "gpu/webgpu/dawn_commit_hash.h", cwd=BASE)
    bat(py, DEPOT / "download_from_google_storage.py", "--no_resume", "--bucket", "chromium-browser-clang/rc",
        "-s", SRC / "build/toolchain/win/rc/win/rc.exe.sha1", cwd=BASE, tentativas=3)

    bat(py, "scripts/deps/sync_rollup_libs.py", cwd=SRC / "third_party/devtools-frontend/src")

    # Depois do sync: os do Windows 7 mexem também no Rust, no Skia e em outras pastas que só chegam com ele.
    aplica_win7(do_win7)
    aplica_lista(serie)
    (SRC / "motor-patches.json").write_text(json.dumps(registro(serie), indent=1), encoding="utf-8")
    apaga_git(SRC)     # antes do gn: o ANGLE põe o .git/HEAD na lista de entradas se ele existir
    disco("com a fonte")
    roda_gn()
    (SAIDA / "maquina.json").write_text(json.dumps(maq, indent=1), encoding="utf-8")
    resumo(f"Chromium {versao}, {len(serie)} patches, MSVC {maq['msvc']}\n\n```\n{texto_args}\n```")


def compilar(a):
    """Roda o ninja até o prazo, contado do começo do job. Interrompe com Ctrl+Break, como o ungoogled-chromium-windows:
    o ninja apaga o que ficou pela metade e a etapa seguinte continua dali."""
    comeco = float(os.environ.get("MOTOR_COMECO") or time.time())
    limite = comeco + a.prazo_min * 60 - time.time()
    if limite < 300:
        erro("não sobrou tempo para compilar nesta etapa: baixar e extrair demorou demais")
    e = ambiente()
    e["NINJA_STATUS"] = "[%f/%t] "
    cmd = [str(SRC / "third_party/ninja/ninja.exe"), "-C", str(SAIDA), "-j", str(a.j), "-k", str(a.k), *a.alvos]
    print("+", " ".join(cmd), flush=True)
    p = subprocess.Popen(cmd, cwd=SRC, env=e, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
                         encoding="utf-8", errors="replace",
                         creationflags=getattr(subprocess, "CREATE_NEW_PROCESS_GROUP", 0))
    visto = {"linha": "", "falhas": []}

    def le():
        ultimo = 0.0
        for linha in p.stdout:
            linha = linha.rstrip()
            if re.match(r"\[\d+/\d+\] ", linha):
                visto["linha"] = linha
                if time.time() - ultimo < 60:
                    continue
                ultimo = time.time()
            elif linha.startswith("FAILED:"):
                visto["falhas"].append(linha[:300])
            print(linha[:2000], flush=True)

    leitor = threading.Thread(target=le, daemon=True)
    leitor.start()
    inicio = time.time()
    try:
        codigo = p.wait(limite)
        estado = "pronto" if codigo == 0 else "falhou"
    except subprocess.TimeoutExpired:
        estado = "continua"
        print("prazo da etapa: interrompendo o ninja", flush=True)
        for _ in range(3):
            p.send_signal(signal.CTRL_BREAK_EVENT if os.name == "nt" else signal.SIGINT)
            time.sleep(2)
        try:
            p.wait(180)
        except subprocess.TimeoutExpired:
            # Sem registro no .ninja_log, o que ficou pela metade é refeito de qualquer modo.
            aviso("o ninja não parou sozinho; encerrando à força")
            if os.name == "nt":
                subprocess.run(["taskkill", "/T", "/F", "/PID", str(p.pid)])
            else:
                p.kill()
            p.wait()
    leitor.join(30)
    horas = (time.time() - inicio) / 3600
    resumo(f"**{estado}**: {' '.join(a.alvos)}, {horas:.2f} h de ninja com -j {a.j}, parou em `{visto['linha'][:120]}`")
    if visto["falhas"]:
        resumo(f"{len(visto['falhas'])} passos falharam:\n\n```\n" + "\n".join(visto["falhas"][:60]) + "\n```")
    if os.environ.get("GITHUB_OUTPUT"):
        with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as f:
            f.write(f"estado={estado}\n")


EMPRESA = "CompanyName".encode("utf-16-le")
MS = "Microsoft Corporation".encode("utf-16-le")


def da_microsoft(arq):
    if MICROSOFT.fullmatch(arq.name):
        return True
    if arq.suffix.lower() not in (".dll", ".exe"):
        return False
    d = arq.read_bytes()
    i = d.find(EMPRESA)
    while i >= 0:
        if d[i + len(EMPRESA):i + len(EMPRESA) + 60].lstrip(b"\0").startswith(MS):
            return True
        i = d.find(EMPRESA, i + 2)
    return False


def acha_microsoft(raiz, pular=None):
    achados = []
    for pasta, subs, nomes in os.walk(raiz):
        if pular and Path(pasta) == pular:
            subs.clear()
            continue
        achados += [Path(pasta, n) for n in nomes
                    if n.lower().endswith((".dll", ".exe", ".pch", ".pcm")) and da_microsoft(Path(pasta, n))]
    return achados


def na_maquina(nome):
    """A cópia desta máquina de um runtime da Microsoft, ou None."""
    pf, pf86 = os.environ.get("ProgramFiles", ""), os.environ.get("ProgramFiles(x86)", "")
    for raiz, padrao in (
            (pf, "Microsoft Visual Studio/2022/*/VC/Redist/MSVC/14.*/x64/*.CRT"),
            (pf, "Microsoft Visual Studio/2022/*/DIA SDK/bin/amd64"),
            (pf86, "Windows Kits/10/Debuggers/x64"),
            (pf86, "Windows Kits/10/Redist/D3D/x64"),
            (pf86, "Windows Kits/10/Redist/*/ucrt/DLLs/x64"),
            (os.environ.get("SystemRoot", ""), "System32")):
        achados = sorted(d / nome for d in Path(raiz).glob(padrao) if (d / nome).is_file()) if raiz else []
        if achados:
            return achados[-1]
    return None


def longo(p):
    """Caminho com \\\\?\\, para apagar pastas além de 260 letras."""
    return "\\\\?\\" + str(p) if os.name == "nt" else str(p)


def apaga_git(raiz):
    """Sem os .git a fonte encolhe; as versões que o build lê deles já foram escritas pelo lastchange.py."""
    def solta(func, caminho, _):
        os.chmod(caminho, 0o700)
        func(caminho)
    for pasta, subs, nomes in os.walk(raiz):
        if ".git" in subs:
            subs.remove(".git")
            shutil.rmtree(longo(Path(pasta, ".git")), onerror=solta)
        if ".git" in nomes:
            os.remove(Path(pasta, ".git"))


def guardar(a):
    alvo = BASE / f"{a.o_que}.zip"
    alvo.unlink(missing_ok=True)
    if a.o_que == "fonte":
        apaga_git(DEPOT)
        fora = acha_microsoft(SRC, pular=SRC / "out") + acha_microsoft(DEPOT)
        permitidos = {l.split("#")[0].strip().lower() for l in
                      (AQUI / "permitidos.txt").read_text(encoding="utf-8").splitlines()} - {""}
        fora = [f for f in fora if f.relative_to(BASE).as_posix().lower() not in permitidos]
        # O Python do depot_tools e o clang trazem runtimes da Microsoft ao lado: a etapa seguinte os repõe daqui.
        (SRC / "motor-fora.json").write_text(json.dumps([f.relative_to(BASE).as_posix() for f in fora], indent=1),
                                             encoding="utf-8")
        onde, entradas, extra = BASE, ["src", "depot_tools"], [r"-x!src\out"]
        # Se o Chrome precisar de algum deles, é melhor saber agora do que daqui a horas.
        if fora and a.alvo:
            r = subprocess.run([SRC / "third_party/ninja/ninja.exe", "-C", SAIDA, "-t", "inputs", a.alvo],
                               capture_output=True, text=True, errors="replace", env=ambiente())
            usados = {os.path.normpath(SAIDA / l.strip()).lower() for l in r.stdout.splitlines()}
            faltam = [f for f in fora if str(f).lower() in usados and not na_maquina(f.name)]
            if faltam:
                erro("arquivos da Microsoft que vieram na árvore do Google e o build usa: "
                     + ", ".join(f.relative_to(BASE).as_posix() for f in faltam)
                     + ". Confira a licença de cada um e, se permitir, ponha em permitidos.txt.")
    else:
        fora = acha_microsoft(SAIDA)
        onde, entradas, extra = SAIDA.parent, ["Default"], []
    if fora:
        resumo(f"Fora do artifact, por serem da Microsoft ({len(fora)}):\n\n```\n"
               + "\n".join(f.relative_to(BASE).as_posix() for f in fora[:80]) + "\n```")
    lista = BASE / "fora.txt"
    lista.write_text("\n".join(str(f.relative_to(onde)) for f in fora) + "\n", encoding="utf-8")
    # -mtc=on guarda a hora exata: o ninja decide por ela o que refazer.
    roda("7z", "a", "-tzip", "-mx=1", "-mtc=on", "-mmt=on", "-bso0", "-bsp0", "-ssw", alvo, *entradas, *extra,
         f"-x@{lista}", "-scsUTF-8", cwd=onde)
    with zipfile.ZipFile(alvo) as z:
        ruins = [n for n in z.namelist() if MICROSOFT.fullmatch(n.rsplit("/", 1)[-1])
                 and not (a.o_que == "fonte" and n.lower() in permitidos)]
    if ruins:
        alvo.unlink()
        erro(f"sobrou arquivo da Microsoft no pacote: {ruins[:10]}")
    resumo(f"{alvo.name}: {alvo.stat().st_size / 2**30:.2f} GB")
    disco(f"depois de guardar {a.o_que}")


def restaurar(_):
    disco("no começo")
    ajusta_ucrt()
    for nome, onde in (("fonte.zip", BASE), ("saida.zip", SAIDA.parent)):
        roda("7z", "x", "-y", "-bso0", "-bsp0", f"-o{onde}", BASE / nome)
        (BASE / nome).unlink()
    for rel in json.loads((SRC / "motor-fora.json").read_text(encoding="utf-8")):
        copia = na_maquina(Path(rel).name)
        if copia:
            shutil.copy2(copia, BASE / rel)
        else:
            aviso(f"ficou fora do artifact e não existe nesta máquina: {rel}")
    antes = json.loads((SAIDA / "maquina.json").read_text(encoding="utf-8"))
    agora = maquina()
    if antes != agora:
        aviso(f"a imagem do GitHub mudou no meio ({antes} -> {agora}): boa parte pode ser recompilada")
        (SAIDA / "build.ninja").unlink(missing_ok=True)   # força o gn a achar o compilador novo
        (SAIDA / "maquina.json").write_text(json.dumps(agora, indent=1), encoding="utf-8")
    patches_tardios()
    roda_gn()
    # Os runtimes que ficaram fora do artifact voltam da máquina desta etapa.
    bat(DEPOT / "python3.bat", SRC / "build/vs_toolchain.py", "copy_dlls", SAIDA, "Release", "x64", cwd=SRC)
    disco("pronto para compilar")


def empacotar(_):
    # A lista do próprio instalador do Chromium, sem a parte exclusiva do Google Chrome.
    padroes, secao = [], ""
    for linha in (SRC / "chrome/installer/mini_installer/chrome.release").read_text(encoding="utf-8").splitlines():
        linha = linha.strip()
        if linha.startswith("["):
            secao = linha
        elif ":" in linha and linha[0] != "#" and secao != "[GOOGLE_CHROME]":
            padroes.append(linha.split(":")[0].replace("\\", "/"))
    achados = {p: [a for a in SAIDA.glob(p) if a.is_file()] for p in padroes}
    ha = sorted({a.relative_to(SAIDA).as_posix() for l in achados.values() for a in l})
    print("Na lista do instalador e fora deste build:", ", ".join(p for p, l in achados.items() if not l))
    essenciais = ("chrome.exe", "chrome.dll", "chrome_elf.dll", "icudtl.dat", "resources.pak",
                  "chrome_100_percent.pak", "locales/en-US.pak", "*.*.*.*.manifest")
    falta = [n for n in essenciais if not any(SAIDA.glob(n))]
    if falta:
        erro(f"o build terminou sem {falta}")
    # Da Microsoft, só o redistribuível do SDK (Redist\\D3D), que o Chrome também leva e o ANGLE precisa.
    ms = [n for n in ha if n != "d3dcompiler_47.dll" and da_microsoft(SAIDA / n)]
    if ms:
        aviso(f"fora do pacote, por serem da Microsoft: {', '.join(ms)}")
        ha = [n for n in ha if n not in ms]
    ha = [n for n in ha if (SAIDA / n).stat().st_size]   # vazio: a d3dcompiler_47.dll de linux.py
    alvo = BASE / "motor-win64.zip"
    with zipfile.ZipFile(alvo, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
        for n in ha:
            z.write(SAIDA / n, f"motor64/{n}")
        z.write(SRC / "LICENSE", "motor64/LICENSE.chromium.txt")
        z.write(AQUI / "args.gn", "motor64/args.gn")
    soma = hashlib.sha256(alvo.read_bytes()).hexdigest()
    (BASE / "motor-win64.zip.sha256").write_text(f"{soma}  motor-win64.zip\n", encoding="ascii")
    linhas = "\n".join(f"{(SAIDA / n).stat().st_size / 2**20:8.1f} MB  {n}" for n in ha if not n.startswith("locales/"))
    resumo(f"motor-win64.zip: {alvo.stat().st_size / 2**20:.0f} MB, SHA-256 `{soma}`\n\n```\n{linhas}\n```")


def main():
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    s = ap.add_subparsers(dest="comando", required=True)
    s.add_parser("preparar").set_defaults(f=preparar)
    c = s.add_parser("compilar")
    c.add_argument("--alvos", nargs="+", required=True)
    c.add_argument("--prazo-min", type=int, default=285, help="minutos desde o começo do job (MOTOR_COMECO)")
    c.add_argument("-j", type=int, default=4)
    c.add_argument("-k", type=int, default=200, help="quantos erros antes de parar")
    c.set_defaults(f=compilar)
    g = s.add_parser("guardar")
    g.add_argument("o_que", choices=["fonte", "saida"])
    g.add_argument("--alvo", help="confere se o que ficou de fora faz falta para este alvo")
    g.set_defaults(f=guardar)
    s.add_parser("restaurar").set_defaults(f=restaurar)
    s.add_parser("empacotar").set_defaults(f=empacotar)
    a = ap.parse_args()
    a.f(a)


if __name__ == "__main__":
    main()
