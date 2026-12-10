const demo = document.querySelector("[data-design-demo]");
const visual = demo.querySelector("[data-material-mode]");
const choices = demo.querySelector("[data-design-modes]");
const description = demo.querySelector("[data-design-mode-description]");
const transparency = matchMedia("(prefers-reduced-transparency: reduce)");
let manualAppearance = false;

function showMaterial() {
  const { value } = choices.querySelector(":checked");
  visual.dataset.materialMode = value;
  description.textContent = description.dataset[value];
}

function followTransparencyPreference() {
  if (manualAppearance) return;
  const choice = choices.querySelector(transparency.matches ? '[value="flat"]' : '[value="waves"]');
  choice.checked = true;
  choice.dispatchEvent(new Event("change", { bubbles: true }));
}

choices.addEventListener("change", (event) => {
  if (event.isTrusted) manualAppearance = true;
  showMaterial();
});
followTransparencyPreference();
transparency.addEventListener("change", followTransparencyPreference);
choices.hidden = false;

const directory = document.querySelector("[data-design-directory]");
const filter = directory.querySelector("[data-design-filter]");
const input = filter.querySelector("input");
const empty = directory.querySelector("[data-design-empty]");
const routes = directory.querySelector("[data-design-routes]");
const groups = [...directory.querySelectorAll("[data-design-group]")];
const normalize = (text) => text.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase().trim();

function filterChapters() {
  const terms = normalize(input.value).split(/\s+/).filter(Boolean);
  let visible = 0;
  for (const group of groups) {
    let hasResults = false;
    for (const chapter of group.querySelectorAll(".design-entry")) {
      const text = normalize(chapter.textContent);
      chapter.hidden = !terms.every((term) => text.includes(term));
      if (!chapter.hidden) {
        hasResults = true;
        visible += 1;
      }
    }
    group.hidden = !hasResults;
  }
  routes.hidden = terms.length > 0;
  empty.hidden = visible > 0;
}

filter.hidden = false;
input.addEventListener("input", filterChapters);
window.addEventListener("pageshow", filterChapters);
