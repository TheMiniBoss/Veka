//! [`Program`] : un fichier `.vk` chargé, ses vues, ses données d'hôte, son rechargement à chaud.

use std::cell::RefCell;
use std::collections::HashSet;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use veka_ui::schema::{Params, Schema};
use veka_ui::{Color, Element, State, TimelineState, component_tagged, views};

use crate::ast::{Item, Module, ViewDecl};
use crate::eval::{Cx, ExprKind, Host, Instance, Shared, Vars, build_timeline, check_type, themes};
use crate::{Diagnostic, Val, parse};

thread_local! {
    /// La dernière erreur d'une action (les actions n'ont personne à qui la rendre).
    static RUNTIME: RefCell<Option<Diagnostic>> = const { RefCell::new(None) };
}

pub(crate) fn report(d: Diagnostic) {
    RUNTIME.with(|r| *r.borrow_mut() = Some(d));
}

/// Le préfixe des vues cachées qui portent le contenu des `window` (une espace : aucun nom du
/// fichier ne peut le porter).
pub(crate) const WINDOW_VIEW: &str = "window ";

/// Les réglages d'une `window`, évalués : `(nom, valeur)` dans l'ordre d'écriture.
pub type WindowArgs = Vec<(Option<String>, Val)>;

/// Lit un fichier importé : `import "boutons.vk"` → son texte.
pub type Loader = dyn Fn(&str) -> Result<String, String>;

/// Un fichier `.vk` chargé. Bon marché à cloner : les clones partagent le même fichier.
#[derive(Clone)]
pub struct Program {
    inner: Rc<Inner>,
}

impl std::fmt::Debug for Program {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Program")
            .field("views", &self.view_names())
            .finish()
    }
}

struct Inner {
    shared: RefCell<Rc<Shared>>,
    schema: Rc<Schema>,
    errors: RefCell<Vec<Diagnostic>>,
    /// Les états des vues affichées, pour les ré-évaluer après un rechargement.
    live: RefCell<Vec<State<Vars>>>,
    known: RefCell<HashSet<u64>>,
    host: Rc<Host>,
    loader: Option<Rc<Loader>>,
    imports: RefCell<Vec<String>>,
    /// The views of the file carry the place of their declaration (`set_source_marks`).
    marks: std::cell::Cell<bool>,
}

/// Lit et construit un fichier et ses imports : l'arbre et ses thèmes, ou ses erreurs.
fn compile(
    source: &str,
    schema: &Rc<Schema>,
    loader: Option<&Rc<Loader>>,
) -> (Rc<Shared>, Vec<Diagnostic>, Vec<String>) {
    let (mut module, mut errors) = parse(source);
    crate::imports::resolve_aliases(&mut module);
    // The items of the file itself (the imported ones are added after, already resolved).
    let own = module.items.len();
    let mut imported = Vec::new();
    let mut done: Vec<(String, Option<String>)> = Vec::new();
    let mut todo: Vec<(String, Option<String>, crate::Span)> = module
        .imports()
        .map(|i| (i.path.clone(), i.alias.clone(), i.span))
        .collect();
    while let Some((path, alias, at)) = todo.pop() {
        if done.iter().any(|(p, a)| *p == path && *a == alias) {
            continue;
        }
        done.push((path.clone(), alias.clone()));
        if !imported.contains(&path) {
            imported.push(path.clone());
        }
        let Some(load) = loader else {
            errors.push(Diagnostic::error(
                at,
                format!("`import \"{path}\"` : cet hôte ne lit pas de fichiers"),
            ));
            continue;
        };
        match load(&path) {
            Ok(text) => {
                let (mut m, e) = parse(&text);
                errors.extend(e.into_iter().map(|d| Diagnostic {
                    message: format!("{path} : {}", d.message),
                    ..d
                }));
                todo.extend(
                    m.imports()
                        .map(|i| (crate::imports::nested_path(&path, &i.path), i.alias.clone(), at)),
                );
                crate::imports::resolve_aliases(&mut m);
                // Its own `use`, with its own names.
                let n = m.items.len();
                errors.extend(
                    crate::uses::resolve(&mut m, n, schema)
                        .into_iter()
                        .map(|d| Diagnostic {
                            message: format!("{path} : {}", d.message),
                            ..d
                        }),
                );
                if let Some(a) = &alias {
                    crate::imports::prefix(&mut m, a);
                }
                // Le fichier principal l'emporte sur un nom importé.
                for item in m.items {
                    let clash = match &item {
                        Item::View(v) => module.view(&v.name).is_some(),
                        Item::Func(f) => module.func(&f.name).is_some(),
                        Item::Timeline(t) => module.timeline(&t.name).is_some(),
                        Item::Theme(t) => module.themes().any(|x| x.name == t.name),
                        Item::Window(w) => module.window(&w.name).is_some(),
                        Item::Class(c) => module.class(&c.name).is_some(),
                        Item::Import(_) | Item::Use(_) => true,
                    };
                    if !clash {
                        module.items.push(item);
                    }
                }
            }
            Err(e) => errors.push(Diagnostic::error(at, format!("`import \"{path}\"` : {e}"))),
        }
    }
    // `use lyoka`: the short names of the file's own items, now that every name of the file is known (a
    // view of the file or of an import wins).
    errors.extend(crate::uses::resolve(&mut module, own, schema));
    // Le contenu de chaque `window` devient une vue cachée, évaluée comme les autres.
    let mut own_views: std::collections::HashSet<String> = module.items[..own]
        .iter()
        .filter_map(|i| match i {
            Item::View(v) => Some(v.name.clone()),
            Item::Window(w) => Some(format!("{WINDOW_VIEW}{}", w.name)),
            _ => None,
        })
        .collect();
    own_views.shrink_to_fit();
    let bodies: Vec<Item> = module
        .windows()
        .map(|w| {
            Item::View(ViewDecl {
                name: format!("{WINDOW_VIEW}{}", w.name),
                params: Vec::new(),
                slots: Vec::new(),
                events: Vec::new(),
                states: Vec::new(),
                environments: Vec::new(),
                timelines: Vec::new(),
                clocks: Vec::new(),
                body: w.body.clone(),
                span: w.span,
            })
        })
        .collect();
    module.items.extend(bodies);
    let (themes, theme_errors) = themes(&module, schema);
    errors.extend(theme_errors);
    errors.extend(crate::eval::check(&module, schema));
    let shared = Shared {
        module: Rc::new(module),
        schema: schema.clone(),
        themes,
        loader: loader.cloned(),
        sources: RefCell::default(),
        own_views,
        marks: Default::default(),
    };
    (Rc::new(shared), errors, imported)
}

