/* Aperçu web : grammaire volontairement limitée aux exemples documentés. */
(() => {
  'use strict';
  function parse(source) {
    if (source.length > 20000) throw new Error('Limite de 20 000 caractères.');
    const pattern = /\s+|\/\/[^\n]*|"(?:\\.|[^"\\\r\n])*"|[A-Za-z_][A-Za-z_0-9]*|-?\d+(?:\.\d+)?|\+=|-=|[{}():.=,@;]/gy;
    const tokens = [];
    let cursor = 0;
    while (cursor < source.length) {
      pattern.lastIndex = cursor;
      const match = pattern.exec(source);
      if (!match) throw new Error('Ligne ' + source.slice(0, cursor).split('\n').length + ' : caractère non pris en charge.');
      if (!/^(?:\s|\/\/)/.test(match[0])) tokens.push({value: match[0], position: cursor});
      cursor = pattern.lastIndex;
    }
    let i = 0;
    const current = () => tokens[i]?.value;
    const error = (message) => {
      const prefix = source.slice(0, tokens[i]?.position ?? source.length);
      const lines = prefix.split('\n');
      throw new Error('Ligne ' + lines.length + ', colonne ' + (lines.at(-1).length + 1) + ' : ' + message);
    };
    const eat = (value) => current() === value && (++i > 0);
    const take = (value) => { if (!eat(value)) error('« ' + value + ' » attendu.'); };
    const read = (expression, label) => {
      const value = current();
      if (value === undefined || !expression.test(value)) error(label + ' attendu.');
      i++;
      return value;
    };
    const ident = () => read(/^[A-Za-z_]\w*$/, 'un identifiant');
    const number = () => Number(read(/^-?\d+(?:\.\d+)?$/, 'un nombre'));
    const string = () => read(/^"/, 'un texte entre guillemets').slice(1, -1);
    const state = new Map();
    function node(depth) {
      if (depth > 24) error('imbrication maximale atteinte.');
      const kind = ident();
      const model = {kind, children: [], spacing: 0};
      take('(');
      if (kind === 'VStack' || kind === 'HStack') {
        if (eat('spacing')) { take(':'); model.spacing = number(); }
        take(')');
        take('{');
        while (current() !== '}') { model.children.push(node(depth + 1)); eat(';'); }
        take('}');
      } else if (kind === 'Text' || kind === 'Button') {
        model.label = string();
        take(')');
        if (kind === 'Button') {
          take('{');
          const variable = ident();
          if (!state.has(variable)) error('état inconnu « ' + variable + ' ».');
          const operation = read(/^[+-]=$/, '+= ou -=');
          model.action = {variable, amount: number() * (operation === '+=' ? 1 : -1)};
          eat(';');
          take('}');
        }
      } else {
        error('vue non prise en charge « ' + kind + ' ».');
      }
      while (eat('.')) {
        const modifier = ident();
        take('(');
        if (modifier === 'padding') model.padding = number();
        else if (modifier === 'font') {
          take('.');
          take('title');
          model.title = true;
        } else error('modificateur non pris en charge « ' + modifier + ' ».');
        take(')');
      }
      return model;
    }
    take('view');
    const name = ident();
    take('{');
    while (eat('@')) {
      take('State');
      take('var');
      const variable = ident();
      if (state.has(variable)) error('état déjà déclaré « ' + variable + ' ».');
      take('=');
      state.set(variable, number());
      eat(';');
    }
    const root = node(0);
    eat(';');
    take('}');
    if (current() !== undefined) error('l’aperçu attend une seule déclaration view.');
    return {name, root, state};
  }

  function render(program, target) {
    const labels = [];
    const size = value => Math.max(0, Math.min(120, value ?? 0)) + 'px';
    const interpolate = label => label.replace(/\\(\(([A-Za-z_]\w*)\)|["\\nrt])/g, (_, escape, variable) => {
      if (variable !== undefined) {
        if (!program.state.has(variable)) throw new Error('État inconnu dans le texte : ' + variable + '.');
        return String(program.state.get(variable));
      }
      return ({n: '\n', r: '\r', t: '\t', '\\': '\\', '"': '"'})[escape];
    });
    function build(model) {
      const stack = model.kind === 'VStack' || model.kind === 'HStack';
      const button = model.kind === 'Button';
      const element = document.createElement(stack ? 'div' : button ? 'button' : 'span');
      element.style.padding = size(model.padding);
      if (stack) {
        element.className = 'vk-stack';
        element.style.flexDirection = model.kind === 'VStack' ? 'column' : 'row';
        element.style.gap = size(model.spacing);
        element.append(...model.children.map(build));
        return element;
      }
      element.className = (button ? 'vk-button' : 'vk-text') + (model.title ? ' vk-title' : '');
      const update = () => { element.textContent = interpolate(model.label); };
      labels.push(update);
      if (button) {
        element.type = 'button';
        element.addEventListener('click', () => {
          const {variable, amount} = model.action;
          const next = program.state.get(variable) + amount;
          if (Number.isFinite(next)) program.state.set(variable, next);
          labels.forEach(refresh => refresh());
        });
      }
      return element;
    }
    const surface = document.createElement('div');
    surface.className = 'preview-surface';
    surface.append(build(program.root));
    labels.forEach(refresh => refresh());
    target.replaceChildren(surface);
  }
  globalThis.VkPreview = {parse, render};
})();
