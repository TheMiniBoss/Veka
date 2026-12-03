(() => {
  'use strict';
  const theme = document.querySelector('[data-theme-toggle]');
  function applyTheme(value) {
    document.documentElement.dataset.theme = value;
    theme.textContent = value === 'dark' ? 'Mode clair' : 'Mode sombre';
  }
  let saved;
  try { saved = localStorage.getItem('veka-theme'); } catch {}
  applyTheme(saved === 'light' ? 'light' : 'dark');
  const stage = document.querySelector('.stage');
  if (stage) {
    const artwork = new Image();
    artwork.addEventListener('load', () => stage.classList.add('has-waves'));
    artwork.src = 'assets/waves-dark.webp';
  }
  theme.addEventListener('click', () => {
    const value = document.documentElement.dataset.theme === 'dark' ? 'light' : 'dark';
    applyTheme(value);
    try { localStorage.setItem('veka-theme', value); } catch {}
  });

  const editor = document.querySelector('#source');
  if (!editor) return;
  const samples = {
    counter: 'view Compteur {\n    @State var clics = 0\n\n    VStack(spacing: 16) {\n        Text("Bonjour Veka").font(.title)\n        Button("Clics : \\(clics)") {\n            clics += 1\n        }\n    }\n    .padding(24)\n}',
    layout: 'view App {\n    VStack(spacing: 14) {\n        Text("Deux axes").font(.title)\n        HStack(spacing: 22) {\n            Text("Gauche")\n            Text("Droite")\n        }\n    }\n    .padding(20)\n}',
    stepper: 'view App {\n    @State var valeur = 0\n\n    VStack(spacing: 14) {\n        Text("Valeur : \\(valeur)").font(.title)\n        HStack(spacing: 12) {\n            Button("−") { valeur -= 1 }\n            Button("+") { valeur += 1 }\n        }\n    }\n    .padding(20)\n}'
  };
  const preset = document.querySelector('#preset');
  const status = document.querySelector('#status');
  const preview = document.querySelector('#preview');
  const drafts = new Map();
  let active = preset.value;

  function run() {
    try {
      const program = VkPreview.parse(editor.value);
      VkPreview.render(program, preview);
      status.dataset.error = 'false';
      status.textContent = program.name + ' · Aperçu web d’un sous-ensemble de .vk.';
    } catch (error) {
      status.dataset.error = 'true';
      status.textContent = error.message + ' Le dernier rendu valide reste affiché.';
    }
  }
  preset.addEventListener('change', () => {
    drafts.set(active, editor.value);
    active = preset.value;
    editor.value = drafts.get(active) ?? samples[active];
    run();
  });
  document.querySelector('#run').addEventListener('click', run);
  editor.addEventListener('keydown', (event) => {
    if ((event.ctrlKey || event.metaKey) && event.key === 'Enter') {
      event.preventDefault();
      run();
    }
  });
  editor.value = samples[active];
  run();
})();