impl Program {
    /// Charge un fichier avec le schéma de Veka. Les erreurs sont dans [`errors`](Self::errors) :
    /// les vues d'un fichier faux affichent leur erreur.
    pub fn new(source: &str) -> Self {
        Self::build(source, veka_charts::schema::schema(), None)
    }

    /// Comme [`new`](Self::new), avec un schéma augmenté (vues de l'hôte).
    pub fn with_schema(source: &str, schema: Schema) -> Self {
        Self::build(source, schema, None)
    }

    /// Comme [`with_schema`](Self::with_schema) ; `loader` lit les `import "…"` (le cœur ne lit
    /// aucun fichier lui-même).
    pub fn with_loader(
        source: &str,
        schema: Schema,
        loader: impl Fn(&str) -> Result<String, String> + 'static,
    ) -> Self {
        Self::build(source, schema, Some(Rc::new(loader)))
    }

    fn build(source: &str, schema: Schema, loader: Option<Rc<Loader>>) -> Self {
        Self::build_rc(source, Rc::new(schema), loader)
    }

    fn build_rc(source: &str, schema: Rc<Schema>, loader: Option<Rc<Loader>>) -> Self {
        let (shared, errors, imports) = compile(source, &schema, loader.as_ref());
        Self {
            inner: Rc::new(Inner {
                shared: RefCell::new(shared),
                schema,
                errors: RefCell::new(errors),
                live: RefCell::new(Vec::new()),
                known: RefCell::new(HashSet::new()),
                host: Rc::new(Host::default()),
                loader,
                imports: RefCell::new(imports),
                marks: std::cell::Cell::new(false),
            }),
        }
    }

    /// Charge un fichier ; ses erreurs s'il en a.
    pub fn load(source: &str) -> Result<Self, Vec<Diagnostic>> {
        let p = Self::new(source);
        let errors = p.errors();
        if errors.iter().any(Diagnostic::is_error) {
            Err(errors)
        } else {
            Ok(p)
        }
    }

    /// Remplace le fichier. S'il est faux, l'ancien reste affiché et ses erreurs sont rendues.
    /// Les états gardent leurs valeurs (retrouvés par nom) ; les nouveaux prennent la leur.
    pub fn reload(&self, source: &str) -> Result<(), Vec<Diagnostic>> {
        let (shared, errors, imports) = compile(source, &self.inner.schema, self.inner.loader.as_ref());
        *self.inner.errors.borrow_mut() = errors.clone();
        *self.inner.imports.borrow_mut() = imports;
        if errors.iter().any(Diagnostic::is_error) {
            return Err(errors);
        }
        shared.marks.set(self.inner.marks.get());
        *self.inner.shared.borrow_mut() = shared;
        self.refresh();
        Ok(())
    }

    /// The views built from the file's own declarations carry their place (line and column), so a
    /// `source_picker` around them can pick them (a preview in an editor).
    pub fn set_source_marks(&self, on: bool) {
        self.inner.marks.set(on);
        self.inner.shared.borrow().marks.set(on);
    }

    /// Ré-évalue toutes les vues affichées.
    fn refresh(&self) {
        let live: Vec<State<Vars>> = std::mem::take(&mut *self.inner.live.borrow_mut());
        let mut keep = Vec::new();
        for s in live {
            if s.is_alive() {
                s.update(|_| ());
                keep.push(s);
            } else {
                self.inner.known.borrow_mut().remove(&s.to_bits());
            }
        }
        self.inner.live.borrow_mut().extend(keep);
    }

