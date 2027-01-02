"""Confere a privacidade do navegador com três sites de mentira neste computador. Uso: privacidade.py <navegador> [pasta de dados]
Abre o navegador, que passa sozinho pelas páginas, e diz o que cada site viu. Sai com 1 se algum reconheceu quem navega."""
import http.server, json, os, shutil, socket, struct, subprocess, sys, tempfile, threading, time

PORTA = 18850
vistos = []
fim = threading.Event()
QUADRO = """<script>
const antes = (() => { try { const a = localStorage.id ?? ""; localStorage.id = "L"; return a } catch (e) { return "negado" } })();
(async () => {
  const banco = await new Promise(r => { try { let novo = "ja"; const p = indexedDB.open("x"); p.onupgradeneeded = () => novo = "novo"; p.onsuccess = () => r(novo); p.onerror = () => r("negado") } catch (e) { r("negado") } });
  const w = new Worker(URL.createObjectURL(new Blob([`let novo = "ja"; try { const p = indexedDB.open("w"); p.onupgradeneeded = () => novo = "novo"; p.onsuccess = () => postMessage(novo); p.onerror = () => postMessage("negado") } catch (e) { postMessage("negado") }`])));
  const operario = await new Promise(r => { w.onmessage = e => r(e.data); w.onerror = () => r("erro") });
  const tinha = await caches.has("c"), cofre = await caches.open("c"); await cofre.put("/g?1", new Response("oi"));
  const cache = (tinha ? "ja" : "novo") + await (await caches.match("/g", { ignoreSearch: true })).text();
  await fetch("/diz?quem=quadro&cache=" + cache + "&guardado=" + antes + "&banco=" + banco + "&operario=" + operario + "&js=" + encodeURIComponent(document.cookie));
  const f = document.createElement("iframe"); f.sandbox = "allow-scripts";
  f.srcdoc = `<script>fetch("flash:/ruffle.js").then(r => r.text()).then(() => parent.postMessage("flash", "*"), () => parent.postMessage("nada", "*"))<\\/script>`;
  const flash = new Promise(r => onmessage = e => r(e.data)); document.body.append(f);
  await fetch("/diz?quem=flash&veio=" + await flash);
  parent.postMessage("pronto", "*");
})()</script>"""
def pagina(proxima):
    return f"""<title>teste</title><iframe src="http://b.localhost:{PORTA}/quadro"></iframe><canvas id=c width=200 height=40></canvas><style>@keyframes some {{ 0% {{ opacity: 0 }} }} #s {{ animation: some .2s .2s both }} #s.b {{ animation-delay: .19s }}</style><p id=s>surge</p><script>
setTimeout(() => s.className = "b", 100);
const x = c.getContext("2d"); x.font = "20px sans-serif"; x.fillText("Reconhece? ção", 5, 25); x.arc(150, 20, 15, 0, 5); x.stroke();
const gl = document.createElement("canvas").getContext("webgl"), d = gl?.getExtension("WEBGL_debug_renderer_info");
onmessage = async () => {{
  await new Promise(r => setTimeout(r, 700));
  // Máquina lenta ainda está no fim da animação. A que ficava escondida ficava em 0 para sempre.
  for (let i = 0; i < 50 && getComputedStyle(s).opacity !== "1"; i++) await new Promise(r => setTimeout(r, 100));
  await fetch("/diz?quem=pagina&surge=" + getComputedStyle(s).opacity + "&tela=" + [...c.toDataURL()].reduce((a, l) => (a * 31 + l.charCodeAt()) >>> 0, 0) + "&nucleos=" + navigator.hardwareConcurrency +
    "&video=" + encodeURIComponent(d ? gl.getParameter(d.UNMASKED_RENDERER_WEBGL) : "") + "&plugins=" + navigator.plugins.length);
  location = "{proxima}";
}}</script>"""
class Site(http.server.BaseHTTPRequestHandler):
    def log_message(s, *a): pass
    def do_GET(s):
        site = s.headers["Host"].split(".")[0]
        vistos.append({"site": site, "pedido": s.path, "cookie": s.headers.get("Cookie", ""), "gpc": s.headers.get("Sec-GPC"), "ua": s.headers.get("User-Agent"), "de": s.headers.get("Referer", "")})
        caminho = s.path.split("?")[0]
        corpo = {"/um": pagina(f"http://c.localhost:{PORTA}/dois?gclid=7&x=2&utm_source=y"), "/dois": pagina(f"http://a.localhost:{PORTA}/tres?conta=1"),
                 "/tres": pagina("/fim"), "/quadro": QUADRO}.get(caminho, "ok").encode()
        s.send_response(200); s.send_header("Content-Type", "text/html; charset=utf-8"); s.send_header("Content-Length", str(len(corpo)))
        s.send_header("Referrer-Policy", "unsafe-url")
        if caminho == "/quadro": s.send_header("Set-Cookie", "id=B; SameSite=None; Secure; Path=/; Max-Age=9999")
        if caminho in ("/um", "/tres"): s.send_header("Set-Cookie", "casa=A; Path=/; Max-Age=9999")
        s.end_headers(); s.wfile.write(corpo)
        if caminho == "/fim": fim.set()

