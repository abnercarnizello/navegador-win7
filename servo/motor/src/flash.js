(() => {
  // No navegador completo só vale na rede interna e nos sites escolhidos: dizer a todos que há Flash reconheceria quem navega.
  const sites = window.__flash_sites__, h = location.hostname;
  delete window.__flash_sites__;
  if (sites && (!h || h.includes(".")) && !/^(10\.|127\.|192\.168\.|172\.(1[6-9]|2\d|3[01])\.)|\.(local|lan|intranet|internal|corp)$/.test(h) &&
      !sites.some(s => h === s || h.endsWith("." + s))) return;
  // Flash: o Ruffle só é carregado se a página pergunta pelo Flash ou põe um SWF.
  let flash;
  const ligar = () => {
    if (flash) return;
    window.RufflePlayer ??= {};
    window.RufflePlayer.config = { publicPath: "flash:/", autoplay: "on", unmuteOverlay: "hidden", splashScreen: false, ...window.RufflePlayer.config };
    flash = document.createElement("script");
    flash.src = "flash:/ruffle.js";
    (document.head ?? document.documentElement).append(flash);
  };
  const TIPO = "application/x-shockwave-flash";
  const plugin = { name: "Shockwave Flash", description: "Shockwave Flash 32.0 r0", filename: "ruffle.js", length: 1 };
  const mime = plugin[0] = { type: TIPO, description: "Shockwave Flash", suffixes: "spl,swf", enabledPlugin: plugin };
  for (const [lista, nome, valor] of [["plugins", plugin.name, plugin], ["mimeTypes", TIPO, mime]]) {
    const original = navigator[lista];
    if (original) Object.defineProperty(Navigator.prototype, lista, { configurable: true, enumerable: true, get: () => new Proxy(original, {
      get(o, c) {
        if (c === nome) { ligar(); return valor; }
        const v = Reflect.get(o, c, o);
        return typeof v === "function" ? v.bind(o) : v;
      },
    }) });
  }
  const SWF = `embed[type="${TIPO}"],object[type="${TIPO}"],embed[src*=".swf" i],object[data*=".swf" i],object[classid$="D27CDB6E-AE6D-11cf-96B8-444553540000" i]`;
  const olho = new MutationObserver(rs => {
    for (const r of rs) for (const n of r.addedNodes)
      if (n.nodeType === 1 && (n.matches(SWF) || n.querySelector(SWF))) { olho.disconnect(); return ligar(); }
  });
  olho.observe(document, { childList: true, subtree: true });
})();
