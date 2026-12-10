/* Search the localized static index and link directly to matching headings. */
(() => {
  "use strict";
  const dialog = document.querySelector("#search");
  const input = dialog.querySelector("#search-input");
  const results = dialog.querySelector("#search-results");
  const status = dialog.querySelector("[data-search-status]");
  const retry = dialog.querySelector("[data-search-retry]");
  const filters = [...dialog.querySelectorAll("[data-search-scope]")];
  const indexUrl = new URL(document.currentScript.dataset.index, document.baseURI);
  const shortcuts = [
    "docs/start/index.html",
    "docs/reference/index.html",
    "design/principles.html",
    "design/forms-and-feedback.html",
    "docs/troubleshooting/index.html",
  ];

  let index, pending, opener;
  let failed = false;
  let scope = "";

  function normalize(value = "") {
    return value.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase()
      .replaceAll("œ", "oe").replaceAll("æ", "ae")
      .replace(/[^\p{L}\p{N}+#]+/gu, " ").trim();
  }

  function match(field, term) {
    if ((" " + field + " ").includes(" " + term + " ")) return 3;
    if ((" " + field).includes(" " + term)) return 2;
    return field.includes(term) ? 1 : 0;
  }

  function rank(page, heading, phrase, terms) {
    const title = heading?.normalized || page.title;
    let score = title === phrase ? 24 : title.includes(phrase) ? 12 : 0;
    let matchedHeading = false;
    for (const term of terms) {
      const titleScore = match(page.title, term) * 6;
      const contextScore = heading ? match(heading.normalized, term) * 5
        : Math.max(match(page.summaryText, term) * 3, match(page.body, term));
      if (titleScore === 0 && contextScore === 0) return 0;
      matchedHeading ||= contextScore > 0;
      score += Math.max(titleScore, contextScore);
    }
    return heading && !matchedHeading ? 0 : score;
  }

  function find(phrase) {
    const terms = [...new Set(phrase.split(" "))];
    return index.filter((page) => !scope || page.section === scope).map((page) => {
      let score = rank(page, undefined, phrase, terms);
      let destination;
      for (const heading of page.headings) {
        const headingScore = rank(page, heading, phrase, terms);
        if (headingScore > score) {
          score = headingScore;
          destination = heading;
        }
      }
      return { page, heading: destination, score };
    }).filter((hit) => hit.score > 0).sort((a, b) => b.score - a.score).slice(0, 10);
  }

  function resultItem({ page, heading }) {
    const link = document.createElement("a");
    const url = new URL(page.u, indexUrl);
    if (heading) url.hash = heading.id;
    link.href = url.href;

    const title = document.createElement("strong");
    title.textContent = heading?.text || page.t;
    const context = document.createElement("small");
    context.textContent = heading ? [page.s, page.t].join(" · ") : [page.s, page.summary].filter(Boolean).join(" · ");
    link.append(title, context);

    const row = document.createElement("li");
    row.append(link);
    return row;
  }

  function render() {
    retry.hidden = !failed;
    if (!index) {
      results.replaceChildren();
      status.textContent = failed ? status.dataset.failed : status.dataset.loading;
      return;
    }
    const phrase = normalize(input.value);
    const hits = phrase ? find(phrase) : shortcuts
      .map((url) => index.find((page) => page.u === url))
      .filter((page) => page && (!scope || scope === page.section))
      .map((page) => ({ page }));
    results.replaceChildren(...hits.map(resultItem));
    results.scrollTop = 0;
    status.textContent = hits.length === 0 ? status.dataset.empty
      : !phrase ? status.dataset.suggested
      : hits.length === 1 ? status.dataset.one
      : status.dataset.many.replace("{count}", hits.length);
  }

  function loadIndex() {
    if (index || pending) return;
    failed = false;
    pending = fetch(indexUrl).then((response) => {
      if (!response.ok) throw new Error(response.status);
      return response.json();
    }).then((pages) => {
      index = pages.map((page) => ({
        ...page,
        title: normalize(page.t),
        body: normalize(page.x),
        summaryText: normalize(page.summary),
        section: page.section ?? page.u.split("/")[0],
        headings: (page.headings || []).map((heading) => ({
          ...heading, normalized: normalize(heading.text),
        })),
      }));
    }).catch(() => {
      failed = true;
    }).finally(() => {
      pending = null;
      if (dialog.open) render();
    });
  }

  function setScope(value) {
    scope = value;
    for (const filter of filters) {
      filter.setAttribute("aria-pressed", String(filter.dataset.searchScope === value));
    }
  }

  function openSearch(trigger = document.activeElement) {
    if (dialog.open) {
      input.focus();
      return;
    }
    opener = trigger;
    input.value = "";
    setScope("");
    dialog.showModal();
    loadIndex();
    render();
  }

  document.querySelectorAll("[data-search-open]").forEach((button) => {
    button.addEventListener("click", () => openSearch(button));
  });
  dialog.querySelector("[data-search-close]").addEventListener("click", () => dialog.close());
  let fromBackdrop = false;
  dialog.addEventListener("pointerdown", (event) => { fromBackdrop = event.target === dialog; });
  dialog.addEventListener("click", (event) => {
    if (fromBackdrop && event.target === dialog) dialog.close();
  });
  dialog.addEventListener("close", () => { if (!dialog.open) opener?.focus({ preventScroll: true }); });
  results.addEventListener("click", (event) => {
    const link = event.target.closest("a");
    if (!link || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
    if (link.pathname === location.pathname && link.hash) {
      const heading = document.getElementById(link.hash.slice(1));
      if (heading) {
        heading.tabIndex = -1;
        opener = heading;
      }
    }
    dialog.close();
  });
  input.addEventListener("input", render);
  retry.addEventListener("click", () => {
    input.focus();
    loadIndex();
    render();
  });
  for (const filter of filters) {
    filter.addEventListener("click", () => {
      setScope(filter.dataset.searchScope);
      render();
    });
  }

  dialog.addEventListener("keydown", (event) => {
    if (event.isComposing || event.altKey || event.ctrlKey || event.metaKey) return;
    if (event.key === "Escape") {
      event.preventDefault();
      dialog.close();
      return;
    }
    const links = [...results.querySelectorAll("a")];
    const at = links.indexOf(event.target);
    if (event.target !== input && at === -1) return;
    if (event.key === "Enter" && event.target === input && normalize(input.value) && links.length) {
      event.preventDefault();
      links[0].click();
    }
    if (!links.length || (event.key !== "ArrowDown" && event.key !== "ArrowUp")) return;
    event.preventDefault();
    const next = event.key === "ArrowDown" ? at + 1 : at < 0 ? links.length - 1 : at - 1;
    (links[next] || input).focus();
  });

  document.addEventListener("keydown", (event) => {
    if (event.defaultPrevented || event.isComposing || event.repeat) return;
    const typing = event.target.matches("input, textarea, select") || event.target.isContentEditable;
    const slash = event.key === "/" && !typing && !event.altKey && !event.ctrlKey && !event.metaKey;
    const shortcut = (event.metaKey || event.ctrlKey) && !event.altKey && event.key.toLowerCase() === "k";
    if (slash || shortcut) {
      event.preventDefault();
      openSearch();
    }
  });
})();