    /// Les fonctions système (`readFile`, `listDir`…) ; sans cela, les appeler est une erreur claire.
    pub fn set_system(&self, system: Rc<dyn crate::System>) {
        *self.inner.host.system.borrow_mut() = Some(system);
        self.refresh();
    }

    /// The folder of the file (`None`: unknown, like a `.vk` embedded in the executable): the views of
    /// plugins resolve their relative resources from it (`System::view_in`).
    pub fn set_source_dir(&self, dir: Option<std::path::PathBuf>) {
        *self.inner.host.source_dir.borrow_mut() = dir;
        self.refresh();
    }

    /// Les données de l'hôte, lues par `model` dans le fichier. Les vues affichées sont ré-évaluées.
    pub fn set_model(&self, model: Val) {
        *self.inner.host.model.borrow_mut() = model;
        self.refresh();
    }

    pub fn model(&self) -> Val {
        self.inner.host.model.borrow().clone()
    }

    /// Reçoit les `emit` qu'aucune vue du fichier n'écoute : `(vue, événement, valeur)`.
    pub fn on_event(&self, f: impl Fn(&str, &str, &Val) + 'static) {
        *self.inner.host.on_event.borrow_mut() = Some(Rc::new(f));
    }

    /// Les erreurs du dernier chargement.
    pub fn errors(&self) -> Vec<Diagnostic> {
        self.inner.errors.borrow().clone()
    }

    /// Les fichiers importés au dernier chargement, et ceux lus par `source(…)` depuis (à surveiller
    /// pour le rechargement à chaud).
    pub fn imports(&self) -> Vec<String> {
        let mut all = self.inner.imports.borrow().clone();
        for p in self.inner.shared.borrow().sources.borrow().keys() {
            if !all.contains(p) {
                all.push(p.clone());
            }
        }
        all
    }

    /// La dernière erreur d'une action, effacée à la lecture.
    pub fn take_runtime_error() -> Option<Diagnostic> {
        RUNTIME.with(|r| r.borrow_mut().take())
    }

    /// Le module chargé (avec ses imports).
    pub fn module(&self) -> Rc<Module> {
        self.inner.shared.borrow().module.clone()
    }

    /// Les noms des vues du fichier.
    pub fn view_names(&self) -> Vec<String> {
        self.module()
            .views()
            .filter(|v| !v.name.starts_with(WINDOW_VIEW))
            .map(|v| v.name.clone())
            .collect()
    }

    /// Les noms des fenêtres déclarées (`window Reglages(…) { … }`).
    pub fn window_names(&self) -> Vec<String> {
        self.module().windows().map(|w| w.name.clone()).collect()
    }

    /// Les réglages de la fenêtre `name` (`title:`, `width:`…), évalués ; `None` si elle n'est pas
    /// déclarée.
    pub fn window_args(&self, name: &str) -> Option<Result<WindowArgs, Diagnostic>> {
        let shared = self.inner.shared.borrow().clone();
        let decl = shared.module.window(name)?;
        let views: crate::eval::ViewFn = {
            let p = self.clone();
            Rc::new(move |n, inst| p.view_with(n, inst))
        };
        let cx = Cx::root(shared.clone(), self.inner.host.clone(), views);
        Some(
            decl.args
                .iter()
                .map(|a| Ok((a.label.clone(), cx.eval(&a.value)?)))
                .collect(),
        )
    }

    /// The `@Observable` classes of the `documentGroup`s of the file (`documentGroup Note(…) { … }`).
    pub fn document_groups(&self) -> Vec<String> {
        self.module()
            .windows()
            .filter(|w| w.document)
            .map(|w| w.name.clone())
            .collect()
    }

    /// A new object of the class `class`, its fields at their first value.
    pub fn new_object(&self, class: &str) -> Result<crate::Obj, String> {
        let shared = self.inner.shared.borrow().clone();
        let decl = shared
            .module
            .class(class)
            .ok_or_else(|| format!("no `@Observable class {class}`"))?
            .clone();
        let views: crate::eval::ViewFn = {
            let p = self.clone();
            Rc::new(move |n, inst| p.view_with(n, inst))
        };
        let cx = Cx::root(shared.clone(), self.inner.host.clone(), views);
        match cx.instantiate(&decl, Vec::new(), decl.span) {
            Ok(Val::Object(o)) => Ok(o),
            Ok(_) => Err(format!("`{class}()` is not an object")),
            Err(d) => Err(d.to_string()),
        }
    }

