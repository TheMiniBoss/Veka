/* Veka WebGPU draws the controls over their native HTML links and button. */
async function enhance() {
  const elements = [...document.querySelectorAll("[data-veka-control]")];
  if (!navigator.gpu || navigator.connection?.saveData || !elements.length) return;

  const { default: init, ControlKind, ControlsRenderer, PointerPhase } =
    await import("./veka-controls/veka_controls.js");
  await init();
  const renderer = await ControlsRenderer.start();
  const kinds = { button: ControlKind.Button, prominent: ControlKind.Prominent, toggle: ControlKind.Toggle };
  const motion = matchMedia("(prefers-reduced-motion: reduce)");
  const controls = new Map();
  let frame = null;

  function requestDraw() {
    if (frame === null) frame = requestAnimationFrame(draw);
  }

  function useFallback(element, entry) {
    observer.unobserve(element);
    controls.delete(element);
    delete element.dataset.vekaLive;
    entry.canvas.remove();
    entry.control.free();
  }

  async function paint(element, entry, now) {
    entry.drawing = true;
    try {
      const pixels = await entry.control.draw(now);
      if (pixels && pixels.width === entry.canvas.width && pixels.height === entry.canvas.height) {
        entry.context.putImageData(pixels, 0, 0);
        element.dataset.vekaLive = "";
      }
      if (entry.control.needs_frame()) requestDraw();
    } catch {
      useFallback(element, entry);
    } finally {
      entry.drawing = false;
    }
  }

  function draw(now) {
    frame = null;
    for (const [element, entry] of controls) {
      if (!entry.drawing && entry.control.needs_frame()) paint(element, entry, now);
    }
  }

  function resize(element) {
    const entry = controls.get(element);
    if (!entry) return;
    const rect = entry.canvas.getBoundingClientRect();
    const scale = Math.min(devicePixelRatio || 1, 2);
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

  function syncTheme() {
    const dark = document.documentElement.dataset.theme === "dark";
    for (const entry of controls.values()) entry.control.set_appearance(dark, motion.matches);
    requestDraw();
  }

  function pointer(element, phase, event) {
    const entry = controls.get(element);
    if (!entry || !event.isPrimary) return;
    const rect = entry.canvas.getBoundingClientRect();
    entry.control.pointer(phase, event.clientX - rect.left, event.clientY - rect.top, performance.now());
    requestDraw();
  }

  const observer = new ResizeObserver((entries) => {
    for (const { target } of entries) resize(target);
  });
  for (const element of elements) {
    const canvas = document.createElement("canvas");
    canvas.className = "veka-control-canvas";
    canvas.setAttribute("aria-hidden", "true");
    const context = canvas.getContext("2d");
    if (!context) continue;
    element.prepend(canvas);
    try {
      const control = renderer.mount(kinds[element.dataset.vekaControl]);
      controls.set(element, { canvas, context, control, drawing: false });
    } catch {
      canvas.remove();
      continue;
    }
    observer.observe(element);
    element.addEventListener("pointermove", (event) => pointer(element, PointerPhase.Move, event));
    element.addEventListener("pointerleave", (event) => pointer(element, PointerPhase.Leave, event));
    element.addEventListener("pointerdown", (event) => {
      if (event.button === 0) pointer(element, PointerPhase.Down, event);
    });
    resize(element);
  }

  // A release can occur outside the HTML element that began the press.
  window.addEventListener("pointerup", (event) => {
    if (event.button !== 0) return;
    for (const element of controls.keys()) pointer(element, PointerPhase.Up, event);
  });
  window.addEventListener("pointercancel", (event) => {
    for (const element of controls.keys()) pointer(element, PointerPhase.Cancel, event);
  });
  window.addEventListener("resize", () => {
    for (const element of controls.keys()) resize(element);
  });
  document.addEventListener("veka-theme", syncTheme);
  motion.addEventListener("change", syncTheme);
  syncTheme();
}

function start() {
  enhance().catch(() => {
    // The standard controls already work when WebGPU or the optional module is unavailable.
  });
}

if ("requestIdleCallback" in window) requestIdleCallback(start, { timeout: 1000 });
else start();
