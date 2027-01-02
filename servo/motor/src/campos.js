(() => {
  // Calendário do campo de data: o Servo só deixa digitar.
  const MESES = ["janeiro", "fevereiro", "março", "abril", "maio", "junho", "julho", "agosto", "setembro", "outubro", "novembro", "dezembro"];
  const iso = (a, m, d) => new Date(Date.UTC(a, m, d)).toISOString().slice(0, 10);
  let caixa, campo;
  const fecha = () => { caixa?.remove(); caixa = campo = undefined; };
  const abre = alvo => {
    fecha();
    campo = alvo;
    const agora = new Date(), hoje = iso(agora.getFullYear(), agora.getMonth(), agora.getDate()), onde = alvo.getBoundingClientRect();
    let [ano, mes] = (alvo.value || hoje).split("-").map(Number);
    caixa = document.createElement("div");
    const raiz = caixa.attachShadow({ mode: "closed" });
    const el = (tipo, texto, classe) => { const e = document.createElement(tipo); e.textContent = texto; if (classe) e.className = classe; return e; };
    const escolhe = valor => {
      const c = campo;
      fecha();
      c.focus();
      if (c.value === valor) return;
      c.value = valor;
      for (const t of ["input", "change"]) c.dispatchEvent(new Event(t, { bubbles: true, composed: t === "input" }));
    };
    const estilo = `:host{all:initial;position:fixed;z-index:2147483647}
      div.c{font:13px "Segoe UI",sans-serif;color:#222;background:#fff;border:1px solid #aaa;border-radius:6px;box-shadow:0 4px 14px #0004;padding:8px;width:226px}
      .t,.p{display:flex;justify-content:space-between;align-items:center}.g{display:grid;grid-template-columns:repeat(7,1fr);margin:6px 0;text-align:center}
      button{font:inherit;color:inherit;border:0;background:none;padding:5px 0;border-radius:4px;cursor:pointer}.t button,.p button{padding:5px 9px}
      button:hover{background:#e8f0fe}button:disabled{color:#bbb;background:none}.s{color:#777;padding:3px 0}.h{font-weight:700}.v{background:#1f6feb!important;color:#fff}`;
    const corpo = el("div", "", "c");
    raiz.append(corpo);
    // Assim a página que proíbe estilos de fora (CSP) não estraga o calendário.
    const folha = new CSSStyleSheet();
    folha.replaceSync(estilo);
    raiz.adoptedStyleSheets = [folha];
    const desenha = () => {
      const topo = el("div", "", "t"), grade = el("div", "", "g"), pe = el("div", "", "p");
      const anda = (texto, meses, nome) => { const b = el("button", texto); b.title = nome; b.onclick = () => { const d = new Date(Date.UTC(ano, mes - 1 + meses, 1)); ano = d.getUTCFullYear(); mes = d.getUTCMonth() + 1; desenha(); }; return b; };
      topo.append(anda("«", -12, "Ano anterior"), anda("‹", -1, "Mês anterior"), el("span", `${MESES[mes - 1]} de ${ano}`), anda("›", 1, "Próximo mês"), anda("»", 12, "Próximo ano"));
      for (const s of "DSTQQSS") grade.append(el("span", s, "s"));
      const primeiro = new Date(Date.UTC(ano, mes - 1, 1)).getUTCDay(), dias = new Date(Date.UTC(ano, mes, 0)).getUTCDate();
      for (let i = 0; i < primeiro; i++) grade.append(el("span", ""));
      for (let d = 1; d <= dias; d++) {
        const valor = iso(ano, mes - 1, d), b = el("button", d, valor === alvo.value ? "v" : valor === hoje ? "h" : "");
        b.disabled = !!(alvo.min && valor < alvo.min || alvo.max && valor > alvo.max);
        b.onclick = () => escolhe(valor);
        grade.append(b);
      }
      const limpa = el("button", "Limpar"), eHoje = el("button", "Hoje");
      limpa.onclick = () => escolhe(""); eHoje.onclick = () => escolhe(hoje);
      pe.append(limpa, eHoje);
      corpo.replaceChildren(topo, grade, pe);
    };
    desenha();
    // Apertar nele não tira o cursor do campo.
    caixa.onmousedown = e => e.preventDefault();
    // Dentro de um <dialog> aberto, só o que está nele fica por cima.
    (alvo.closest("dialog") ?? document.documentElement).append(caixa);
    const alto = corpo.offsetHeight || 240;
    caixa.style.left = Math.max(0, Math.min(onde.left, innerWidth - 246)) + "px";
    caixa.style.top = (onde.bottom + alto > innerHeight && onde.top > alto ? onde.top - alto - 2 : onde.bottom + 2) + "px";
  };
  const data = e => { const a = e.composedPath()[0]; return e.isTrusted && a instanceof HTMLInputElement && a.type === "date" && !a.readOnly && !a.disabled ? a : undefined; };
  addEventListener("click", e => { const a = data(e); if (a && a !== campo) abre(a); }, true);
  addEventListener("mousedown", e => { if (caixa && !e.composedPath().includes(caixa) && e.composedPath()[0] !== campo) fecha(); }, true);
  addEventListener("keydown", e => {
    if (caixa && ["Escape", "Tab", "Enter"].includes(e.key)) { if (e.key === "Escape") e.stopPropagation(); fecha(); }
    else if (e.key === "ArrowDown" && e.altKey) { const a = data(e); if (a) { e.preventDefault(); abre(a); } }
    else if (caixa && e.key.length === 1) fecha();
  }, true);
  addEventListener("blur", () => caixa && fecha());
  addEventListener("scroll", () => caixa && fecha(), true);
})();
