/* Veka website: theme, menu, tabs, copy buttons, search, table of contents, downloads, hero waves. */
(() => {
  "use strict";
  const $ = (s, r = document) => r.querySelector(s);
  const $$ = (s, r = document) => [...r.querySelectorAll(s)];
  const script = document.currentScript;
  const root = script.dataset.root || "";

  // Theme.
  $$("[data-theme-toggle]").forEach((b) => b.addEventListener("click", () => {
    const next = document.documentElement.dataset.theme === "light" ? "dark" : "light";
    document.documentElement.dataset.theme = next;
    try { localStorage.setItem("veka-theme", next); } catch {}
    document.dispatchEvent(new CustomEvent("veka-theme"));
  }));

  // Language: remember the choice.
  $$("[data-lang]").forEach((a) => a.addEventListener("click", () => {
    try { localStorage.setItem("veka-lang", a.dataset.lang); } catch {}
  }));

  // Menu and documentation sidebar on small screens.
  const menu = $("[data-menu]");
  if (menu) menu.addEventListener("click", () => {
    const open = $("#mainnav").classList.toggle("open");
    menu.setAttribute("aria-expanded", String(open));
  });
  const side = $("[data-side-toggle]");
  if (side) side.addEventListener("click", () => {
    const open = side.parentElement.classList.toggle("open");
    side.setAttribute("aria-expanded", String(open));
  });

  // Code tabs (arrow keys move between tabs) and copy buttons.
  $$("[data-tabs]").forEach((box) => {
    const tabs = $$("[role=tab]", box);
    const select = (tab) => {
      tabs.forEach((t) => {
        const on = t === tab;
        t.setAttribute("aria-selected", String(on));
        t.tabIndex = on ? 0 : -1;
        $("#" + t.getAttribute("aria-controls"), box).hidden = !on;
      });
      tab.focus();
    };
    tabs.forEach((t, i) => {
      t.addEventListener("click", () => select(t));
      t.addEventListener("keydown", (e) => {
        if (e.key === "ArrowRight") select(tabs[(i + 1) % tabs.length]);
        if (e.key === "ArrowLeft") select(tabs[(i + tabs.length - 1) % tabs.length]);
      });
    });
  });
  $$("[data-copy]").forEach((b) => b.addEventListener("click", async () => {
    const code = b.closest("figure").querySelector("code").textContent;
    const label = b.textContent;
    try { await navigator.clipboard.writeText(code); b.textContent = "✓"; } catch { b.textContent = "×"; }
    setTimeout(() => (b.textContent = label), 1400);
  }));

  // Table of contents: highlight the section being read.
  const links = $$(".toc a");
  if (links.length && "IntersectionObserver" in window) {
    const byId = new Map(links.map((a) => [a.hash.slice(1), a]));
    const seen = new Set();
    const io = new IntersectionObserver((entries) => {
      entries.forEach((e) => (e.isIntersecting ? seen.add(e.target.id) : seen.delete(e.target.id)));
      const first = [...byId.keys()].find((id) => seen.has(id));
      if (first) links.forEach((a) => a.classList.toggle("on", a.hash.slice(1) === first));
    }, { rootMargin: "-80px 0px -65% 0px" });
    byId.forEach((_, id) => { const h = document.getElementById(id); if (h) io.observe(h); });
  }

  // Search.
  const box = $("#search");
  const input = $("#search-input");
  const list = $("#search-results");
  let index = null;
  const norm = (s) => s.normalize("NFD").replace(/[̀-ͯ]/g, "").toLowerCase();
  const searchBase = new URL(script.dataset.search, location.href);
  async function load() {
    if (index) return;
    try { index = (await (await fetch(searchBase)).json()).map((e) => ({ ...e, n: norm(e.t), nx: norm(e.x), ns: norm(e.s) })); }
    catch { index = []; }
  }
  function show(query) {
    const terms = norm(query).split(/\s+/).filter(Boolean);
    list.replaceChildren();
    if (!terms.length) return;
    const hits = (index || []).map((e) => {
      let score = 0;
      for (const t of terms) {
        if (e.n.includes(t)) score += 10 + (e.n.startsWith(t) ? 5 : 0);
        else if (e.ns.includes(t)) score += 2;
        else if (e.nx.includes(t)) score += 1;
        else return { e, score: 0 };
      }
      return { e, score };
    }).filter((h) => h.score).sort((a, b) => b.score - a.score).slice(0, 8);
    if (!hits.length) {
      const li = document.createElement("li");
      li.className = "none"; li.textContent = list.dataset.empty; list.append(li);
      return;
    }
    hits.forEach(({ e }, i) => {
      const li = document.createElement("li");
      const a = document.createElement("a");
      a.href = new URL(e.u, searchBase).href;
      if (i === 0) a.className = "on";
      a.textContent = e.t;
      const small = document.createElement("small");
      small.textContent = e.s;
      a.append(small); li.append(a); list.append(li);
    });
  }
  function openSearch() { if (!box) return; box.hidden = false; input.value = ""; list.replaceChildren(); input.focus(); load().then(() => show(input.value)); }
  function closeSearch() { if (box) box.hidden = true; }
  if (box) {
    $$("[data-search-open]").forEach((b) => b.addEventListener("click", openSearch));
    input.addEventListener("input", () => show(input.value));
    box.addEventListener("click", (e) => { if (e.target === box) closeSearch(); });
    input.addEventListener("keydown", (e) => {
      const items = $$("a", list);
      const at = items.findIndex((a) => a.classList.contains("on"));
      if (e.key === "ArrowDown" || e.key === "ArrowUp") {
        e.preventDefault();
        if (!items.length) return;
        items[at]?.classList.remove("on");
        const next = (at + (e.key === "ArrowDown" ? 1 : items.length - 1)) % items.length;
        items[next].classList.add("on"); items[next].scrollIntoView({ block: "nearest" });
      } else if (e.key === "Enter" && items[at]) location.href = items[at].href;
    });
    document.addEventListener("keydown", (e) => {
      if (e.key === "Escape") closeSearch();
      const typing = /^(INPUT|TEXTAREA|SELECT)$/.test(document.activeElement.tagName);
      if ((e.key === "/" && !typing) || ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k")) { e.preventDefault(); openSearch(); }
    });
  }

  // Downloads: the latest stable and beta Releases, read from the public GitHub API.
  const rel = $("#releases");
  if (rel) renderReleases(rel);
  async function renderReleases(el) {
    const d = el.dataset;
    const fail = () => {
      el.replaceChildren(Object.assign(document.createElement("p"), { className: "muted" }));
      el.firstChild.append(d.failed + " ");
      const a = Object.assign(document.createElement("a"), { href: d.page, textContent: d.all });
      el.firstChild.append(a);
    };
    let releases;
    try {
      const res = await fetch(d.api, { headers: { Accept: "application/vnd.github+json" } });
      if (!res.ok) throw new Error(res.status);
      releases = (await res.json()).filter((r) => !r.draft);
    } catch { return fail(); }
    const stable = releases.find((r) => !r.prerelease);
    const beta = releases.find((r) => r.prerelease);
    el.replaceChildren();
    const kind = (asset) => (/\.exe$/i.test(asset.name) ? d.windows : /\.dmg$/i.test(asset.name) ? d.macos : null);
    const size = (n) => (n > 1048576 ? (n / 1048576).toFixed(1) + " MB" : Math.round(n / 1024) + " KB");
    const card = (r, title, text) => {
      const c = document.createElement("section");
      c.className = "rel glass";
      const h = document.createElement("h2");
      h.append(title + " ");
      const v = document.createElement("span");
      v.className = "ver"; v.textContent = r ? r.name || r.tag_name : "";
      h.append(v);
      const p = document.createElement("p");
      p.textContent = r ? text : d.none;
      c.append(h, p);
      if (r) {
        const ul = document.createElement("ul");
        r.assets.filter(kind).forEach((a) => {
          const li = document.createElement("li");
          const link = document.createElement("a");
          link.href = a.browser_download_url;
          link.append(kind(a));
          const s = document.createElement("small");
          s.textContent = a.name + " · " + size(a.size);
          link.append(s); li.append(link); ul.append(li);
        });
        c.append(ul);
        const links = document.createElement("div");
        links.className = "links";
        const notes = Object.assign(document.createElement("a"), { href: r.html_url, textContent: d.notes });
        const all = Object.assign(document.createElement("a"), { href: d.page, textContent: d.all });
        links.append(notes, all); c.append(links);
      }
      return c;
    };
    el.append(card(stable, d.stable, d.stableText), card(beta, d.beta, d.betaText));
  }

  // Hero: the Abstract Waves material in WebGL.
  const hero = $("[data-hero]");
  if (hero) {
    const s = document.createElement("script");
    s.src = root + "assets/js/waves.js";
    s.dataset.root = root;
    document.head.append(s);
  }
})();
