/* Veka website: theme, menu, tabs, copy buttons, table of contents, and the counter example. */
(() => {
  "use strict";
  const $ = (s, r = document) => r.querySelector(s);
  const $$ = (s, r = document) => [...r.querySelectorAll(s)];

  // Theme.
  const systemTheme = matchMedia("(prefers-color-scheme: dark)");
  const themeToggle = $("[data-theme-toggle]");
  const root = document.documentElement;
  let selectedTheme;
  try { selectedTheme = localStorage.getItem("veka-theme"); } catch {}
  function applyTheme(theme) {
    root.dataset.theme = theme;
    themeToggle?.setAttribute("aria-pressed", String(theme === "dark"));
    $("meta[name=theme-color]").content = getComputedStyle(root).getPropertyValue("--bg").trim();
    document.dispatchEvent(new CustomEvent("veka-theme"));
  }
  applyTheme(root.dataset.theme);
  themeToggle?.addEventListener("click", () => {
    selectedTheme = root.dataset.theme === "light" ? "dark" : "light";
    try { localStorage.setItem("veka-theme", selectedTheme); } catch {}
    applyTheme(selectedTheme);
  });
  systemTheme.addEventListener("change", ({ matches }) => {
    if (selectedTheme !== "dark" && selectedTheme !== "light") applyTheme(matches ? "dark" : "light");
  });

  // Language: remember the choice.
  $$("[data-lang]").forEach((a) => a.addEventListener("click", () => {
    try { localStorage.setItem("veka-lang", a.dataset.lang); } catch {}
  }));

  // Menu and documentation sidebar on small screens.
  const menu = $("[data-menu]");
  if (menu) {
    const nav = $("#mainnav");
    const setOpen = (open) => {
      nav.classList.toggle("open", open);
      menu.setAttribute("aria-expanded", String(open));
      if (open) $("a", nav)?.focus();
    };
    menu.addEventListener("click", () => setOpen(!nav.classList.contains("open")));
    document.addEventListener("keydown", (event) => {
      if (!event.defaultPrevented && event.key === "Escape" && nav.classList.contains("open")) {
        setOpen(false);
        menu.focus();
      }
    });
    document.addEventListener("pointerdown", (event) => {
      if (!nav.contains(event.target) && !menu.contains(event.target)) setOpen(false);
    });
  }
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
        const next = {
          ArrowRight: tabs[(i + 1) % tabs.length], ArrowLeft: tabs[(i + tabs.length - 1) % tabs.length],
          Home: tabs[0], End: tabs[tabs.length - 1],
        }[e.key];
        if (next) {
          e.preventDefault();
          select(next);
        }
      });
    });
  });
  $$("[data-copy]").forEach((button) => {
    const label = $("span", button);
    const initial = label.textContent;
    const status = button.nextElementSibling;
    let timer;
    button.addEventListener("click", async () => {
      const code = $("code", button.closest("figure")).textContent;
      clearTimeout(timer);
      status.textContent = "";
      try {
        await navigator.clipboard.writeText(code);
        status.textContent = button.dataset.copied;
      } catch {
        status.textContent = button.dataset.copyFailed;
      }
      label.textContent = status.textContent;
      timer = setTimeout(() => { label.textContent = initial; }, 1800);
    });
  });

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

  const counter = $("[data-counter]");
  if (counter) {
    const output = $("output", counter);
    let value = 0;
    $("button", counter).addEventListener("click", () => { output.value = String(++value); });
    counter.hidden = false;
  }
})();