servidor = http.server.ThreadingHTTPServer(("127.0.0.1", PORTA), Site)
threading.Thread(target=servidor.serve_forever, daemon=True).start()
telas = []
falhas = []
def confere(nome, ok, veio=""):
    print(("ok    " if ok else "FALHA ") + nome + ("" if ok else f": {veio}"))
    if not ok: falhas.append(nome)
for volta in (1, 2):
    vistos.clear(); fim.clear()
    dados = tempfile.mkdtemp()
    p = subprocess.Popen([sys.argv[1], f"http://a.localhost:{PORTA}/um"], env={**os.environ, "XDG_DATA_HOME": dados, "LOCALAPPDATA": dados})
    chegou = fim.wait(60); time.sleep(1); p.terminate(); p.wait(20); shutil.rmtree(dados, ignore_errors=True)
    confere(f"volta {volta}: passou pelas páginas", chegou, json.dumps(vistos)[-1500:])
    if not chegou: sys.exit(1)
    diz = lambda quem: [dict(q.split("=", 1) for q in v["pedido"].split("?")[1].split("&")) for v in vistos if v["pedido"].startswith(f"/diz?quem={quem}")]
    telas.append(diz("pagina")[0]["tela"])
quadros = [v["cookie"] for v in vistos if v["pedido"] == "/quadro"]
confere("o site de dentro não reconhece quem vem de outro site", quadros[:2] == ["", ""], quadros)
confere("no mesmo site, o de dentro continua funcionando", quadros[2:] == ["id=B"], quadros)
confere("o que ele guarda não passa de um site para outro, nem por worker", [(q["guardado"], q["banco"], q["operario"], q["cache"]) for q in diz("quadro")] == [("", "novo", "novo", "novooi")] * 2 + [("L", "ja", "ja", "jaoi")], diz("quadro"))
confere("o que surge com animação fica à vista, mesmo se ela muda no meio", [q["surge"] for q in diz("pagina")] == ["1"] * 3, diz("pagina"))
confere("o cookie da própria página continua", [v["cookie"] for v in vistos if v["pedido"].startswith("/tres")] == ["casa=A"])
confere("os códigos de rastreio saem do endereço", any(v["pedido"] == "/dois?x=2" for v in vistos), [v["pedido"] for v in vistos])
confere("outro site só sabe de que site se veio", all(v["de"] in ("", f"http://c.localhost:{PORTA}/") for v in vistos if v["pedido"].startswith("/tres")), [v["de"] for v in vistos])
confere("pede que não vendam os dados", all(v["gpc"] == "1" for v in vistos))
confere("diz ser o que muitos são", {v["ua"] for v in vistos} == {"Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:140.0) Gecko/20100101 Firefox/140.0"}, {v["ua"] for v in vistos})
confere("página sem endereço não alcança o Flash, que denunciaria o navegador", {q["veio"] for q in diz("flash")} == {"nada"}, diz("flash"))
d = diz("pagina")[1]
confere("núcleos e placa de vídeo são os de todos", d["nucleos"] in "24" and d["video"] in ("", "Intel(R)%20HD%20Graphics%2C%20or%20similar"), d)
confere("o desenho da tela muda de uma vez para outra", len(set(telas)) == 2, telas)

