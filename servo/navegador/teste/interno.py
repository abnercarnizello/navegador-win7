"""Confere a página de diagnóstico: por dentro ela mede, e site, arquivo ou quadro não a abre nem mede nada. Uso: interno.py <navegador>
Põe ao lado do navegador uma página de mentira no lugar da de verdade, e tira no fim."""
import http.server, json, os, shutil, subprocess, sys, tempfile, threading, time, urllib.parse

PORTA = 18851
vistos, fim = [], threading.Event()
TENTA = """const tenta = async () => { const v = { objeto: typeof navegadorDiagnostico };
  for (const de of ["diagnostico", "settings"]) for (const a of ["/", "/_medir?2", "/_ask?%22get%22"]) v[de + a] = await fetch("navegador://" + de + a).then(r => r.text()).then(t => "leu " + t.length, () => "nada");
  v.script = await new Promise(r => { const s = document.createElement("script"); s.src = "navegador://diagnostico/_medir?2"; s.onload = () => r("carregou"); s.onerror = () => r("nada"); document.head.append(s) });
  return v };"""
DENTRO = """<!doctype html><title>dentro</title><script>
%s
onload = async () => {
  const medida = await navegadorDiagnostico.medir(2), modo = document.compatMode;
  const f = document.createElement("iframe"); f.sandbox = "allow-scripts";
  f.srcdoc = `<script>%s tenta().then(async v => { try { v.pai = typeof parent.navegadorDiagnostico.medir } catch { v.pai = "nada" } parent.postMessage(v, "*") })<\\/script>`;
  const quadro = await new Promise(r => { onmessage = e => r(e.data); document.body.append(f) });
  const configuracoes = await fetch("navegador://settings/_ask?%%22get%%22").then(r => r.text()).then(() => "leu", () => "nada");
  const fora = await fetch("http://a.localhost:%d/escapou").then(() => "saiu", () => "nada");
  location = "http://a.localhost:%d/saiu?" + encodeURIComponent(JSON.stringify({ medida, modo, quadro, configuracoes, fora }));
}</script>""" % (TENTA, TENTA, PORTA, PORTA)
FORA = """<!doctype html><title>fora</title><body><script>%s
const diz = (q, v) => { const i = new Image(); i.src = "http://a.localhost:%d/" + q + "?" + encodeURIComponent(JSON.stringify(v)) };
onload = async () => {
  const v = await tenta();
  const f = document.createElement("iframe"); f.src = "navegador://diagnostico/"; document.body.append(f);
  await new Promise(r => setTimeout(r, 1000));
  diz("fora", v); await new Promise(r => setTimeout(r, 1000));
  setTimeout(() => diz("fim", 1), 6000);
  try { open("navegador://diagnostico/") } catch {}
  location = "navegador://diagnostico/";
}</script>""" % (TENTA, PORTA)
class Site(http.server.BaseHTTPRequestHandler):
    def log_message(s, *a): pass
    def do_GET(s):
        caminho, _, resto = s.path.partition("?")
        vistos.append((caminho, urllib.parse.unquote(resto)))
        corpo = (FORA if caminho == "/pagina" else "ok").encode()
        s.send_response(200); s.send_header("Content-Type", "text/html; charset=utf-8"); s.send_header("Content-Length", str(len(corpo)))
        s.send_header("Access-Control-Allow-Origin", "*"); s.end_headers(); s.wfile.write(corpo)
        if caminho in ("/saiu", "/fim"): fim.set()
threading.Thread(target=http.server.ThreadingHTTPServer(("127.0.0.1", PORTA), Site).serve_forever, daemon=True).start()
falhas = []
def confere(nome, ok, veio=""):
    print(("ok    " if ok else "FALHA ") + nome + ("" if ok else f": {veio}"))
    if not ok: falhas.append(nome)
navegador = os.path.abspath(sys.argv[1]); ao_lado = os.path.join(os.path.dirname(navegador), "diagnostico.html")
def abre(endereco):
    vistos.clear(); fim.clear(); dados = tempfile.mkdtemp()
    p = subprocess.Popen([navegador, endereco], env={**os.environ, "XDG_DATA_HOME": dados, "LOCALAPPDATA": dados})
    fim.wait(40); time.sleep(1); p.terminate(); p.wait(20); shutil.rmtree(dados, ignore_errors=True)
    return {c: json.loads(v) for c, v in vistos if c in ("/saiu", "/fora")}
assert not os.path.exists(ao_lado), "já há uma página de diagnóstico ali"
with open(ao_lado, "w", encoding="utf-8") as f: f.write(DENTRO)
pasta = tempfile.mkdtemp()
try:
    r = abre("navegador://diagnostico/").get("/saiu")
    confere("a página abre pelo endereço digitado e mede", r, vistos)
    if r:
        m = r["medida"]; print("MEDIU " + json.dumps(m, ensure_ascii=False)); papeis = [p["papel"] for p in m["navegador"]["processos"]]
        confere("mediu a janela e as páginas", papeis.count("janela") == 1 and "pagina" in papeis and all(p["ram"] > 1 and p["nucleo"] is not None for p in m["navegador"]["processos"] if p["papel"] == "janela"), papeis)
        if os.name == "nt":
            confere("leu o PC", all(m["pc"][c] for c in ("windows", "ram_total", "processador", "nucleos", "dns", "disco_livre_gb")) and m["agora"]["ram_livre"], m)
        confere("a página continua no modo de sempre", r["modo"] == "CSS1Compat", r["modo"])
        q = r["quadro"]; confere("o quadro dos testes não mede nem lê nada", q.pop("objeto") == "undefined" and set(q.values()) == {"nada"}, r["quadro"])
        confere("ela não mexe nas configurações nem manda nada a outro endereço", r["configuracoes"] == r["fora"] == "nada" and "/escapou" not in [c for c, _ in vistos], r)
    arquivo = os.path.join(pasta, "fora.html")
    with open(arquivo, "w", encoding="utf-8") as f: f.write(FORA)
    for quem, endereco in ("site", f"http://a.localhost:{PORTA}/pagina"), ("arquivo", "file:///" + arquivo.replace("\\", "/").lstrip("/")):
        r = abre(endereco); v = r.get("/fora", {})
        confere(f"{quem} não abre a página nem mede nada", v.pop("objeto", "") == "undefined" and v and set(v.values()) == {"nada"} and "/saiu" not in r, (v, vistos))
finally:
    os.remove(ao_lado); shutil.rmtree(pasta, ignore_errors=True)
sys.exit(bool(falhas))
