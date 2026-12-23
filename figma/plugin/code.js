// Veka kit for Figma: creates or updates the components of figma/kit.json in this file, and switches them
// between light and dark. Plain JavaScript: Figma runs it as it is.

const SOURCE = 'https://raw.githubusercontent.com/TheMiniBoss/Veka/main/';
const PAGE = 'Veka kit';
// Veka's waves as a Figma effect shader (figma/shader/).
const SHADER = 'Waves refraction';

// Shared plugin data, so that any version of the plugin finds what another one made.
const data = (node, key) => node.getSharedPluginData('veka', key);
const tag = (node, key, value) => node.setSharedPluginData('veka', key, value);
const theme = () => data(figma.root, 'theme') || 'light';
const alias = (variable) => figma.variables.createVariableAlias(variable);

function rgba(hex) {
  const [r, g, b, a] = [1, 3, 5, 7].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255);
  return { r, g, b, a };
}

function plain(hex) {
  const { r, g, b, a } = rgba(hex);
  return { type: 'SOLID', color: { r, g, b }, opacity: a };
}

// Variables. The free plan allows one mode per collection: both palettes are variables ("light/…" and
// "dark/…", hidden from the pickers), and each color of the kit is an alias of one of them.

async function collection() {
  const all = await figma.variables.getLocalVariableCollectionsAsync();
  const veka = all.find((c) => c.name === 'Veka') || figma.variables.createVariableCollection('Veka');
  const variables = await figma.variables.getLocalVariablesAsync();
  const byName = new Map(variables.filter((v) => v.variableCollectionId === veka.id).map((v) => [v.name, v]));
  const variable = (name, type) => {
    if (!byName.has(name)) byName.set(name, figma.variables.createVariable(name, veka, type));
    return byName.get(name);
  };
  return { mode: veka.modes[0].modeId, byName, variable };
}

async function writeVariables(kit) {
  const { mode, variable } = await collection();
  const colors = {};
  const sizes = {};
  for (const [name, value] of Object.entries(kit.colors)) {
    for (const scheme of ['light', 'dark']) {
      const v = variable(`${scheme}/${name}`, 'COLOR');
      v.setValueForMode(mode, rgba(value[scheme]));
      v.scopes = [];
    }
    colors[name] = variable(name, 'COLOR');
    colors[name].setValueForMode(mode, alias(variable(`${theme()}/${name}`, 'COLOR')));
  }
  for (const [name, value] of Object.entries(kit.metrics)) {
    sizes[name] = variable(name, 'FLOAT');
    sizes[name].setValueForMode(mode, value);
  }
  return { colors, sizes };
}

function paints(paint, ctx) {
  if (!paint) return [];
  const value = (name) => ctx.kit.colors[name][theme()];
  if (paint.color) {
    return [figma.variables.setBoundVariableForPaint(plain(value(paint.color)), 'color', ctx.colors[paint.color])];
  }
  const [fx, fy] = paint.from;
  const [tx, ty] = paint.to;
  const dx = tx - fx;
  const dy = ty - fy;
  const length = dx * dx + dy * dy || 1;
  return [
    {
      type: 'GRADIENT_LINEAR',
      gradientTransform: [
        [dx / length, dy / length, -(fx * dx + fy * dy) / length],
        [-dy / length, dx / length, (fx * dy - fy * dx) / length + 0.5],
      ],
      gradientStops: paint.stops.map(([position, name]) => ({
        position,
        color: rgba(value(name)),
        boundVariables: { color: alias(ctx.colors[name]) },
      })),
    },
  ];
}

// The material: Figma's glass bends what is behind, under the waves as Veka draws them.
const waves = (hash) => ({ type: 'IMAGE', scaleMode: 'FILL', imageHash: hash });
const glass = (height) => ({
  type: 'GLASS',
  visible: true,
  lightIntensity: 0.3,
  lightAngle: -45,
  refraction: 0.6,
  depth: Math.max(1, Math.min(16, Math.round(height / 2))),
  dispersion: 0.3,
  radius: 2,
});

const TYPES = { rect: 'RECTANGLE', path: 'VECTOR', text: 'TEXT', material: 'FRAME', group: 'FRAME' };

function create(type) {
  if (type === 'rect') return figma.createRectangle();
  if (type === 'path') return figma.createVector();
  if (type === 'text') return figma.createText();
  return figma.createFrame();
}

