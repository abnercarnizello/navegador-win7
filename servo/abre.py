"""Abre uma página no servoshell oficial por WebDriver, espera, e grava o que aconteceu.

Uso: python abre.py <servoshell> <url> <saída sem extensão> [segundos] [opções do servoshell...]
"""
import base64, json, os, subprocess, sys, time, urllib.request

shell, url, saida, espera = sys.argv[1], sys.argv[2], sys.argv[3], int((sys.argv + ["25"])[4])
PORTA = int(os.environ.get("PORTA", "7000"))

def wd(metodo, caminho, corpo=None):
    r = urllib.request.Request(f"http://127.0.0.1:{PORTA}{caminho}", method=metodo,
                               data=None if corpo is None else json.dumps(corpo).encode(),
                               headers={"Content-Type": "application/json"})
    with urllib.request.urlopen(r, timeout=60) as f:
        return json.load(f)["value"]

SONDA = """
const v = e => { const r = e.getBoundingClientRect(); return r.width > 0 && r.height > 0; };
return { titulo: document.title, endereco: location.origin + location.pathname, estado: document.readyState,
  texto: (document.body ? document.body.innerText : '').slice(0, 1500), elementos: document.querySelectorAll('*').length,
  campos: [...document.querySelectorAll('input,button,select')].map(e => [e.tagName, e.type, e.placeholder || e.innerText || '', v(e)]),
  scripts: [...document.scripts].map(s => s.src.split('?')[0]).filter(Boolean),
  agente: navigator.userAgent, erros: window.__erros || [] };"""

with open(saida + ".log", "wb") as log:
    p = subprocess.Popen([shell, "-z", f"--webdriver={PORTA}", "--temporary-storage", "--window-size=1280x900", *sys.argv[5:], "about:blank"],
                         stdout=log, stderr=log)
try:
    for _ in range(60):
        try:
            sessao = wd("POST", "/session", {"capabilities": {}})["sessionId"]
            break
        except OSError:
            time.sleep(0.5)
    s = f"/session/{sessao}"
    r = {}
    try:
        wd("POST", s + "/url", {"url": url})
    except Exception as e:
        r["navegar"] = repr(e)
    time.sleep(espera)
    try:
        r.update(wd("POST", s + "/execute/sync", {"script": SONDA, "args": []}))
        with open(saida + ".png", "wb") as f:
            f.write(base64.b64decode(wd("GET", s + "/screenshot")))
    except Exception as e:
        r["sonda"] = repr(e)
    if segunda := os.environ.get("SEGUNDA"):  # outra janela, para medir a memória com as duas
        nova = wd("POST", s + "/window/new", {"type": "tab"})["handle"]
        wd("POST", s + "/window", {"handle": nova})
        wd("POST", s + "/url", {"url": segunda})
        time.sleep(45)
    if medir := os.environ.get("MEDIR"):
        r["memoria"] = json.loads(subprocess.check_output(
            ["pwsh", "-NoProfile", "-c", f". {medir}; Get-Amostra '{os.path.dirname(os.path.abspath(shell))}' | ConvertTo-Json -Depth 4"]))
    r["saiu"] = p.poll()
finally:
    p.kill()
sys.stdout.reconfigure(encoding="utf-8")
print(json.dumps(r, ensure_ascii=False, indent=1))
with open(saida + ".json", "w", encoding="utf-8") as f:
    json.dump(r, f, ensure_ascii=False, indent=1)
with open(saida + ".log", encoding="utf-8", errors="replace") as f:
    print("".join(f.readlines()[-60:]))