    /// The object `class` of a file's bytes: its only text field takes the whole text, or the fields come
    /// from a JSON object (those missing keep their first value).
    pub fn object_from_bytes(&self, class: &str, bytes: &[u8]) -> Result<crate::Obj, String> {
        let obj = self.new_object(class)?;
        let fields = obj.fields_untracked();
        if let [(name, Val::Str(_))] = fields.as_slice() {
            let text =
                String::from_utf8(bytes.to_vec()).map_err(|_| "the file is not UTF-8 text".to_owned())?;
            obj.set(name, Val::Str(Rc::from(text)))?;
            return Ok(obj);
        }
        let json: serde_json::Value =
            serde_json::from_slice(bytes).map_err(|e| format!("the file is not valid JSON: {e}"))?;
        let map = json.as_object().ok_or("the file is not a JSON object")?;
        for (name, old) in fields {
            if let Some(v) = map.get(&*name).and_then(|j| crate::value::from_storage(j, &old)) {
                obj.set(&name, v)?;
            }
        }
        Ok(obj)
    }

    /// The bytes of an object, as [`object_from_bytes`](Self::object_from_bytes) reads them.
    pub fn object_to_bytes(&self, obj: &crate::Obj) -> Result<Vec<u8>, String> {
        let fields = obj.fields_untracked();
        if let [(_, Val::Str(t))] = fields.as_slice() {
            return Ok(t.as_bytes().to_vec());
        }
        let mut map = serde_json::Map::new();
        for (name, v) in fields {
            let j =
                crate::value::to_storage(&v).ok_or_else(|| format!("the field `{name}` cannot be saved"))?;
            map.insert(name.to_string(), j);
        }
        serde_json::to_vec_pretty(&serde_json::Value::Object(map)).map_err(|e| e.to_string())
    }

    /// The window of a document of `documentGroup class`, showing `obj` (given to its views by
    /// `@Environment(Class.self)`).
    pub fn document_view(&self, obj: &crate::Obj) -> Element {
        let key = format!("{}{}", crate::eval::ENV_PREFIX, obj.class());
        crate::value::give_object(self.window_view(obj.class()), &key, obj.clone())
    }

    /// Le contenu de la fenêtre `name`, comme une vue.
    pub fn window_view(&self, name: &str) -> Element {
        self.view(&format!("{WINDOW_VIEW}{name}"))
    }

    /// La vue `name` du fichier, comme une vue composée de Veka (avec ses états). Ses `@Param`
    /// prennent leur valeur par défaut.
    pub fn view(&self, name: &str) -> Element {
        self.view_with(name, Instance::default())
    }

    /// La vue `name` avec des valeurs pour ses `@Param`.
    pub fn view_with_params<K: Into<String>>(
        &self,
        name: &str,
        params: impl IntoIterator<Item = (K, Val)>,
    ) -> Element {
        let inst = Instance {
            params: params.into_iter().map(|(k, v)| (k.into(), v)).collect(),
            ..Default::default()
        };
        self.view_with(name, inst)
    }

    pub(crate) fn view_with(&self, name: &str, inst: Instance) -> Element {
        let program = self.clone();
        let name: Rc<str> = name.into();
        let inst = Rc::new(inst);
        let props = Rc::new(ViewProps {
            shared: self.inner.shared.borrow().clone(),
            inst: inst.clone(),
        });
        veka_ui::component_with_props(tag(&name), "vk", props, move || program.render(&name, &inst))
    }