// Puts a layer at (x, y), upright: resizing a frame can turn or mirror a layer that follows its edges, and
// setting x and y does not undo it.
const place = (node, x, y) => {
  node.relativeTransform = [
    [1, 0, x],
    [0, 1, y],
  ];
};

// Corner radii, bound to Veka's radius when they are one.
function round(node, layer, ctx) {
  const corners = ['topLeftRadius', 'topRightRadius', 'bottomRightRadius', 'bottomLeftRadius'];
  corners.forEach((corner, i) => {
    node[corner] = layer.radius[i];
    const token = Object.keys(ctx.kit.metrics).find(
      (name) => name.startsWith('radius/') && ctx.kit.metrics[name] === layer.radius[i],
    );
    node.setBoundVariable(corner, token && layer.radius[i] * 2 < layer.h ? ctx.sizes[token] : null);
  });
}

// The shader, when this file or account has it: it draws the waves live, so they bend what is behind and
// follow the layer's size. Without it, the pictures of the kit.
async function wavesShader() {
  try {
    const found = (await figma.listAvailableShaders()).find((s) => s.type === 'effect' && s.name === SHADER);
    const shader = found && (await figma.importShaderById(found.id));
    const names = shader ? Object.values(shader.propertyDefinitions || {}).map((d) => d.name) : [];
    const needed = ['cornerA', 'cornerB', 'cornerRadius', 'appearance'];
    return needed.every((name) => names.includes(name)) ? shader : null;
  } catch (error) {
    console.warn(error);
    return null;
  }
}

// The shader's settings are keyed by ids of its own: they are found by name.
function live(shader, layer) {
  const values = {
    cornerA: { x: 0, y: 0 },
    cornerB: { x: 100, y: 100 },
    cornerRadius: layer.radius[0],
    appearance: theme() === 'dark' ? 0 : 1,
  };
  const properties = {};
  let appearance = '';
  for (const [id, definition] of Object.entries(shader.propertyDefinitions)) {
    if (definition.name in values) properties[id] = values[definition.name];
    if (definition.name === 'appearance') appearance = id;
  }
  return { effect: { type: 'SHADER', visible: true, id: shader.id, properties }, appearance };
}

// A surface of matter. With the shader: a glass that bends nothing hands it what is behind. With the
// pictures: the glass needs a fill to show, and washes out a picture on its own layer, so the waves are a
// layer inside it.
async function material(node, layer, ctx) {
  node.fills = [{ type: 'SOLID', color: { r: 1, g: 1, b: 1 }, opacity: 0.01 }];
  node.clipsContent = false;
  // An earlier draft put the picture on this frame: with its tag left, the theme switch would paint over it.
  tag(node, 'waves', '');
  const old = node.children.find((n) => n.name === 'Picture');
  if (ctx.shader) {
    const { effect, appearance } = live(ctx.shader, layer);
    node.effects = [Object.assign(glass(1), { refraction: 0, dispersion: 0, radius: 0 }), effect];
    tag(node, 'shader', appearance);
    if (old) old.remove();
    return;
  }
  node.effects = [glass(layer.h)];
  tag(node, 'shader', '');
  const picture = old || figma.createRectangle();
  picture.name = 'Picture';
  node.appendChild(picture);
  picture.resize(layer.w, layer.h);
  place(picture, 0, 0);
  picture.constraints = { horizontal: 'STRETCH', vertical: 'STRETCH' };
  round(picture, layer, ctx);
  const hashes = { light: await ctx.image(layer.image.light), dark: await ctx.image(layer.image.dark) };
  tag(picture, 'waves', JSON.stringify(hashes));
  picture.fills = [waves(hashes[theme()])];
}

async function draw(node, layer, ctx) {
  node.name = layer.name;
  node.opacity = layer.opacity === undefined ? 1 : layer.opacity;
  if (layer.type === 'text') {
    if (node.characters) {
      for (const font of node.getRangeAllFontNames(0, node.characters.length)) await figma.loadFontAsync(font);
    }
    node.fontName = await ctx.font(layer.weight);
    node.fontSize = layer.size;
    node.lineHeight = { unit: 'PIXELS', value: layer.h };
    node.characters = layer.text;
    node.textAutoResize = 'WIDTH_AND_HEIGHT';
    node.fills = paints(layer.fill, ctx);
    return;
  }
  if (layer.type === 'path') {
    node.vectorPaths = [{ windingRule: layer.fill ? 'NONZERO' : 'NONE', data: layer.data }];
    node.strokeCap = 'ROUND';
    node.strokeJoin = 'ROUND';
  } else {
    node.resize(layer.w, layer.h);
  }
  if (layer.type === 'group') {
    node.fills = [];
    node.clipsContent = false;
    await sync(node, layer.children, ctx);
    return;
  }
  if (layer.radius) round(node, layer, ctx);
  if (layer.type === 'material') {
    await material(node, layer, ctx);
    return;
  }
  node.fills = paints(layer.fill, ctx);
  node.strokes = paints(layer.stroke, ctx);
  if (layer.stroke) {
    node.strokeWeight = layer.strokeWidth;
    node.strokeAlign = 'CENTER';
  }
}

