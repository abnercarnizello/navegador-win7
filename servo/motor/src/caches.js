// navegador-win7: a Cache API, sobre o IndexedDB, que o motor já separa por site. O WhatsApp Web não abre sem ela.
// shortcut: só em páginas, não em workers, e não guarda resposta opaca; passar para o motor se algum site precisar.
(() => {
  if (!isSecureContext || "caches" in self || !self.indexedDB) return;
  const BANCO = "navegador-caches", { open: abre, databases } = IDBFactory.prototype;
  let aberto;
  const banco = () => aberto ??= new Promise((sim, nao) => {
    const q = abre.call(indexedDB, BANCO, 1);
    q.onupgradeneeded = () => {
      q.result.createObjectStore("caches", { autoIncrement: true }).createIndex("nome", "nome", { unique: true });
      q.result.createObjectStore("itens", { autoIncrement: true }).createIndex("cache", "cache");
      q.result.createObjectStore("corpos");
    };
    q.onsuccess = () => { q.result.onversionchange = () => { q.result.close(); aberto = undefined; }; sim(q.result); };
    q.onerror = () => { aberto = undefined; nao(new DOMException("Não deu para abrir o cache.", "UnknownError")); };
  });
  const dado = (q) => new Promise((sim, nao) => { q.onsuccess = () => sim(q.result); q.onerror = () => nao(q.error); });
  const fim = (t) => new Promise((sim, nao) => { t.oncomplete = () => sim(); t.onabort = t.onerror = () => nao(t.error); });
  const LOJAS = ["caches", "itens", "corpos"];
  const idDe = async (nome, db) => dado(db.transaction("caches").objectStore("caches").index("nome").getKey(nome));
  const pedido = (r, o) => r instanceof Request ? (r.method === "GET" || o?.ignoreMethod ? r : null) : new Request(r);
  const semBusca = (u, o) => { u = new URL(u); u.hash = ""; if (o?.ignoreSearch) u.search = ""; return u.href; };
  const combina = (i, r, o) => {
    if (semBusca(i.url, o) !== semBusca(r.url, o)) return false;
    const varia = !o?.ignoreVary && i.cabecalhos.find(([k]) => k.toLowerCase() === "vary")?.[1];
    return !varia || varia.split(",").every((k) => (k = k.trim()) !== "*" && (i.pedido.find(([n]) => n.toLowerCase() === k.toLowerCase())?.[1] ?? null) === r.headers.get(k));
  };
  const monta = (i, corpo) => {
    const r = new Response([101, 204, 205, 304].includes(i.status) ? null : corpo, { status: i.status, statusText: i.texto, headers: i.cabecalhos });
    Object.defineProperties(r, { url: { value: i.endereco }, type: { value: i.tipo }, redirected: { value: i.desviada } });
    return r;
  };
  const chave = Symbol();
  class Cache {
    #id;
    constructor(c, id) { if (c !== chave) throw new TypeError("Illegal constructor"); this.#id = id; }
    async #acha(r, o) {
      const db = await banco(), loja = db.transaction("itens").objectStore("itens").index("cache");
      const [chaves, itens] = await Promise.all([dado(loja.getAllKeys(this.#id)), dado(loja.getAll(this.#id))]);
      const p = r === undefined ? undefined : pedido(r, o);
      return itens.map((i, n) => [chaves[n], i]).filter(([, i]) => p === undefined || (p && combina(i, p, o)));
    }
    async #corpo(k) { return dado((await banco()).transaction("corpos").objectStore("corpos").get(k)); }
    async match(r, o) { const [a] = await this.#acha(r, o); return a && monta(a[1], await this.#corpo(a[0])); }
    async matchAll(r, o) { return Promise.all((await this.#acha(r, o)).map(async ([k, i]) => monta(i, await this.#corpo(k)))); }
    async keys(r, o) { return (await this.#acha(r, o)).map(([, i]) => new Request(i.url, { headers: i.pedido })); }
    async delete(r, o) {
      const achados = await this.#acha(r, o), t = (await banco()).transaction(["itens", "corpos"], "readwrite");
      for (const [k] of achados) { t.objectStore("itens").delete(k); t.objectStore("corpos").delete(k); }
      await fim(t); return achados.length > 0;
    }
    async put(r, resposta) {
      const p = pedido(r);
      if (!p || !/^https?:/.test(p.url)) throw new TypeError("Só pedidos GET por HTTP vão para o cache.");
      if (resposta.status === 206 || resposta.type === "opaque" || (resposta.headers.get("vary") ?? "").split(",").some((v) => v.trim() === "*")) throw new TypeError("Esta resposta não pode ir para o cache.");
      if (resposta.bodyUsed) throw new TypeError("A resposta já foi lida.");
      const corpo = await resposta.arrayBuffer();
      const item = { cache: this.#id, url: p.url, pedido: [...p.headers], status: resposta.status, texto: resposta.statusText, cabecalhos: [...resposta.headers], endereco: resposta.url, tipo: resposta.type, desviada: resposta.redirected };
      const velhos = await this.#acha(p), t = (await banco()).transaction(["itens", "corpos"], "readwrite");
      for (const [k] of velhos) { t.objectStore("itens").delete(k); t.objectStore("corpos").delete(k); }
      t.objectStore("itens").add(item).onsuccess = (e) => t.objectStore("corpos").put(corpo, e.target.result);
      await fim(t);
    }
    async add(r) { return this.addAll([r]); }
    async addAll(rs) {
      const pares = await Promise.all([...rs].map(async (r) => { const p = new Request(r), q = await fetch(p.clone()); if (!q.ok) throw new TypeError("A resposta não foi boa."); return [p, q]; }));
      for (const [p, q] of pares) await this.put(p, q);
    }
  }
  class CacheStorage {
    constructor(c) { if (c !== chave) throw new TypeError("Illegal constructor"); }
    async open(nome) {
      nome = String(nome); const db = await banco(), t = db.transaction("caches", "readwrite"), loja = t.objectStore("caches");
      const id = await new Promise((sim, nao) => { loja.index("nome").getKey(nome).onsuccess = (e) => e.target.result !== undefined ? sim(e.target.result) : loja.add({ nome }).onsuccess = (e) => sim(e.target.result); t.onabort = () => nao(t.error); });
      return new Cache(chave, id);
    }
    async has(nome) { return await idDe(String(nome), await banco()) !== undefined; }
    async keys() { return (await dado((await banco()).transaction("caches").objectStore("caches").getAll())).map((c) => c.nome); }
    async delete(nome) {
      const db = await banco(), id = await idDe(String(nome), db); if (id === undefined) return false;
      const t = db.transaction(LOJAS, "readwrite"); t.objectStore("caches").delete(id);
      t.objectStore("itens").index("cache").getAllKeys(id).onsuccess = (e) => { for (const k of e.target.result) { t.objectStore("itens").delete(k); t.objectStore("corpos").delete(k); } };
      await fim(t); return true;
    }
    async match(r, o) { for (const nome of o?.cacheName !== undefined ? [o.cacheName] : await this.keys()) if (await this.has(nome)) { const a = await (await this.open(nome)).match(r, o); if (a) return a; } }
  }
  for (const C of [Cache, CacheStorage]) { Object.defineProperty(C.prototype, Symbol.toStringTag, { value: C.name, configurable: true }); Object.defineProperty(self, C.name, { value: C, writable: true, configurable: true }); }
  const caches = new CacheStorage(chave);
  Object.defineProperty(self, "caches", { get: () => caches, enumerable: true, configurable: true });
  if (databases) IDBFactory.prototype.databases = async function () { return (await databases.call(this)).filter((d) => d.name !== BANCO); };
})();
