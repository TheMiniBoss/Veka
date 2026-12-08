/* Abstract Waves in the browser: the Flow 6.0 shader (waves.frag) drawing glass surfaces over a painted scene.
 * The scene is the page background of the hero; the glass surfaces are the elements marked `data-waves`.
 * Falls back to the plain scene (and CSS glass) without WebGL, and holds still with "reduce motion". */
(() => {
  "use strict";
  const hero = document.querySelector("[data-hero]");
  const canvas = hero && hero.querySelector(".hero-canvas");
  if (!canvas) return;
  const root = document.currentScript.dataset.root || "";
  const reduced = matchMedia("(prefers-reduced-motion: reduce)");
  const light = () => document.documentElement.dataset.theme === "light";
  const hex = (h) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16) / 255);
  const colors = [hex("#0a78ff"), hex("#12b4ff"), hex("#00f0d0")];

  const mark = new Image();
  mark.src = root + "assets/img/mark-color.png";

  // The scene: what the glass sees behind it.
  const scene = document.createElement("canvas");
  const sctx = scene.getContext("2d");
  let sceneVersion = 0;
  function drawScene(w, h, dpr) {
    scene.width = Math.round(w * dpr); scene.height = Math.round(h * dpr);
    sctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    const lm = light();
    const base = sctx.createLinearGradient(0, 0, w, h);
    base.addColorStop(0, lm ? "#f2f7ff" : "#05070d");
    base.addColorStop(1, lm ? "#dbe8fb" : "#0b1630");
    sctx.fillStyle = base; sctx.fillRect(0, 0, w, h);
    const blob = (x, y, r, c, a) => {
      const g = sctx.createRadialGradient(x, y, 0, x, y, r);
      g.addColorStop(0, c.replace("A", a)); g.addColorStop(1, c.replace("A", 0));
      sctx.fillStyle = g; sctx.fillRect(0, 0, w, h);
    };
    blob(w * 0.78, h * 0.3, h * 0.9, "rgba(0,160,255,A)", lm ? 0.28 : 0.3);
    blob(w * 0.55, h * 0.95, h * 0.8, "rgba(0,240,208,A)", lm ? 0.22 : 0.2);
    blob(w * 0.1, h * 0.1, h * 0.6, "rgba(120,90,255,A)", lm ? 0.12 : 0.14);
    // Fine grid: gives the refraction something to bend.
    sctx.strokeStyle = lm ? "rgba(20,60,120,0.10)" : "rgba(150,190,255,0.09)";
    sctx.lineWidth = 1; sctx.beginPath();
    for (let x = 0; x < w; x += 36) { sctx.moveTo(x + 0.5, 0); sctx.lineTo(x + 0.5, h); }
    for (let y = 0; y < h; y += 36) { sctx.moveTo(0, y + 0.5); sctx.lineTo(w, y + 0.5); }
    sctx.stroke();
    if (mark.complete && mark.naturalWidth) {
      const mh = h * (w < 860 ? 0.7 : 0.92), mw = mh * mark.naturalWidth / mark.naturalHeight;
      sctx.globalAlpha = lm ? 0.95 : 0.9;
      sctx.drawImage(mark, w < 860 ? (w - mw) / 2 : w * 0.7 - mw / 2, (h - mh) / 2 + 10, mw, mh);
      sctx.globalAlpha = 1;
    }
    sceneVersion++;
  }

  const fail = () => {
    hero.classList.add("no-gl");
    const ctx = canvas.getContext("2d");
    const paint = () => {
      const b = hero.getBoundingClientRect(), dpr = Math.min(devicePixelRatio || 1, 1.5);
      drawScene(b.width, b.height, dpr);
      canvas.width = scene.width; canvas.height = scene.height;
      ctx.drawImage(scene, 0, 0);
    };
    paint(); mark.onload = paint;
    addEventListener("resize", paint); document.addEventListener("veka-theme", paint);
  };

  const gl = canvas.getContext("webgl", { alpha: false, antialias: false });
  if (!gl) return fail();

  Promise.all([
    fetch(root + "assets/waves/waves.vert").then((r) => r.text()),
    fetch(root + "assets/waves/waves.frag").then((r) => r.text()),
  ]).then(([vs, fs]) => start(vs, fs)).catch(fail);

  function start(vs, fs) {
    const compile = (type, src) => {
      const s = gl.createShader(type); gl.shaderSource(s, src); gl.compileShader(s);
      if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw Error(gl.getShaderInfoLog(s));
      return s;
    };
    let prog;
    try {
      const prec = gl.getShaderPrecisionFormat(gl.FRAGMENT_SHADER, gl.HIGH_FLOAT);
      if (!prec || prec.precision === 0) fs = fs.replace("precision highp float;", "precision mediump float;");
      prog = gl.createProgram();
      gl.attachShader(prog, compile(gl.VERTEX_SHADER, vs));
      gl.attachShader(prog, compile(gl.FRAGMENT_SHADER, fs));
      gl.linkProgram(prog);
      if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) throw Error(gl.getProgramInfoLog(prog));
    } catch (e) { console.warn("Abstract Waves:", e); return fail(); }
    gl.useProgram(prog);
    const buf = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, buf);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]), gl.STATIC_DRAW);
    const a = gl.getAttribLocation(prog, "a");
    gl.enableVertexAttribArray(a); gl.vertexAttribPointer(a, 2, gl.FLOAT, false, 0, 0);
    const u = {};
    ["scene", "res", "physical", "pointer", "pulseOrigin", "orb", "ca", "cb", "cc", "clock", "amplitude", "pressure", "pulseAge", "strain", "lightMode"]
      .forEach((k) => (u[k] = gl.getUniformLocation(prog, k)));
    u.rects = gl.getUniformLocation(prog, "rects[0]");
    u.props = gl.getUniformLocation(prog, "props[0]");
    const tex = gl.createTexture();
    gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, tex);
    [[gl.TEXTURE_MIN_FILTER, gl.LINEAR], [gl.TEXTURE_MAG_FILTER, gl.LINEAR], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]]
      .forEach(([k, v]) => gl.texParameteri(gl.TEXTURE_2D, k, v));
    gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, true);
    gl.uniform1i(u.scene, 0);

    let uploaded = -1, dirty = true, clock = 3, press = 0, pressTarget = 0, age = 10, px = -999, py = -999, ox = 0, oy = 0;
    let visible = true, last = 0, running = false;
    const surfaces = [...hero.querySelectorAll("[data-waves]")].slice(0, 8);

    const resize = () => { dirty = true; frame(performance.now(), true); };
    new ResizeObserver(resize).observe(hero);
    document.addEventListener("veka-theme", resize);
    mark.addEventListener("load", resize);
    hero.addEventListener("pointermove", (e) => { const b = hero.getBoundingClientRect(); px = e.clientX - b.left; py = e.clientY - b.top; kick(); });
    hero.addEventListener("pointerdown", (e) => { const b = hero.getBoundingClientRect(); ox = e.clientX - b.left; oy = e.clientY - b.top; age = 0; pressTarget = 1; kick(); });
    addEventListener("pointerup", () => { pressTarget = 0; });
    if ("IntersectionObserver" in window) new IntersectionObserver(([e]) => { visible = e.isIntersecting; if (visible) kick(); }).observe(hero);
    document.addEventListener("visibilitychange", kick);
    reduced.addEventListener("change", kick);

    function render() {
      const b = hero.getBoundingClientRect();
      const w = b.width, h = b.height;
      if (!w || !h) return;
      const dpr = Math.min(devicePixelRatio || 1, 1.5);
      if (dirty || canvas.width !== Math.round(w * dpr)) {
        canvas.width = Math.round(w * dpr); canvas.height = Math.round(h * dpr);
        gl.viewport(0, 0, canvas.width, canvas.height);
        drawScene(w, h, dpr); dirty = false;
      }
      if (uploaded !== sceneVersion) {
        gl.bindTexture(gl.TEXTURE_2D, tex);
        gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, scene);
        uploaded = sceneVersion;
      }
      const rects = new Float32Array(32), props = new Float32Array(32);
      surfaces.forEach((el, i) => {
        const r = el.getBoundingClientRect();
        const shown = r.width > 0 && getComputedStyle(el).display !== "none";
        rects.set([r.left - b.left, r.top - b.top, r.width, r.height], i * 4);
        const radius = el.classList.contains("chip") ? r.height / 2 : 22;
        props.set([radius, 1, el.classList.contains("chip") ? 0.7 : 0.9, shown ? 1 : 0], i * 4);
      });
      gl.uniform4fv(u.rects, rects); gl.uniform4fv(u.props, props);
      gl.uniform4f(u.orb, 0, 0, 0, 0);
      gl.uniform2f(u.res, w, h); gl.uniform2f(u.physical, canvas.width, canvas.height);
      gl.uniform2f(u.pointer, px, py); gl.uniform2f(u.pulseOrigin, ox, oy);
      gl.uniform3fv(u.ca, colors[0]); gl.uniform3fv(u.cb, colors[1]); gl.uniform3fv(u.cc, colors[2]);
      gl.uniform1f(u.clock, clock); gl.uniform1f(u.amplitude, 0.65); gl.uniform1f(u.pressure, press);
      gl.uniform1f(u.pulseAge, age); gl.uniform1f(u.strain, 0); gl.uniform1f(u.lightMode, light() ? 1 : 0);
      gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
      hero.classList.remove("no-gl");
      hero.classList.add("gl");
    }
    function frame(now, once) {
      if (gl.isContextLost()) return;
      const dt = Math.min(0.055, Math.max(0.001, (now - last) / 1000)); last = now;
      const still = reduced.matches;
      if (!still) { clock += dt; age = Math.min(10, age + dt); press += (pressTarget - press) * (1 - Math.exp(-dt * 8)); }
      render();
      if (once || still || !visible || document.hidden) { running = false; return; }
      requestAnimationFrame(frame);
    }
    function kick() { if (running || !visible || document.hidden) return; running = true; last = performance.now(); requestAnimationFrame(frame); }
    kick();
  }
})();