// Layers are matched by name: a node that stays keeps its id, and instances keep what was changed on them.
async function sync(parent, layers, ctx) {
  const before = [...parent.children];
  const nodes = [];
  for (const [index, layer] of layers.entries()) {
    const node =
      before.find((n) => n.name === layer.name && n.type === TYPES[layer.type] && !nodes.includes(n)) ||
      create(layer.type);
    parent.insertChild(Math.min(index, parent.children.length), node);
    await draw(node, layer, ctx);
    place(node, layer.x, layer.y);
    nodes.push(node);
  }
  for (const node of before) if (!nodes.includes(node)) node.remove();
  return nodes;
}

// A row: the label on its own, everything of the control in a frame that stays on the right.
function arrange(spec) {
  if (spec.layout !== 'row') return spec.layers;
  const shapes = spec.layers.filter((l) => l.type !== 'text');
  const x = Math.min(...shapes.map((l) => l.x));
  const y = Math.min(...shapes.map((l) => l.y));
  const w = Math.max(...shapes.map((l) => l.x + l.w)) - x;
  const h = Math.max(...shapes.map((l) => l.y + l.h)) - y;
  const inside = (l) => l.type !== 'text' || l.x >= x;
  const children = spec.layers.filter(inside).map((l) => Object.assign({}, l, { x: l.x - x, y: l.y - y }));
  return spec.layers.filter((l) => !inside(l)).concat({ type: 'group', name: 'Control', x, y, w, h, children });
}

async function build(node, spec, ctx) {
  node.layoutMode = 'NONE';
  node.fills = [];
  node.clipsContent = false;
  // On an update, layers that still follow the edges would be dragged, even turned over, by this resize.
  for (const child of node.children) {
    if ('constraints' in child) child.constraints = { horizontal: 'MIN', vertical: 'MIN' };
  }
  node.resize(spec.width, spec.height);
  const layers = arrange(spec);
  const nodes = await sync(node, layers, ctx);
  const fills = (l) => Math.abs(l.w - spec.width) < 0.5 && Math.abs(l.h - spec.height) < 0.5;
  const stretch = { horizontal: 'STRETCH', vertical: 'STRETCH' };
  if (spec.layout === 'free') {
    layers.forEach((l, i) => {
      if (l.type === 'group') return;
      if (l.type === 'text') nodes[i].constraints = { horizontal: 'MIN', vertical: 'MIN' };
      else nodes[i].constraints = fills(l) ? stretch : { horizontal: 'SCALE', vertical: 'SCALE' };
    });
  } else {
    node.layoutMode = 'HORIZONTAL';
    node.itemSpacing = 0;
    node.paddingTop = 0;
    node.paddingBottom = 0;
    node.counterAxisAlignItems = 'CENTER';
    const label = layers.find((l) => l.type === 'text');
    const hug = spec.layout === 'hug';
    node.primaryAxisAlignItems = hug ? 'CENTER' : 'SPACE_BETWEEN';
    node.paddingLeft = hug ? label.x : 0;
    node.paddingRight = hug ? Math.max(0, spec.width - label.x - label.w) : 0;
    node.primaryAxisSizingMode = 'FIXED';
    node.counterAxisSizingMode = 'FIXED';
    if (hug) {
      // The backgrounds leave the flow, so the frame hugs the label alone.
      layers.forEach((l, i) => {
        if (l.type !== 'text') nodes[i].layoutPositioning = 'ABSOLUTE';
      });
    }
    node.resize(spec.width, spec.height);
    if (hug) {
      node.primaryAxisSizingMode = 'AUTO';
      // The frame has its final width (the label's font may not be Veka's): the backgrounds take it, then
      // keep it with their constraints.
      layers.forEach((l, i) => {
        if (l.type === 'text') return;
        const full = fills(l);
        const side = l.x + l.w / 2 > spec.width / 2 ? 'MAX' : 'MIN';
        nodes[i].resize(full ? node.width : l.w, full ? node.height : l.h);
        place(nodes[i], full || side === 'MIN' ? l.x : l.x + node.width - spec.width, l.y);
        nodes[i].constraints = full ? stretch : { horizontal: side, vertical: 'CENTER' };
      });
    }
  }
  const size = `size/${spec.name} height`;
  node.setBoundVariable('height', ctx.kit.metrics[size] === spec.height ? ctx.sizes[size] : null);
}

