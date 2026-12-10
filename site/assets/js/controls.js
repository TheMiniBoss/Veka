/* Veka draws the controls. The HTML owns focus, labels, and actions. */
const selector = "[data-veka-control]";
const segmentSelector = "input[type=radio], [role=tab], [data-search-scope]";

async function enhance() {
  if (!navigator.gpu || navigator.connection?.saveData) return;

  const { default: init, ControlKind, ControlsRenderer, PointerPhase } =
    await import("./veka-controls/veka_controls.js");
  await init();
  const renderer = await ControlsRenderer.start();
  const kinds = {
    button: ControlKind.Button, prominent: ControlKind.Prominent, toggle: ControlKind.Toggle,
    segmented: ControlKind.Segmented, field: ControlKind.Field, sheet: ControlKind.Sheet,
    popover: ControlKind.Popover, material: ControlKind.Material,
  };
  const motion = matchMedia("(prefers-reduced-motion: reduce)");
  const transparency = matchMedia("(prefers-reduced-transparency: reduce)");
  const controls = new Map();
  const failed = new WeakSet();
  const strokes = new Map();
  let frame = null;
  let drawing = false;
  let repaint = false;

  function requestDraw() {
    if (drawing) repaint = true;
    else if (frame === null) frame = requestAnimationFrame(draw);
  }

  function detach(element) {
    const entry = controls.get(element);
    if (!entry) return;
    sizes.unobserve(element);
    controls.delete(element);
    delete element.dataset.vekaLive;
    entry.canvas.remove();
    entry.control.free();
  }

  async function paint(element, entry, now) {
    try {
      const pixels = await entry.control.draw(now);
      if (controls.get(element) !== entry) return;
      if (entry.visible && pixels && pixels.width === entry.canvas.width && pixels.height === entry.canvas.height) {
        entry.context.putImageData(pixels, 0, 0);
        element.dataset.vekaLive = "";
      }
      if (entry.visible && entry.control.needs_frame()) requestDraw();
    } catch {
      if (controls.get(element) === entry) {
        failed.add(element);
        detach(element);
      }
    }
  }

  async function draw(now) {
    frame = null;
    drawing = true;
    repaint = false;
    try {
      // Read back each frame before reusing the shared painter's render targets.
      for (const [element, entry] of [...controls]) {
        if (controls.get(element) === entry && entry.visible && entry.control.needs_frame()) {
          await paint(element, entry, now);
        }
      }
    } finally {
      drawing = false;
      if (repaint) requestDraw();
    }
  }

  function resize(element) {
    const entry = controls.get(element);
    if (!entry?.visible) return;
    const rect = entry.canvas.getBoundingClientRect();
    if (!rect.width || !rect.height) return;
    const scale = Math.min(devicePixelRatio || 1, ["sheet", "popover"].includes(entry.kind) ? 1 : 2);
    const width = Math.max(1, Math.round(rect.width * scale));
    const height = Math.max(1, Math.round(rect.height * scale));
    if (entry.canvas.width !== width || entry.canvas.height !== height) {
      delete element.dataset.vekaLive;
      entry.canvas.width = width;
      entry.canvas.height = height;
    }
    entry.control.resize(rect.width, rect.height, scale);
    requestDraw();
  }

  function syncAppearance(entry) {
    const material = entry.kind === "material";
    entry.control.set_appearance(
      material || document.documentElement.dataset.theme === "dark",
      motion.matches,
      material ? entry.element.dataset.materialMode === "flat" : transparency.matches,
    );
  }

  function syncSelection(element) {
    const entry = controls.get(element);
    if (!entry?.segments.length) return;
    const index = entry.segments.findIndex((segment) => segment.checked ||
      segment.getAttribute("aria-selected") === "true" || segment.getAttribute("aria-pressed") === "true");
    if (index >= 0) entry.control.set_selected(index);
    requestDraw();
  }

  function mount(element) {
    const kind = element.dataset.vekaControl;
    if (!(kind in kinds) || failed.has(element)) return;
    const segments = kind === "segmented" ? [...element.querySelectorAll(segmentSelector)] : [];
    if (kind === "segmented" && !segments.length) return;
    const canvas = document.createElement("canvas");
    canvas.className = "veka-control-canvas";
    canvas.setAttribute("aria-hidden", "true");
    const context = canvas.getContext("2d");
    if (!context) return;
    element.prepend(canvas);
    try {
      const control = renderer.mount(kinds[kind], segments.length);
      const entry = { element, canvas, context, control, kind, segments, visible: true };
      controls.set(element, entry);
      syncAppearance(entry);
      syncSelection(element);
      resize(element);
      if (kind === "field") control.set_focused(element.contains(document.activeElement));
      sizes.observe(element);
    } catch {
      failed.add(element);
      detach(element);
      canvas.remove();
    }
  }

  const sizes = new ResizeObserver((entries) => {
    for (const { target } of entries) resize(target);
  });
  const visibility = new IntersectionObserver((entries) => {
    for (const { target, isIntersecting } of entries) {
      if (!target.isConnected) continue;
      const entry = controls.get(target);
      if (!entry && isIntersecting) mount(target);
      else if (entry) {
        entry.visible = isIntersecting;
        if (isIntersecting) resize(target);
      }
    }
  }, { rootMargin: "100px" });

  function visit(root, callback) {
    if (!(root instanceof Element)) return;
    if (root.matches(selector)) callback(root);
    for (const element of root.querySelectorAll(selector)) callback(element);
  }

  const updates = new MutationObserver((changes) => {
    for (const change of changes) {
      if (change.type === "attributes") {
        if (change.attributeName === "data-material-mode") {
          const entry = controls.get(change.target);
          if (entry) {
            syncAppearance(entry);
            requestDraw();
          }
        } else {
          syncSelection(change.target.closest(selector));
        }
        continue;
      }
      for (const added of change.addedNodes) visit(added, (element) => visibility.observe(element));
      for (const removed of change.removedNodes) visit(removed, (element) => {
        if (element.isConnected) return;
        visibility.unobserve(element);
        detach(element);
      });
    }
  });
  updates.observe(document.body, {
    subtree: true, childList: true, attributes: true,
    attributeFilter: ["aria-selected", "aria-pressed", "data-material-mode"],
  });
  visit(document.body, (element) => visibility.observe(element));

  function pointer(element, phase, event) {
    const entry = controls.get(element);
    if (!entry?.visible || ["field", "sheet", "popover"].includes(entry.kind)) return -1;
    const rect = entry.canvas.getBoundingClientRect();
    const result = entry.control.pointer(phase, event.clientX - rect.left, event.clientY - rect.top, performance.now());
    requestDraw();
    return result;
  }

  const controlOf = (target) => target instanceof Element ? target.closest(selector) : null;
  document.addEventListener("pointermove", (event) => {
    if (event.isPrimary) pointer(strokes.get(event.pointerId)?.element || controlOf(event.target), PointerPhase.Move, event);
  });
  document.addEventListener("pointerout", (event) => {
    const element = controlOf(event.target);
    if (event.isPrimary && element !== controlOf(event.relatedTarget) && !strokes.has(event.pointerId)) {
      pointer(element, PointerPhase.Leave, event);
    }
  });
  document.addEventListener("pointerdown", (event) => {
    const element = controlOf(event.target);
    if (!event.isPrimary || event.button !== 0 || !controls.has(element)) return;
    strokes.set(event.pointerId, { element, target: event.target });
    pointer(element, PointerPhase.Down, event);
  });
  window.addEventListener("pointerup", (event) => {
    const stroke = strokes.get(event.pointerId);
    if (!stroke || event.button !== 0) return;
    const { element } = stroke;
    strokes.delete(event.pointerId);
    const selected = pointer(element, PointerPhase.Up, event);
    const segment = controls.get(element)?.segments[selected];
    // Ordinary clicks go through HTML. When Veka ends a drag on a different segment, commit that choice too.
    const hits = (target) => segment.contains(target) || segment === target?.closest?.("label")?.control;
    if (segment && (!hits(stroke.target) || !hits(event.target))) {
      segment.focus({ preventScroll: true });
      segment.click();
    }
    if (controlOf(event.target) !== element) pointer(element, PointerPhase.Leave, event);
  });
  window.addEventListener("pointercancel", (event) => {
    const element = strokes.get(event.pointerId)?.element;
    if (!element) return;
    strokes.delete(event.pointerId);
    pointer(element, PointerPhase.Cancel, event);
  });

  document.addEventListener("change", (event) => syncSelection(controlOf(event.target)));
  for (const type of ["focusin", "focusout"]) {
    document.addEventListener(type, (event) => {
      const entry = controls.get(controlOf(event.target));
      if (entry?.kind === "field") {
        entry.control.set_focused(type === "focusin");
        requestDraw();
      }
    });
  }
  window.addEventListener("resize", () => {
    for (const element of controls.keys()) resize(element);
  });
  function appearanceChanged() {
    for (const entry of controls.values()) syncAppearance(entry);
    requestDraw();
  }
  document.addEventListener("veka-theme", appearanceChanged);
  motion.addEventListener("change", appearanceChanged);
  transparency.addEventListener("change", appearanceChanged);
}

function start() {
  enhance().catch(() => {
    // The HTML controls already work when the optional renderer is unavailable.
  });
}

if ("requestIdleCallback" in window) requestIdleCallback(start, { timeout: 800 });
else start();