    fn render(&self, name: &str, inst: &Instance) -> Element {
        let shared = self.inner.shared.borrow().clone();
        let Some(decl) = shared.module.view(name) else {
            let names = shared.module.views().map(|v| v.name.as_str());
            let msg = format!(
                "vue `{name}` absente du fichier{}",
                crate::eval::suggest(name, names)
            );
            return error_element(&msg);
        };
        let views: crate::eval::ViewFn = {
            let p = self.clone();
            Rc::new(move |n, inst| p.view_with(n, inst))
        };
        let mut base = Cx::root(shared.clone(), self.inner.host.clone(), views);
        base.view = Rc::from(name);
        base.language = Some(crate::eval::Language::of_the_view());
        base.slots = Rc::new(inst.slots.clone());
        base.handlers = inst.handlers.clone();
        // Les paramètres : ceux de l'appelant, sinon leur défaut.
        let mut params = Vars::default();
        for p in &decl.params {
            let v = match inst.params.get(&p.name) {
                Some(v) => v.clone(),
                None => match &p.default {
                    Some(d) => {
                        let cx = Cx {
                            params: Rc::new(params.clone()),
                            ..base.clone()
                        };
                        match cx.eval(d).and_then(|v| check_type(&p.ty, v, d.span)) {
                            Ok(v) => v,
                            Err(e) => return error_element(&e.to_string()),
                        }
                    }
                    None => return error_element(&format!("`{name}` : le paramètre `{}` manque", p.name)),
                },
            };
            params.insert(p.name.clone(), v);
        }
        // `@Environment(Document.self) var doc`: the object put above by `.environment(doc)`.
        for e in &decl.environments {
            if let Some(k) = e.ty.strip_prefix("\\.") {
                match k {
                    "undoManager" => {
                        params.insert(e.name.clone(), Val::Str(Rc::from(crate::eval::UNDO_MANAGER)));
                        continue;
                    }
                    _ => {
                        return error_element(&format!(
                            "`{name}` : `\\.{k}` inconnu dans `@Environment` (`\\.undoManager`)"
                        ));
                    }
                }
            }
            let key = format!("{}{}", crate::eval::ENV_PREFIX, e.ty);
            match veka_ui::Environment::named(&key).and_then(|v| v.downcast_ref::<Val>().cloned()) {
                Some(v) => {
                    params.insert(e.name.clone(), v);
                }
                None => {
                    return error_element(&format!(
                        "`{name}` : aucun `{}` n'est donné au-dessus de cette vue (`.environment({})`)",
                        e.ty, e.name
                    ));
                }
            }
        }
        base.params = Rc::new(params);
        // Les valeurs initiales, dans l'ordre : chacune voit les précédentes.
        let init = |only_missing: Option<&Vars>| -> Result<Vars, Diagnostic> {
            let mut pre = Vars::default();
            for s in &decl.states {
                if let Some(v) = only_missing.and_then(|m| m.get(&s.name)) {
                    pre.insert(s.name.clone(), v.clone());
                    continue;
                }
                let cx = Cx {
                    pre: Rc::new(pre.clone()),
                    ..base.clone()
                };
                let v = cx.eval(&s.init)?;
                let v = check_type(&s.ty, v, s.init.span)?;
                // `@AppStorage`: the kept value, if it has the type of the default.
                let v = match &s.storage {
                    Some(st) => veka_ui::storage_read_current(st.scene, &st.key)
                        .and_then(|j| crate::value::from_storage(&j, &v))
                        .unwrap_or(v),
                    None => v,
                };
                pre.insert(s.name.clone(), v);
            }
            Ok(pre)
        };
        let mut first_err = None;
        let vars = State::new_with(|| match init(None) {
            Ok(v) => v,
            Err(d) => {
                first_err = Some(d);
                Vars::default()
            }
        });
        if let Some(d) = first_err {
            return error_element(&d.to_string());
        }
        if self.inner.known.borrow_mut().insert(vars.to_bits()) {
            self.inner.live.borrow_mut().push(vars);
        }
        // Après un rechargement : les états nouveaux prennent leur valeur initiale.
        let missing = decl
            .states
            .iter()
            .any(|s| !vars.with(|m| m.contains_key(&s.name)));
        if missing {
            match init(Some(&vars.get())) {
                Ok(all) => vars.update(|m| {
                    for (k, v) in all {
                        m.entry(k).or_insert(v);
                    }
                }),
                Err(d) => return error_element(&d.to_string()),
            }
        }
        sync_storage(vars, decl);
        let cx = Cx {
            vars: Some(vars),
            ..base
        };
        if decl.timelines.is_empty() && decl.clocks.is_empty() {
            return body(cx, decl);
        }
        // Les timelines et horloges sont des états par ordre : une vue intérieure, recréée si leur
        // liste change, les garde (les `@State` restent dans la vue extérieure).
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for t in &decl.timelines {
            t.name.hash(&mut h);
            crate::print_expr(&t.init).hash(&mut h);
        }
        decl.clocks.hash(&mut h);
        let decl = Rc::new(decl.clone());
        component_tagged(h.finish(), "vk-timelines", move || timelines(cx.clone(), &decl))
    }
}

/// What a view of the file is made from: its program, as last read, and what its caller gives it.
struct ViewProps {
    shared: Rc<Shared>,
    inst: Rc<Instance>,
}

impl veka_ui::ComponentProps for ViewProps {
    fn same(&self, new: &Self) -> bool {
        Rc::ptr_eq(&self.shared, &new.shared) && self.inst.same(&new.inst)
    }
}

/// `@AppStorage` and `@SceneStorage`: takes the values changed in the store elsewhere (another view), and
/// writes the view's changes to it.
fn sync_storage(vars: State<Vars>, decl: &ViewDecl) {
    let stored: Vec<_> = decl
        .states
        .iter()
        .filter_map(|s| s.storage.as_ref().map(|st| (s.name.clone(), st)))
        .collect();
    if stored.is_empty() {
        return;
    }
    for (name, st) in &stored {
        let Some(j) = veka_ui::storage_read_current(st.scene, &st.key) else {
            continue;
        };
        let now = vars.with(|m| m.get(name).cloned());
        if let Some(new) = now.as_ref().and_then(|v| crate::value::from_storage(&j, v))
            && now.as_ref() != Some(&new)
        {
            vars.update_quietly(|m| {
                m.insert(name.clone(), new);
            });
        }
    }
    let writers: Vec<_> = stored
        .iter()
        .map(|(name, st)| (name.clone(), veka_ui::storage_writer_current(st.scene, &st.key)))
        .collect();
    vars.on_write(move |m: &Vars| {
        for (name, write) in &writers {
            if let Some(j) = m.get(name).and_then(crate::value::to_storage) {
                write(j);
            }
        }
    });
}

fn tag(name: &str) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    name.hash(&mut h);
    h.finish()
}