// One Figma text property per text of the component, named after its layer.
function properties(owner, mains) {
  for (const main of mains) {
    for (const text of main.findAllWithCriteria({ types: ['TEXT'] })) {
      let key = Object.keys(owner.componentPropertyDefinitions).find((k) => k.split('#')[0] === text.name);
      if (!key) key = owner.addComponentProperty(text.name, 'TEXT', text.characters);
      text.componentPropertyReferences = { characters: key };
    }
  }
}

const STYLES = { 400: 'Regular', 500: 'Medium', 600: 'SemiBold', 700: 'Bold' };

async function fontPicker(family) {
  const available = await figma.listAvailableFontsAsync();
  const flat = (s) => s.toLowerCase().replace(/[^a-z]/g, '');
  const picked = {};
  return async (weight) => {
    if (!picked[weight]) {
      const style = STYLES[weight];
      const found = available.find((f) => f.fontName.family === family && flat(f.fontName.style) === flat(style));
      // Veka's font when this computer has it (fonts/LTFlodeNeue in the repository), else Inter.
      picked[weight] = found
        ? found.fontName
        : { family: 'Inter', style: style === 'SemiBold' ? 'Semi Bold' : style };
      await figma.loadFontAsync(picked[weight]);
    }
    return picked[weight];
  };
}

// A frame with one instance of each component over colors, to see the glass. Made once, then only
// completed: what is arranged there stays.
async function preview(page, mains, ctx) {
  let frame = page.children.find((n) => data(n, 'preview') === 'yes');
  if (!frame) {
    frame = figma.createFrame();
    frame.name = 'Preview';
    tag(frame, 'preview', 'yes');
    page.appendChild(frame);
    frame.resize(380, 720);
    frame.x = 640;
    frame.y = 0;
    frame.fills = paints({ color: 'WindowBackground' }, ctx);
    [
      ['#FF3276FF', 20, 40],
      ['#12B4FFFF', 170, 270],
      ['#00F0D0FF', 30, 500],
    ].forEach(([color, x, y]) => {
      const dot = figma.createEllipse();
      dot.name = 'Backdrop';
      frame.appendChild(dot);
      dot.resize(190, 190);
      dot.x = x;
      dot.y = y;
      dot.fills = [plain(color)];
    });
    const list = figma.createFrame();
    list.name = 'Controls';
    frame.appendChild(list);
    list.fills = [];
    list.clipsContent = false;
    list.layoutMode = 'VERTICAL';
    list.itemSpacing = 14;
    list.paddingTop = list.paddingBottom = list.paddingLeft = list.paddingRight = 24;
    list.primaryAxisSizingMode = 'AUTO';
    list.counterAxisSizingMode = 'AUTO';
  }
  const list = frame.children.find((n) => n.name === 'Controls');
  if (!list) return;
  const shown = new Set();
  for (const node of list.children) {
    if (node.type !== 'INSTANCE') continue;
    const main = await node.getMainComponentAsync();
    if (main) shown.add(main.id);
  }
  for (const main of mains) if (!shown.has(main.id)) list.appendChild(main.createInstance());
  frame.resize(Math.max(frame.width, list.width), Math.max(frame.height, list.height));
}

