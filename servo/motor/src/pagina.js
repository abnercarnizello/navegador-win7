// Completa o que o Servo 0.9 ainda não tem e as páginas usam: copiar com formatação e o aviso de impressão.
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
  window.print ??= () => alert("Este motor ainda não imprime. Copie o laudo e imprima pelo editor.");
})();
