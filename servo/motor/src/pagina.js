// Completa o que o Servo 0.9 ainda não tem e as páginas usam: copiar com formatação, baixar arquivo, guardar dados numa
// página do disco e o aviso de impressão.
(() => {
  const M = "\u0001html\u0001"; // o motor separa por esta marca e põe os dois formatos na área de transferência
  const area = navigator.clipboard;
  if (area) {
    const enviar = (html, texto) => area.writeText(html ? M + html + M + texto : texto);
    const ler = async (item, tipo) => item.types.includes(tipo) ? (await item.getType(tipo)).text() : "";
    area.write ??= async itens => {
      for (const i of itens) await enviar(await ler(i, "text/html"), await ler(i, "text/plain"));
    };
    const selecao = () => {
      const s = getSelection();
      if (!s || s.isCollapsed || !s.rangeCount) return null;
      const d = document.createElement("div");
      d.append(s.getRangeAt(0).cloneContents());
      return [d.innerHTML, s.toString()];
    };
    const emCampo = () => /^(INPUT|TEXTAREA)$/.test(document.activeElement?.tagName);
    // Ctrl+C: o Servo só leva texto simples. Roda depois dos ouvintes da página.
    addEventListener("copy", e => {
      if (e.defaultPrevented) {
        const d = e.clipboardData;
        if (d?.types.length) enviar(d.getData("text/html"), d.getData("text/plain"));
      } else if (!emCampo()) {
        const s = selecao();
        if (s) { e.preventDefault(); enviar(...s); }
      }
    });
    Document.prototype.execCommand ??= function (comando) {
      if (String(comando).toLowerCase() !== "copy") return false;
      const antes = !!selecao();
      const e = new ClipboardEvent("copy", { clipboardData: new DataTransfer(), bubbles: true, cancelable: true });
      (this.activeElement ?? this).dispatchEvent(e);
      return e.defaultPrevented || antes;
    };
  }
  // Baixar: o Servo ignora o atributo download e troca a página pelo arquivo.
  const pedir = prompt.bind(window), blobs = new Map();
  Object.defineProperty(HTMLAnchorElement.prototype, "download", { configurable: true,
    get() { return this.getAttribute("download") ?? ""; }, set(v) { this.setAttribute("download", v); } });
  const criar = URL.createObjectURL, soltar = URL.revokeObjectURL;
  URL.createObjectURL = b => { const u = criar.call(URL, b); blobs.set(u, b); return u; };
  URL.revokeObjectURL = u => { blobs.delete(u); soltar.call(URL, u); };
  const baixar = async a => {
    const nome = a.download || decodeURIComponent(a.pathname.split("/").pop());
    try {
      const b = blobs.get(a.href) ?? await (await fetch(a.href)).blob();
      const hex = Array.from(new Uint8Array(await b.arrayBuffer()), x => x.toString(16).padStart(2, "0")).join("");
      pedir("\u0001baixa\u0001" + nome + "\u0001" + hex);
    } catch (e) { alert("Não consegui baixar " + nome + ": " + e); }
  };
  addEventListener("click", e => {
    const a = e.target.closest?.("a[download]");
    if (a?.href && !e.defaultPrevented) { e.preventDefault(); baixar(a); }
  });
  const clicar = HTMLElement.prototype.click;
  HTMLAnchorElement.prototype.click = function () { // solto da página, o clique não chega ao ouvinte acima
    this.hasAttribute("download") && !this.isConnected ? baixar(this) : clicar.call(this);
  };
  // O Servo nega localStorage a file://. Um arquivo no perfil faz o papel, como no Chromium.
  if (location.protocol === "file:") {
    const g = new Map(Object.entries(JSON.parse(pedir("\u0001le\u0001") || "{}")));
    const gravar = () => {
      if (pedir("\u0001guarda\u0001" + JSON.stringify(Object.fromEntries(g))) === null) throw Error("Não consegui guardar");
    };
    Object.defineProperty(window, "localStorage", { configurable: true, value: {
      get length() { return g.size; },
      key: n => [...g.keys()][n] ?? null,
      getItem: c => g.get(String(c)) ?? null,
      setItem(c, v) { g.set(String(c), String(v)); gravar(); },
      removeItem(c) { if (g.delete(String(c))) gravar(); },
      clear() { g.clear(); gravar(); },
    } });
  }
  window.print ??= () => alert("Este motor ainda não imprime. Copie o laudo e imprima pelo editor.");
})();