async function buildKit(kit, image) {
  const variables = await writeVariables(kit);
  const ctx = Object.assign({ kit, image, font: await fontPicker(kit.font), shader: await wavesShader() }, variables);
  for (const p of figma.root.children) await p.loadAsync();
  let page = figma.root.children.find((p) => data(p, 'page') === 'kit' || p.name === PAGE);
  if (!page) {
    page = figma.createPage();
    page.name = PAGE;
  }
  tag(page, 'page', 'kit');
  await figma.setCurrentPageAsync(page);
  page.backgrounds = [plain(kit.colors.WindowBackground[theme()])];

  const groups = new Map();
  for (const spec of kit.components) groups.set(spec.name, (groups.get(spec.name) || []).concat(spec));
  let bottom = Math.max(0, ...page.children.filter((n) => data(n, 'component')).map((n) => n.y + n.height + 48));
  const all = [];
  for (const [name, specs] of groups) {
    let owner = page.children.find((n) => data(n, 'component') === name);
    const made = !owner;
    const mains = [];
    for (const spec of specs) {
      let node = owner && (spec.variant ? owner.children.find((n) => n.name === spec.variant) : owner);
      if (!node) {
        node = figma.createComponent();
        node.name = spec.variant || name;
        (owner || page).appendChild(node);
      }
      await build(node, spec, ctx);
      mains.push(node);
    }
    if (specs[0].variant) {
      if (!owner) {
        owner = figma.combineAsVariants(mains, page);
        owner.name = name;
      }
      owner.fills = [];
      owner.layoutMode = 'HORIZONTAL';
      owner.itemSpacing = 24;
      owner.paddingTop = owner.paddingBottom = owner.paddingLeft = owner.paddingRight = 24;
      owner.primaryAxisSizingMode = 'AUTO';
      owner.counterAxisSizingMode = 'AUTO';
    } else {
      owner = mains[0];
    }
    tag(owner, 'component', name);
    properties(owner, mains);
    if (made) {
      owner.x = 0;
      owner.y = bottom;
      bottom += owner.height + 48;
    }
    all.push(...mains);
  }
  await preview(page, all, ctx);
  return ctx.shader !== null;
}

async function switchTheme() {
  const next = theme() === 'dark' ? 'light' : 'dark';
  const { mode, byName } = await collection();
  for (const [name, variable] of byName) {
    const target = byName.get(`${next}/${name}`);
    if (target) variable.setValueForMode(mode, alias(target));
  }
  // A search of the whole file needs every page loaded this way, not one by one.
  await figma.loadAllPagesAsync();
  // Instances follow their component: nothing is overridden on them.
  await wavesShader();
  for (const node of figma.root.findAll((n) => !n.id.startsWith('I') && data(n, 'shader') !== '')) {
    const id = data(node, 'shader');
    node.effects = node.effects.map((e) =>
      e.type === 'SHADER'
        ? Object.assign({}, e, { properties: Object.assign({}, e.properties, { [id]: next === 'dark' ? 0 : 1 }) })
        : e,
    );
  }
  for (const node of figma.root.findAll((n) => !n.id.startsWith('I') && data(n, 'waves') !== '')) {
    node.fills = [waves(JSON.parse(data(node, 'waves'))[next])];
  }
  const background = byName.get(`${next}/WindowBackground`);
  for (const page of figma.root.children) {
    if (data(page, 'page') !== 'kit' || !background) continue;
    const { r, g, b } = background.valuesByMode[mode];
    page.backgrounds = [{ type: 'SOLID', color: { r, g, b } }];
  }
  tag(figma.root, 'theme', next);
  return next;
}

// Plugin

async function download(path) {
  const response = await fetch(SOURCE + path);
  if (!response.ok) throw new Error(`${path}: error ${response.status}`);
  return response;
}

async function run() {
  if (figma.command === 'theme') return `Veka kit: ${await switchTheme()}`;
  const kit = await (await download('figma/kit.json')).json();
  if (kit.schema !== 1) throw new Error('this kit needs a newer plugin, import figma/plugin again');
  const version = /^version = "(.*)"/m.exec(await (await download('Cargo.toml')).text());
  const hashes = new Map();
  const shader = await buildKit(kit, async (file) => {
    if (!hashes.has(file)) {
      const bytes = await (await download(`figma/waves/${file}`)).arrayBuffer();
      hashes.set(file, figma.createImage(new Uint8Array(bytes)).hash);
    }
    return hashes.get(file);
  });
  let note = shader ? 'live waves' : `waves as pictures: no "${SHADER}" shader found`;
  if (shader && kit.shader !== kit.shaderPort) note += ': Veka changed its waves since, update the shader';
  return `Veka kit ${version ? version[1] : ''} is up to date (${note})`;
}

run().then(
  (message) => figma.closePlugin(message),
  (error) => figma.closePlugin(`Veka kit: ${error.message}`),
);
