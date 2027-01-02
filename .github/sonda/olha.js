// Guarda o que dá errado numa página, para sonda.py ler depois.
(() => {
  const r = window.__sonda = [], n = (t, e) => { if (r.length < 260 && !/^(abriu|abre|subiu|sobe) \\S*(storage|queues)/.test(t)) r.push(t + ": " + String(e?.stack || e?.message || e?.name || e).slice(0, 400)); try { window.name = "SONDA" + JSON.stringify(r); } catch {} };
  addEventListener("error", (e) => n(e.target === window ? "erro" : "não carregou", e.error || e.message || e.target?.src || e.target?.href), true);
  addEventListener("unhandledrejection", (e) => n("promessa", e.reason));
  for (const c of ["error", "warn"]) { const v = console[c]; console[c] = function (...a) { n("console." + c, a.map((x) => x?.stack || (typeof x === "object" ? JSON.stringify(x)?.slice(0, 200) : x)).join(" ")); return v.apply(this, a); }; }
  let passos = 0; const A = IDBTransaction.prototype.abort; IDBTransaction.prototype.abort = function () { n(`abort() ${passos}`, this.error ?? ""); return A.call(this); };
  const S = Storage.prototype.setItem; Storage.prototype.setItem = function (k, v) { if (/log_?out|reason|error|fail/i.test(k)) n(`guarda ${k}=${String(v).slice(0, 200)}`, new Error()); return S.call(this, k, v); };
  for (const c of ["log", "info"]) { const v = console[c]; console[c] = function (...a) { n("console." + c, a.join(" ").slice(0, 200)); return v.apply(this, a); }; }
  const T = IDBDatabase.prototype.transaction; IDBDatabase.prototype.transaction = function (...a) { const t = T.apply(this, a); t.addEventListener("abort", () => n(`transação abortada em ${this.name} ${a[0]}`, t.error)); return t; };
  for (const m of ["reload", "replace", "assign"]) try { const v = location[m]; n("dá para vigiar " + m, typeof v); } catch {}
  const W = Worker; window.Worker = class extends W { constructor(u, o) { super(u, o); n("worker", u); this.addEventListener("error", (e) => n("erro no worker", `${e.message} ${e.filename}:${e.lineno}`)); } };
  for (const [C, ms] of [[IDBTransaction, ["objectStore", "commit"]], [IDBFactory, ["open", "deleteDatabase"]], [IDBDatabase, ["transaction", "createObjectStore", "deleteObjectStore"]], [IDBObjectStore, ["put", "add", "get", "getAll", "delete", "clear", "openCursor", "createIndex", "deleteIndex", "index", "count", "getAllKeys", "openKeyCursor", "getKey"]], [IDBIndex, ["get", "getAll", "openCursor", "getKey", "count", "getAllKeys", "openKeyCursor"]]])
    for (const m of ms) { const v = C.prototype[m]; if (!v) { n("falta", C.name + "." + m); continue; }
      C.prototype[m] = function (...a) { try { const q = v.apply(this, a); const q0 = a.filter((x) => typeof x !== "object").join(",");
        if (m === "open" || m === "deleteDatabase") { n(`abre ${m} ${q0}`, ""); q.addEventListener("upgradeneeded", (e) => { n(`sobe ${q0} de ${e.oldVersion}`, ""); q.transaction.addEventListener("abort", () => n(`sobe aborta ${q0}`, q.transaction?.error)); q.transaction.addEventListener("complete", () => n(`subiu ${q0}`, "")); }); q.addEventListener("success", () => n(`abriu ${q0}`, "")); q.addEventListener("blocked", () => n(`preso ${q0}`, "")); }
        if (m === "createObjectStore" || m === "createIndex" || m === "deleteObjectStore" || m === "deleteIndex") passos++; q?.addEventListener?.("error", () => n(`idb ${C.name}.${m}(${this.name})`, q.error)); q?.addEventListener?.("abort", () => n(`idb aborta ${C.name}.${m}`, q.error)); return q; } catch (e) { n(`idb lança ${C.name}.${m}(${this.name}, ${typeof a[0]})`, e); throw e; } }; }
})();