/// Crée les `@Timeline` et `@Clock`, puis évalue le corps.
fn timelines(mut cx: Cx, decl: &ViewDecl) -> Element {
    for t in &decl.timelines {
        let made = match &t.init.kind {
            ExprKind::Call {
                callee,
                args,
                trailing: None,
            } => match &callee.kind {
                ExprKind::Ident(n) => match cx.shared.module.timeline(n) {
                    Some(td) => build_timeline(&cx, td, args),
                    None => Err(Diagnostic::error(callee.span, format!("timeline `{n}` inconnue"))),
                },
                _ => Err(Diagnostic::error(
                    t.init.span,
                    "`@Timeline var p = Nom(…)` attendu",
                )),
            },
            ExprKind::Ident(n) => match cx.shared.module.timeline(n) {
                Some(td) => build_timeline(&cx, td, &[]),
                None => Err(Diagnostic::error(t.init.span, format!("timeline `{n}` inconnue"))),
            },
            _ => Err(Diagnostic::error(
                t.init.span,
                "`@Timeline var p = Nom(…)` attendu",
            )),
        };
        let (timeline, autoplay) = match made {
            Ok(x) => x,
            Err(d) => return error_element(&d.to_string()),
        };
        let tl = if autoplay {
            TimelineState::playing(timeline)
        } else {
            TimelineState::new(timeline)
        };
        cx.locals.push((Rc::from(t.name.as_str()), Val::Timeline(tl)));
    }
    for c in &decl.clocks {
        let tl = TimelineState::playing(veka_anima::Timeline::new().length(1.0e7));
        cx.locals
            .push((Rc::from(c.as_str()), Val::Float(tl.time() as f64)));
    }
    body(cx, decl)
}

/// Le corps d'une vue : un élément, ou une pile verticale s'il y en a plusieurs.
fn body(mut cx: Cx, decl: &ViewDecl) -> Element {
    cx.tl_handlers = Rc::new(RefCell::new(Vec::new()));
    let r = cx.body(&decl.body);
    // Un seul rappel par timeline : il appelle ceux de ses `.onTimelineEvent`.
    let mut handlers = cx.tl_handlers.borrow_mut().drain(..).collect::<Vec<_>>();
    while let Some((tl, _, _)) = handlers.first().cloned() {
        let (mine, rest): (Vec<_>, Vec<_>) = handlers
            .into_iter()
            .partition(|(t, _, _)| t.to_bits() == tl.to_bits());
        handlers = rest;
        tl.on_event(move |name| {
            for (_, filter, h) in &mine {
                if filter.as_deref().is_none_or(|f| f == name) {
                    h(Val::Str(name.into()));
                }
            }
        });
    }
    match r {
        Ok(mut items) if items.len() == 1 && !crate::eval::several(&decl.body, false) => {
            items.pop().unwrap_or_else(|| views::Text(""))
        }
        Ok(items) => cx
            .shared
            .schema
            .build("VStack", Params::new(), items)
            .unwrap_or_else(|e| error_element(&e.to_string())),
        Err(d) => error_element(&d.to_string()),
    }
}

/// Ce qu'affiche une vue fausse : son erreur, en rouge.
/// Ce que garde un `VkPreview` : le fichier compilé, le texte et la vue qu'il a, ses erreurs.
pub(crate) struct Preview {
    program: Program,
    source: Rc<str>,
    view: Rc<str>,
    folder: Option<Rc<str>>,
    document: Rc<str>,
    errors: Vec<String>,
    /// Which program this is: a new one (another view, folder or document) starts its views fresh.
    generation: u64,
}

/// The number of the next [`Preview`] program.
static PREVIEW_GENERATION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The functions of the plugins of a host's system (`prefix.name`), for a previewed file.
struct PluginsOnly(Rc<dyn crate::System>);

impl crate::System for PluginsOnly {
    fn call(&self, name: &str, args: &[Val]) -> Option<Result<Val, String>> {
        if name.contains('.') {
            self.0.call(name, args)
        } else {
            None
        }
    }

    fn view(
        &self,
        name: &str,
        args: &[(Option<String>, Val)],
        children: Vec<Element>,
    ) -> Option<Result<Element, String>> {
        self.0.view(name, args, children)
    }

    fn view_in(
        &self,
        name: &str,
        args: &[(Option<String>, Val)],
        children: Vec<Element>,
        source_dir: Option<&std::path::Path>,
    ) -> Option<Result<Element, String>> {
        self.0.view_in(name, args, children, source_dir)
    }
}

