/* Veka website: theme, menu, tabs, copy buttons, table of contents, downloads, hero waves. */
(() => {
  "use strict";
  const $ = (s, r = document) => r.querySelector(s);
  const $$ = (s, r = document) => [...r.querySelectorAll(s)];
  const script = document.currentScript;
  const root = script.dataset.root || "";

  // Theme.
  $$("[data-theme-toggle]").forEach((button) => {
    button.setAttribute("aria-pressed", String(document.documentElement.dataset.theme === "dark"));
    button.addEventListener("click", () => {
      const next = document.documentElement.dataset.theme === "light" ? "dark" : "light";
      document.documentElement.dataset.theme = next;
      button.setAttribute("aria-pressed", String(next === "dark"));
      try { localStorage.setItem("veka-theme", next); } catch {}
      document.dispatchEvent(new CustomEvent("veka-theme"));
    });
  });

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

  // Keep the current section visible on both layouts, even between headings.
  const tocLinks = $$(".toc a");
  if (tocLinks.length) {
    const ids = [...new Set(tocLinks.map((a) => a.hash.slice(1)))];
    const headings = ids.map((id) => document.getElementById(id)).filter(Boolean);
    let current, frame;
    function updateToc() {
      frame = null;
      const root = document.documentElement;
      const readingLine = parseFloat(getComputedStyle(root).scrollPaddingTop) + 2;
      // Short final sections may reach the end of the document before reaching the reading line.
      const atEnd = scrollY > 0 && scrollY + innerHeight >= root.scrollHeight - 2;
      const linked = atEnd && headings.find((h) => {
        const top = h.getBoundingClientRect().top;
        return "#" + h.id === location.hash && top >= 0 && top < innerHeight;
      });
      const cutoff = atEnd ? innerHeight : readingLine;
      const section = (linked || headings.findLast((h) => h.getBoundingClientRect().top <= cutoff))?.id;
      if (section === current) return;
      current = section;
      tocLinks.forEach((a) => {
        if (section && a.hash === "#" + section) a.setAttribute("aria-current", "location");
        else a.removeAttribute("aria-current");
      });
    }
    function scheduleToc() {
      if (frame == null) frame = requestAnimationFrame(updateToc);
    }
    for (const event of ["scroll", "resize", "hashchange", "pageshow"]) {
      window.addEventListener(event, scheduleToc, { passive: true });
    }
    const inlineToc = $(".toc-inline");
    inlineToc?.addEventListener("click", (event) => {
      const link = event.target.closest("a");
      if (!link || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
      inlineToc.open = false;
      const heading = document.getElementById(link.hash.slice(1));
      if (heading) {
        heading.tabIndex = -1;
        heading.focus({ preventScroll: true });
      }
      scheduleToc();
    });
    scheduleToc();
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