# WARP: um proxy de mentira no lugar do app da Cloudflare. Todo nome tem de chegar a ele sem passar pelo DNS.
pedidos = []
def atende(c):
    with c:
        le = lambda n: c.recv(n, socket.MSG_WAITALL)
        le(le(2)[1]); c.sendall(b"\5\0")
        if le(4)[3] != 3: pedidos.append("endereço em números"); return
        nome = le(le(1)[0]).decode(); porta = struct.unpack("!H", le(2))[0]; pedidos.append(f"{nome}:{porta}")
        if porta != PORTA: c.sendall(b"\5\5\0\1" + bytes(6)); return
        c.sendall(b"\5\0\0\1" + bytes(6))
        with socket.create_connection(("127.0.0.1", PORTA)) as s:
            def leva(de, para):
                try:
                    while b := de.recv(65536): para.sendall(b)
                except OSError: pass
                try: para.shutdown(1)
                except OSError: pass
            threading.Thread(target=leva, args=(s, c), daemon=True).start(); leva(c, s); time.sleep(.3)
def warp(s):
    while True:
        try: c, _ = s.accept()
        except OSError: return
        threading.Thread(target=atende, args=(c,), daemon=True).start()
def com_warp(ligado, site, espera):
    vistos.clear(); pedidos.clear(); fim.clear()
    s = socket.create_server(("127.0.0.1", 0)); porta = s.getsockname()[1]
    if ligado: threading.Thread(target=warp, args=(s,), daemon=True).start()
    else: s.close()
    dados = tempfile.mkdtemp()
    for pasta in ("navegador", "Navegador"):
        os.makedirs(f"{dados}/{pasta}", exist_ok=True)
        with open(f"{dados}/{pasta}/settings.json", "w") as f: json.dump({"warp": porta}, f)
    p = subprocess.Popen([sys.argv[1], f"http://{site}:{PORTA}/fim"], env={**os.environ, "XDG_DATA_HOME": dados, "LOCALAPPDATA": dados})
    fim.wait(25 if espera else 12); time.sleep(1); p.terminate(); p.wait(20); s.close(); shutil.rmtree(dados, ignore_errors=True)
com_warp(True, "loja.example", True)
confere("com o WARP, a página passa por ele, e o nome também", f"loja.example:{PORTA}" in pedidos and fim.is_set(), pedidos)
com_warp(False, "loja.example", False)
confere("com o WARP caído, nada sai por fora", not vistos, vistos)
com_warp(False, "a.localhost", True)
confere("com o WARP caído, o que é deste computador abre", fim.is_set(), vistos)
# Os geradores são páginas salvas no computador, e guardam os textos prontos em localStorage. De lá se vai para um site por link.
pasta = tempfile.mkdtemp(); arquivo = os.path.join(pasta, "gerador.html")
with open(arquivo, "w") as f: f.write("<script>const antes = localStorage.g ?? ''; localStorage.g = 'G'; location = 'http://a.localhost:%d/guardado?' + antes</script>" % PORTA)
for vez in (1, 2):
    vistos.clear()
    p = subprocess.Popen([sys.argv[1], "file:///" + arquivo.replace("\\", "/").lstrip("/")], env={**os.environ, "XDG_DATA_HOME": pasta, "LOCALAPPDATA": pasta})
    for _ in range(40):
        time.sleep(.5)
        if any(v["pedido"].startswith("/guardado") for v in vistos): break
    time.sleep(3); p.terminate(); p.wait(20)
confere("o que um gerador guarda fica de uma vez para outra", [v["pedido"] for v in vistos if v["pedido"].startswith("/guardado")] == ["/guardado?G"], vistos)
confere("o site não fica sabendo que se veio de um arquivo", all("file:" not in v["de"] for v in vistos), vistos)
shutil.rmtree(pasta, ignore_errors=True)
sys.exit(bool(falhas))
