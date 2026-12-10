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
const endpoint = "https://api.github.com/repos/TheMiniBoss/Veka/releases";
const pageSize = 30;
let channels = [];

async function fetchReleases(path, optional = false) {
  const response = await fetch(endpoint + path, {
    headers: { Accept: "application/vnd.github+json" },
    signal: AbortSignal.timeout(8000),
  });
  if (optional && response.status === 404) return null;
  if (!response.ok) throw new Error(`GitHub returned ${response.status}`);
  return response.json();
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

function releaseCard(release, channel, platform) {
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

  const details = node("div", "rel-links");
  details.append(releaseLink(release.html_url, labels.notes));
  const checksums = assets.find((asset) => asset.name === "SHA256SUMS.txt");
  if (checksums) details.append(releaseLink(checksums.browser_download_url, labels.checksums));
  card.append(details);
  return card;
}

function render() {
  const platform = platforms.querySelector(":checked").value;
  results.replaceChildren(...channels.map(([release, channel]) => releaseCard(release, channel, platform)));
  platforms.hidden = channels.length === 0;
}

async function load() {
  status.textContent = labels.loading;
  retry.hidden = true;
  results.setAttribute("aria-busy", "true");
  try {
    const releases = await fetchReleases(`?per_page=${pageSize}`);
    const published = releases.filter((release) => !release.draft);
    let stable = published.find((release) => !release.prerelease);
    const beta = published.find((release) => release.prerelease);
    let stableFailed = false;
    // A long run of prereleases can push the latest stable version off the first page.
    if (!stable && releases.length === pageSize) {
      try {
        stable = await fetchReleases("/latest", true);
      } catch {
        stableFailed = true;
      }
    }
    channels = [[stable, "stable"], [beta, "beta"]].filter(([release]) => release);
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
