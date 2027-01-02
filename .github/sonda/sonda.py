"""Abre páginas públicas no navegador, sem entrar em nenhuma, e diz o que deu errado nelas. Uso: sonda.py <navegador> <espera> <endereço>... [-- script]"""
import json, os, subprocess, sys, tempfile, threading, time
from urllib.parse import urlsplit
args = sys.argv[1:]; extra = args[args.index("--") + 1:] if "--" in args else []; args = args[:args.index("--")] if "--" in args else args
aqui = os.path.dirname(os.path.abspath(__file__)); dados = tempfile.mkdtemp(); olha = ''.join(open(os.path.join(aqui, x), encoding='utf-8').read() + '\n' for x in ['../../servo/motor/src/caches.js', 'olha.js'])
log = open(os.path.join(dados, "log"), "w+", encoding="utf-8", errors="replace")
p = subprocess.Popen([os.path.abspath(args[0]), "--mcp"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=log, text=True, encoding="utf-8", env={**os.environ, "RUST_LOG": "warn", "XDG_DATA_HOME": dados, "LOCALAPPDATA": dados})
t = threading.Timer(600, p.kill); t.daemon = True; t.start(); n = 0
def pede(metodo, params):
    global n; n += 1; p.stdin.write(json.dumps({"jsonrpc": "2.0", "id": n, "method": metodo, "params": params}) + "\n"); p.stdin.flush()
    for linha in p.stdout:
        r = json.loads(linha)
        if r.get("id") == n: return r
def usa(nome, **a): 
    r = pede("tools/call", {"name": nome, "arguments": a}); return "\n".join(c.get("text", "")[:40000] for c in r.get("result", {}).get("content", [])) or str(r)[:500]
pede("initialize", {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "sonda", "version": "1"}})
for e in args[2:]:
    # Abre um arquivo qualquer do mesmo site e escreve a página por cima, já com o que guarda os erros.
    u = urlsplit(e); print("==", e); usa("open", url=f"{u.scheme}://{u.netloc}/robots.txt"); usa("evaluate", script=f"window.__html = 0; fetch({json.dumps(e)}, {{credentials: 'include', headers: {{Accept: 'text/html'}}}}).then(async (r) => window.__html = await r.text(), (e) => window.__html = 'ERRO ' + e)")
    # A política de segurança do arquivo vale para a página: os scripts ganham o código dela, e os embutidos no endereço viram blob.
    usa("evaluate", script="addEventListener('securitypolicyviolation', (e) => window.__p = e.originalPolicy); const s = document.createElement('script'); s.textContent = '1'; (document.head ?? document.documentElement).append(s); 1")
    time.sleep(5); print(usa("evaluate", script="String(window.__html).slice(0, 200) + ' | ' + String(window.__p).slice(0, 300)"))
    usa("evaluate", script=f"""history.replaceState(null, '', {json.dumps(u.path or '/')}); const nonce = /nonce-([^']+)/.exec(window.__p ?? '')?.[1] ?? '';
      const h = window.__html.replace(/(\\snonce=")[^"]*/g, (_, a) => a + nonce).replace(/(<script[^>]*\\ssrc=")data:([^",;]*)[^",]*?(;base64)?,([^"]*)"/g, (_, a, tipo, b64, c) => a + URL.createObjectURL(new Blob([b64 ? Uint8Array.from(atob(c), (x) => x.charCodeAt()) : decodeURIComponent(c)], {{ type: 'text/javascript' }})) + '"');
      document.open(); document.write('<!doctype html><script nonce="' + nonce + '">' + {json.dumps(olha)} + '<' + '/script>' + h); document.close(); 1"""); time.sleep(float(args[1]))
    print(usa("evaluate", script='JSON.stringify(window.__sonda ?? window.name, null, 1)'))
    for s in extra: print("--", s[:80]); s = open(os.path.join(aqui, s), encoding="utf-8").read() if s.endswith(".js") else s; print(usa("evaluate", script=s))
    print("-- texto"); print(usa("read")[:1500])
p.kill(); log.seek(0); vistos = {}
for l in log:
    l = l.split("] ", 1)[-1].strip() if l.startswith("[") else l.strip(); vistos[l] = vistos.get(l, 0) + 1
print("== log"); print("\n".join(f"{v}x {k[:400]}" for k, v in list(vistos.items())[:150]))
