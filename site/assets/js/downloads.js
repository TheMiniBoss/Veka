const picker = document.querySelector("[data-releases]");
const labels = picker.dataset;
const platforms = picker.querySelector("[data-platforms]");
const status = picker.querySelector("[data-release-status]");
const retry = picker.querySelector("[data-release-retry]");
const results = picker.querySelector("[data-release-results]");
const language = document.documentElement.lang;
const dateFormat = new Intl.DateTimeFormat(language, { dateStyle: "long", timeZone: "UTC" });
const sizeFormat = new Intl.NumberFormat(language, {
  style: "unit", unit: "megabyte", maximumFractionDigits: 1,
});
const repository = "https://api.github.com/repos/TheMiniBoss/Veka";
const pageSize = 30;
const changelogUrl = new URL("../../changelog.json", import.meta.url);
const kinds = ["added", "changed", "removed", "issues"];
let channels = [];
let changelog = null;
// What each card's changelog shows, kept when the cards are drawn again (another system is picked).
const changesState = new Map();

async function fetchReleases(path, optional = false) {
  const response = await fetch(repository + path, {
    headers: { Accept: "application/vnd.github+json" },
    signal: AbortSignal.timeout(8000),
  });
  if (optional && response.status === 404) return null;
  if (!response.ok) throw new Error(`GitHub returned ${response.status}`);
  return response.json();
}

async function fetchChangelog() {
  if (changelog) return;
  try {
    const response = await fetch(changelogUrl, { signal: AbortSignal.timeout(8000) });
    if (response.ok) changelog = await response.json();
  } catch {
    // Without the changelog, the cards still link to the release notes.
  }
}

function versionOf(tag) {
  return /^v?(\d+\.\d+\.\d+)/.exec(tag ?? "")?.[1];
}

// The stable version before `version`, read from the tags: a stable tag has no build number.
async function stableBefore(version) {
  const order = (a, b) => a.localeCompare(b, "en", { numeric: true });
  const tags = await fetchReleases("/git/matching-refs/tags/v");
  return tags.map(({ ref }) => /^refs\/tags\/v(\d+\.\d+\.\d+)$/.exec(ref)?.[1])
    .filter((tag) => tag && order(tag, version) < 0)
    .sort(order)
    .pop();
}

// The changes of a release: its own version, or for a stable release every version since the previous one.
function changesOf(release, until) {
  if (!changelog) return [];
  const version = versionOf(release.tag_name);
  const start = changelog.findIndex((entry) => entry.version === version);
  if (start < 0) return [];
  const end = until ? changelog.findIndex((entry, index) => index > start && entry.version === until) : -1;
  return changelog.slice(start, end > start ? end : start + 1)
    .filter((entry) => entry.sections.length);
}

function countItems(html) {
  const template = document.createElement("template");
  template.innerHTML = html;
  return [...template.content.children]
    .filter((element) => element.tagName === "UL")
    .reduce((count, list) => count + list.childElementCount, 0);
}

function kindLabel(kind) {
  return labels[kind || "other"];
}

function changesBlock(entries, channel) {
  const counts = new Map();
  for (const { kind, html } of entries.flatMap((entry) => entry.sections)) {
    counts.set(kind, (counts.get(kind) ?? 0) + countItems(html));
  }
  const present = [...counts.keys()].sort((a, b) =>
    (kinds.indexOf(a) + 5) % 5 - (kinds.indexOf(b) + 5) % 5);
  const state = changesState.get(channel) ?? { open: false, kind: present[0] };
  if (!counts.has(state.kind)) state.kind = present[0];
  changesState.set(channel, state);

  const block = node("details", "rel-changes");
  block.open = state.open;
  block.addEventListener("toggle", () => { state.open = block.open; });
  const summary = node("summary");
  const heading = node("span", "rel-changes-heading");
  heading.append(node("strong", "", labels.changes));
  const single = entries.length === 1;
  heading.append(node("span", "rel-changes-sub",
    single ? entries[0].title : labels.changesVersions.replace("{n}", entries.length)));
  summary.append(heading, node("span", "rel-changes-chevron"));
  block.append(summary);

  const body = node("div", "rel-changes-body");
  const list = node("div", "rel-changes-list");
  const show = () => {
    list.dataset.kind = state.kind || "other";
    list.replaceChildren();
    for (const entry of entries) {
      const section = entry.sections.find(({ kind }) => kind === state.kind);
      if (!section) continue;
      const group = node("section", "rel-change-version");
      if (!single) {
        const title = node("h3");
        title.append(node("span", "rel-change-number", `v${entry.version}`), node("span", "", entry.title));
        group.append(title);
      }
      const items = node("div");
      items.innerHTML = section.html;
      group.append(...items.childNodes);
      list.append(group);
    }
  };
  if (present.length > 1) {
    const picker = node("fieldset", "rel-changes-kinds");
    picker.append(node("legend", "visually-hidden", labels.changesKind));
    const segments = node("div", "segments");
    segments.dataset.vekaControl = "segmented";
    for (const kind of present) {
      const label = node("label");
      const input = node("input");
      input.type = "radio";
      input.name = `changes-${channel}`;
      input.value = kind;
      input.checked = kind === state.kind;
      const text = node("span", "", kindLabel(kind));
      text.append(node("small", "rel-changes-count", String(counts.get(kind))));
      label.append(input, text);
      segments.append(label);
    }
    segments.addEventListener("change", (event) => {
      state.kind = event.target.value;
      show();
    });
    picker.append(segments);
    body.append(picker);
  } else if (present[0]) {
    body.append(node("p", "rel-changes-kind", kindLabel(present[0])));
  }
  show();
  body.append(list);
  block.append(body);
  return block;
}

