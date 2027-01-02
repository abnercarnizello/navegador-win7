// As regras de quem está invisível por animação.
(() => { const o = []; for (const e of document.querySelectorAll("body *")) { const s = getComputedStyle(e); if (s.animationName === "none") continue;
  o.push("## " + e.tagName + " ." + e.className + " op=" + s.opacity); for (const k of ["name", "duration", "delay", "fillMode", "iterationCount", "direction", "timingFunction", "playState"]) o.push(k + "=" + s["animation" + k[0].toUpperCase() + k.slice(1)]);
  o.push("style=" + e.getAttribute("style"), "animações=" + e.getAnimations?.().length);
  for (const f of document.styleSheets) { let r; try { r = f.cssRules; } catch { o.push("folha fechada " + f.href); continue; } const ve = (rs) => { for (const x of rs) { if (x.selectorText && e.matches(x.selectorText)) o.push(x.cssText.slice(0, 300)); else if (x.type === 7 && s.animationName.includes(x.name)) o.push(x.cssText.slice(0, 400)); else if (x.cssRules && x.type !== 7) ve(x.cssRules); } }; ve(r); } }
  return o.join("\n").slice(0, 5500); })()