/// `VkPreview(source: code, view: "Verre", params: { … })` : compile le texte et affiche la vue. Un texte
/// faux affiche ses erreurs en bandeau par-dessus le dernier aperçu valide (les états sont gardés).
///
/// `view: ""` (ou absent) : la vue `App`, sinon la dernière du texte. `folder: "/chemin/du/projet"` : les
/// `import "…"` du texte sont lus depuis ce dossier (l'éditeur affiche un projet qui n'est pas le sien).
///
/// `document: path`: the document the text comes from. Another one starts the preview fresh, even with the
/// same views, instead of taking the states of the document shown before.
///
/// `window: true` or `window: "Main"`: the view in its window, as the app opens it (the first `window` of
/// the file, the one named, or a default window when the file has none), drawn by `WindowPreview` with the
/// title bar of `platform: .windows / .macos / .current`. `size: [l, h]` or `size: $taille` sets the size
/// of the content; the handle of the window gives the new size back to `$taille`. `fit: [l, h]`: the room there
/// is. A window whose size nothing says (neither the file nor `size:`) is no larger, bar included.
pub(crate) fn preview(
    shared: &Shared,
    system: Option<Rc<dyn crate::System>>,
    host_dir: Option<std::path::PathBuf>,
    args: &[(Option<String>, Val)],
    cache: &crate::ast::Cache,
) -> Result<Element, String> {
    let arg = |name: &str| {
        args.iter()
            .find(|(l, _)| l.as_deref() == Some(name))
            .map(|(_, v)| v)
    };
    if let Some((Some(l), _)) = args.iter().find(|(l, _)| {
        !matches!(
            l.as_deref(),
            Some(
                "source" | "view" | "params" | "folder" | "document" | "window" | "platform" | "size" | "fit"
            )
        )
    }) {
        return Err(format!(
            "`VkPreview` n'a pas de paramètre `{l}` (source, view, params, folder, document, window, platform, size, fit)"
        ));
    }
    let Some(Val::Str(source)) = arg("source") else {
        return Err("`VkPreview(source: texte, view: \"Vue\")` : le texte `.vk` manque".into());
    };
    let view: Rc<str> = match arg("view") {
        None => "".into(),
        Some(Val::Str(v)) => v.clone(),
        Some(v) => {
            return Err(format!(
                "`VkPreview` : `view` attend un nom de vue, trouvé {}",
                v.type_name()
            ));
        }
    };
    let folder: Option<Rc<str>> = match arg("folder") {
        None => None,
        Some(Val::Str(f)) if f.is_empty() => None,
        Some(Val::Str(f)) => Some(f.clone()),
        Some(v) => {
            return Err(format!(
                "`VkPreview` : `folder` attend un chemin, trouvé {}",
                v.type_name()
            ));
        }
    };
    let document: Rc<str> = match arg("document") {
        None => "".into(),
        Some(Val::Str(d)) => d.clone(),
        Some(v) => {
            return Err(format!(
                "`VkPreview` : `document` attend un texte, trouvé {}",
                v.type_name()
            ));
        }
    };
    let params: Vec<(String, Val)> = match arg("params") {
        None => Vec::new(),
        Some(Val::Record(r)) => r.iter().map(|(k, v)| (k.to_string(), v.clone())).collect(),
        Some(v) => {
            return Err(format!(
                "`VkPreview` : `params` attend un enregistrement, trouvé {}",
                v.type_name()
            ));
        }
    };
    let messages = |e: &[Diagnostic]| -> Vec<String> {
        e.iter()
            .filter(|d| d.is_error())
            .map(ToString::to_string)
            .collect()
    };
    let mut slot = cache.preview.borrow_mut();
    match slot.as_mut() {
        Some(p) if p.view == view && p.folder == folder && p.document == document => {
            if p.source != *source {
                p.source = source.clone();
                p.errors = match p.program.reload(source) {
                    Ok(()) => Vec::new(),
                    Err(e) => messages(&e),
                };
            }
        }
        _ => {
            let loader = match (&folder, &shared.loader) {
                (Some(dir), Some(base)) => {
                    let (dir, base) = (dir.clone(), base.clone());
                    Some(Rc::new(move |p: &str| {
                        let full = if p.starts_with('/') || p.contains(':') {
                            p.to_string()
                        } else {
                            format!("{}/{p}", dir.trim_end_matches('/'))
                        };
                        base(&full)
                    }) as Rc<Loader>)
                }
                _ => shared.loader.clone(),
            };
            let program = Program::build_rc(source, shared.schema.clone(), loader);
            // The functions of the loaded plugins (`prefix.name(…)`), and nothing else of the host: the
            // previewed file does not reach the files or the dialogs of the app that shows it.
            if let Some(system) = system {
                program.set_system(Rc::new(PluginsOnly(system)));
            }
            // The previewed file's folder, for the views of plugins (else the folder of the file that shows it).
            let dir = folder
                .as_ref()
                .map(|f| std::path::PathBuf::from(&**f))
                .or_else(|| host_dir.clone());
            program.set_source_dir(dir);
            // Its views can be picked in the editor (`.sourcePicker`).
            program.set_source_marks(true);
            let errors = messages(&program.errors());
            *slot = Some(Box::new(Preview {
                program,
                source: source.clone(),
                view: view.clone(),
                folder: folder.clone(),
                document: document.clone(),
                errors,
                generation: PREVIEW_GENERATION.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            }));
        }
    }
    let p = slot.as_ref().expect("posé juste avant");
    let name = if view.is_empty() {
        let names = p.program.view_names();
        names
            .iter()
            .find(|n| *n == "App")
            .or(names.last())
            .cloned()
            .unwrap_or_default()
    } else {
        view.to_string()
    };
    // `window: true` or `window: "Nom"`: the view in its window, drawn as on the platform.
    let window: Option<Option<Rc<str>>> = match arg("window") {
        None | Some(Val::Bool(false)) => None,
        Some(Val::Bool(true)) => Some(None),
        Some(Val::Str(n)) => Some(Some(n.clone())),
        Some(v) => {
            return Err(format!(
                "`VkPreview` : `window` attend `true` ou le nom d'une `window`, trouvé {}",
                v.type_name()
            ));
        }
    };
    let shown = match &window {
        None => p.program.view_with_params(&name, params),
        Some(asked) => {
            let windows = p.program.window_names();
            let declared = match asked {
                Some(n) if windows.iter().any(|w| **w == **n) => Some(n.to_string()),
                Some(n) => return Err(format!("`VkPreview` : pas de `window {n}` dans le fichier")),
                // The window of the view shown: the first one declared.
                None => windows.first().cloned(),
            };
            // Neither the file nor the user says the size of the window.
            let mut unsized_window = true;
            let mut settings = match &declared {
                Some(w) => match p.program.window_args(w) {
                    Some(Ok(args)) => {
                        unsized_window = !args
                            .iter()
                            .any(|(l, _)| matches!(l.as_deref(), Some("width" | "height")));
                        crate::window_settings(w, &args).map_err(|e| format!("`window {w}` : {e}"))?
                    }
                    Some(Err(d)) => return Err(d.to_string()),
                    None => veka_ui::window::PreviewWindow::new(w.as_str()),
                },
                None => veka_ui::window::PreviewWindow::new(name.as_str()),
            };
            settings.style = match arg("platform") {
                None => veka_ui::window::TitleBarStyle::native(),
                Some(v) => match v.enum_name() {
                    Some("current") => veka_ui::window::TitleBarStyle::native(),
                    Some("windows") => veka_ui::window::TitleBarStyle::Windows,
                    Some("macos" | "macOS" | "mac") => veka_ui::window::TitleBarStyle::Mac,
                    _ => {
                        return Err(
                            "`VkPreview` : `platform` attend `.windows`, `.macos` ou `.current`".into(),
                        );
                    }
                },
            };
            // `size: [l, h]` or `size: $taille`: the size of the content, given back by the handle.
            let mut binding = None;
            match arg("size") {
                None => {}
                Some(Val::Binding(b)) => {
                    if let Some(s) = crate::window::size_val(&Val::from_binding(&(b.get)())) {
                        settings.size = s;
                        unsized_window = false;
                    }
                    binding = Some(b.clone());
                }
                Some(v) => {
                    settings.size = crate::window::size_val(v)
                        .ok_or("`VkPreview` : `size` attend `[largeur, hauteur]` ou `$taille`")?;
                    unsized_window = false;
                }
            }
            if let Some(room) = arg("fit").and_then(crate::window::size_val)
                && unsized_window
            {
                settings = settings.fitting(room);
            }
            // The content of the window: the view asked, else the window's own.
            let content = match &declared {
                Some(w) if view.is_empty() => p.program.window_view(w),
                _ => p.program.view_with_params(&name, params),
            };
            veka_ui::window::WindowPreview(settings, content, move |s| {
                if let Some(b) = &binding {
                    let v = |n: f32| Val::Int(n.round() as i64);
                    (b.set)(Val::Array(Rc::new(vec![v(s.width), v(s.height)])).to_binding());
                }
            })
        }
    };
    // Another program, view or window is another component, with its own states: the same view edited
    // keeps them.
    let shown = shown.id(format!("{}:{name}:{window:?}", p.generation));
    // Behind its errors, the last preview that worked is dimmed; the errors stay easy to read.
    let shown = shown.opacity(if p.errors.is_empty() { 1.0 } else { STALE_PREVIEW });
    let lines: Vec<Element> = p
        .errors
        .iter()
        .take(5)
        .map(|e| {
            views::Text(e.clone())
                .font(veka_ui::Font::Footnote)
                .foreground(Color::White)
        })
        .collect();
    let texte = views::stack(veka_ui::Axis::Vertical, Some(4.0), lines);
    let bandeau = views::stack(veka_ui::Axis::Horizontal, Some(0.0), vec![texte, views::Spacer()])
        .padding(8)
        .background(Color::Red);
    // Toujours la même forme d'arbre : l'aperçu garde ses états quand le bandeau paraît.
    let dessus = if p.errors.is_empty() {
        Vec::new()
    } else {
        vec![bandeau, views::Spacer()]
    };
    let dessus = views::stack(veka_ui::Axis::Vertical, Some(0.0), dessus);
    // The preview stays in the place it is given: a previewed view larger than it (or drawn outside its
    // own frame) is cut there, instead of going over the editor around it. Menus it opens still go over.
    Ok(views::stack(veka_ui::Axis::Depth, None, vec![shown, dessus]).clipped())
}

/// The opacity of a preview older than its text, which has errors.
const STALE_PREVIEW: f32 = 0.4;

pub(crate) fn error_element(msg: &str) -> Element {
    views::Text(msg.to_string())
        .foreground(Color::White)
        .padding(8)
        .background(Color::Red)
}