function node(tag, className, text) {
  const element = document.createElement(tag);
  if (className) element.className = className;
  if (text) element.textContent = text;
  return element;
}

function releaseLink(href, text) {
  const link = node("a", "", text);
  link.href = href;
  return link;
}

function platformOf(name) {
  if (/\.exe$/i.test(name)) return "windows";
  if (/\.dmg$/i.test(name)) return "macos";
  return null;
}

function releaseCard(release, channel, platform, until) {
  const card = node("section", "rel panel");
  card.append(node("h2", "", labels[channel]));
  const version = node("p", "rel-version");
  version.append(node("strong", "", release.tag_name));
  const published = new Date(release.published_at);
  if (release.published_at && !Number.isNaN(published.getTime())) {
    const time = node("time", "", dateFormat.format(published));
    time.dateTime = release.published_at;
    version.append(time);
  }
  card.append(version, node("p", "rel-summary", labels[channel + "Text"]));

  const assets = release.assets.filter((asset) => asset.state === "uploaded");
  const installers = node("ul", "rel-installers");
  for (const asset of assets) {
    const system = platformOf(asset.name);
    if (!system || (platform !== "all" && system !== platform)) continue;
    const item = node("li");
    const link = releaseLink(asset.browser_download_url, labels[system]);
    link.dataset.vekaControl = "button";
    link.append(node("small", "", `${sizeFormat.format(asset.size / 1e6)} · ${asset.name}`));
    item.append(link);
    installers.append(item);
  }
  card.append(installers.childElementCount ? installers : node("p", "rel-empty", labels.unavailable));
  const changes = changesOf(release, until);
  if (changes.length) card.append(changesBlock(changes, channel));

  const details = node("div", "rel-links");
  details.append(releaseLink(release.html_url, labels.notes));
  const checksums = assets.find((asset) => asset.name === "SHA256SUMS.txt");
  if (checksums) details.append(releaseLink(checksums.browser_download_url, labels.checksums));
  card.append(details);
  return card;
}

function render() {
  const platform = platforms.querySelector(":checked").value;
  results.replaceChildren(...channels.map(([release, channel, until]) => releaseCard(release, channel, platform, until)));
  platforms.hidden = channels.length === 0;
}

async function load() {
  status.textContent = labels.loading;
  retry.hidden = true;
  results.setAttribute("aria-busy", "true");
  try {
    const changes = fetchChangelog();
    const releases = await fetchReleases(`/releases?per_page=${pageSize}`);
    const published = releases.filter((release) => !release.draft);
    let stable = published.find((release) => !release.prerelease);
    const beta = published.find((release) => release.prerelease);
    let stableFailed = false;
    // A long run of prereleases can push the latest stable version off the first page.
    if (!stable && releases.length === pageSize) {
      try {
        stable = await fetchReleases("/releases/latest", true);
      } catch {
        stableFailed = true;
      }
    }
    // Releases are never deleted, so the previous stable one can be past the first page too.
    let previousStable = versionOf(published.filter((release) => !release.prerelease)[1]?.tag_name);
    if (stable && !previousStable && releases.length === pageSize) {
      // Without it, the card only lists the changes of its own version.
      previousStable = await stableBefore(versionOf(stable.tag_name)).catch(() => undefined);
    }
    channels = [[stable, "stable", previousStable], [beta, "beta"]]
      .filter(([release]) => release);
    await changes;
    render();
    status.textContent = stableFailed ? labels.stableFailed :
      channels.length === 0 ? labels.none : stable ? "" : labels.stableMissing;
    retry.hidden = !stableFailed;
    if (!stableFailed && channels.length && document.activeElement === status) {
      platforms.querySelector(":checked").focus();
    }
  } catch {
    status.textContent = labels.failed;
    retry.hidden = false;
  } finally {
    results.setAttribute("aria-busy", "false");
  }
}

platforms.addEventListener("change", render);
retry.addEventListener("click", () => {
  status.focus();
  load();
});
load();
