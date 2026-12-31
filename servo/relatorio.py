"""Relatório de memória do próprio Servo com uma página aberta. Uso: relatorio.py <servoshell> <url> [segundos] [opções...]"""
import json, subprocess, sys, time, urllib.request
sys.stdout.reconfigure(encoding="utf-8")
shell, url, espera = sys.argv[1], sys.argv[2], int((sys.argv + ["40"])[3])
def wd(m, c, corpo=None):
    r = urllib.request.Request("http://127.0.0.1:7010" + c, method=m, data=None if corpo is None else json.dumps(corpo).encode(), headers={"Content-Type": "application/json"})
    return json.load(urllib.request.urlopen(r, timeout=90))["value"]
p = subprocess.Popen([shell, "-z", "--webdriver=7010", "--temporary-storage", "--window-size=1280x900", *sys.argv[4:], "about:blank"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
try:
    for _ in range(60):
        try: s = "/session/" + wd("POST", "/session", {"capabilities": {}})["sessionId"]; break
        except OSError: time.sleep(.5)
    wd("POST", s + "/url", {"url": url}); time.sleep(espera)
    wd("POST", s + "/window", {"handle": wd("POST", s + "/window/new", {"type": "tab"})["handle"]})
    wd("POST", s + "/url", {"url": "about:memory"}); time.sleep(3)
    wd("POST", s + "/execute/sync", {"script": "document.querySelector('#startButton').click()", "args": []}); time.sleep(15)
    print(wd("POST", s + "/execute/sync", {"script": """
      const f = (n, d) => [...n.children].flatMap(e => e.tagName == 'DETAILS' ? ['  '.repeat(d) + e.querySelector('summary').textContent, ...f(e, d + 1)] : e.tagName == 'DIV' ? ['  '.repeat(d) + e.textContent] : []);
      return [...document.querySelectorAll('#reports .process')].map(p => p.querySelector('h4').textContent + '\\n' + f(p.querySelector('pre'), 0).filter(l => !/ B --|KiB/.test(l)).join('\\n')).join('\\n\\n');""", "args": []}))
finally: p.kill()
