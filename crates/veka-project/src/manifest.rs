//! Le manifeste d'un projet : un seul enregistrement `.vk`.
//!
//! ```text
//! // MonApp.veka
//! {
//!     nom: "MonApp",
//!     id: "com.exemple.monapp",
//!     version: "1.0.0",
//!     entree: "Sources/App.vk",
//!     vue: "App",
//!     fenetre: { titre: "MonApp", largeur: 800, hauteur: 600 },
//!     plateformes: ["windows", "macos", "web"],
//!     icone: "Ressources/Icone.png",
//!     couleurs: "Ressources/Couleurs.vk",
//!     addons: [{ id: "theminiboss/fireworks", version: "^1.2" }],
//!     plugins: [{ id: "veka/sfml", version: "^1.0" }],
//!     documents: [{ nom: "Note", extensions: ["note"] }],
//! }
//! ```

use veka_lang::ast::{Expr, ExprKind, StrPart};
use veka_lang::{Diagnostic, parse_expr};

use crate::addon::{Dependency, dependencies, dependencies_source};

/// Une plateforme d'export.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    Windows,
    MacOs,
    Web,
}

impl Platform {
    pub const ALL: [Platform; 3] = [Platform::Windows, Platform::MacOs, Platform::Web];

    pub fn name(self) -> &'static str {
        match self {
            Platform::Windows => "windows",
            Platform::MacOs => "macos",
            Platform::Web => "web",
        }
    }

    pub fn from_name(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.name() == s)
    }
}

/// La fenêtre ouverte au lancement.
#[derive(Clone, Debug, PartialEq)]
pub struct WindowSpec {
    pub titre: String,
    pub largeur: u32,
    pub hauteur: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Manifest {
    pub nom: String,
    pub id: String,
    pub version: String,
    /// Le fichier `.vk` d'entrée, relatif à la racine du projet.
    pub entree: String,
    /// La vue affichée dans la fenêtre.
    pub vue: String,
    pub fenetre: WindowSpec,
    pub plateformes: Vec<Platform>,
    pub icone: Option<String>,
    pub couleurs: Option<String>,
    /// The add-ons this project activates (see `Library`).
    pub addons: Vec<Dependency>,
    /// The plugins this project activates.
    pub plugins: Vec<Dependency>,
    /// The kinds of documents the app opens (a `DocumentGroup` app): a double-click on their files opens
    /// it (`CFBundleDocumentTypes` on macOS).
    pub documents: Vec<DocumentSpec>,
}

/// A kind of document of the app: its name and its extensions (without dot).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocumentSpec {
    pub nom: String,
    pub extensions: Vec<String>,
}

impl Manifest {
    /// Un manifeste par défaut pour un nouveau projet.
    pub fn new(nom: &str) -> Self {
        let slug: String = nom
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .collect::<String>()
            .to_lowercase();
        Self {
            nom: nom.to_string(),
            id: format!("com.exemple.{}", if slug.is_empty() { "app" } else { &slug }),
            version: "1.0.0".into(),
            entree: "Sources/App.vk".into(),
            vue: "App".into(),
            fenetre: WindowSpec {
                titre: nom.to_string(),
                largeur: 800,
                hauteur: 600,
            },
            plateformes: vec![Platform::Windows, Platform::MacOs],
            icone: None,
            couleurs: None,
            addons: Vec::new(),
            plugins: Vec::new(),
            documents: Vec::new(),
        }
    }

    /// Lit un manifeste ; toutes les erreurs sont rendues, avec leur position.
    pub fn parse(source: &str) -> Result<Self, Vec<Diagnostic>> {
        let expr = parse_expr(source).map_err(|e| vec![e])?;
        let ExprKind::Record(fields) = &expr.kind else {
            return Err(vec![Diagnostic::error(
                expr.span,
                "le manifeste est un enregistrement : `{ nom: \"…\", … }`",
            )]);
        };
        let mut errs = Vec::new();
        let get = |name: &str| fields.iter().find(|(k, _)| k == name).map(|(_, v)| v);
        let text = |name: &str, errs: &mut Vec<Diagnostic>| -> Option<String> {
            match get(name) {
                None => {
                    errs.push(Diagnostic::error(expr.span, format!("champ `{name}` manquant")));
                    None
                }
                Some(e) => string(e).or_else(|| {
                    errs.push(Diagnostic::error(e.span, format!("`{name}` doit être un texte")));
                    None
                }),
            }
        };
        let nom = text("nom", &mut errs);
        let id = text("id", &mut errs);
        let version = text("version", &mut errs);
        let entree = text("entree", &mut errs);
        let vue = text("vue", &mut errs);

        let fenetre = match get("fenetre") {
            None => Some(WindowSpec {
                titre: nom.clone().unwrap_or_default(),
                largeur: 800,
                hauteur: 600,
            }),
            Some(e) => window(e, nom.as_deref().unwrap_or(""), &mut errs),
        };

        let plateformes = match get("plateformes") {
            None => Some(vec![Platform::Windows, Platform::MacOs]),
            Some(Expr {
                kind: ExprKind::Array(items),
                ..
            }) => {
                let mut out = Vec::new();
                for it in items {
                    match string(it).and_then(|s| Platform::from_name(&s)) {
                        Some(p) if !out.contains(&p) => out.push(p),
                        Some(_) => {}
                        None => errs.push(Diagnostic::error(
                            it.span,
                            "plateforme inconnue (windows, macos ou web)",
                        )),
                    }
                }
                Some(out)
            }
            Some(e) => {
                errs.push(Diagnostic::error(
                    e.span,
                    "`plateformes` est un tableau de textes",
                ));
                None
            }
        };
        let optional = |name: &str, errs: &mut Vec<Diagnostic>| match get(name) {
            None => None,
            Some(e) => string(e).or_else(|| {
                errs.push(Diagnostic::error(e.span, format!("`{name}` doit être un texte")));
                None
            }),
        };
        let icone = optional("icone", &mut errs);
        let couleurs = optional("couleurs", &mut errs);
        let addons = get("addons").map_or_else(Vec::new, |e| dependencies(e, "addons", &mut errs));
        let plugins = get("plugins").map_or_else(Vec::new, |e| dependencies(e, "plugins", &mut errs));
        let documents = get("documents").map_or_else(Vec::new, |e| documents(e, &mut errs));
        for (k, v) in fields {
            const KNOWN: [&str; 12] = [
                "documents",
                "addons",
                "plugins",
                "nom",
                "id",
                "version",
                "entree",
                "vue",
                "fenetre",
                "plateformes",
                "icone",
                "couleurs",
            ];
            if !KNOWN.contains(&k.as_str()) {
                errs.push(Diagnostic::warning(v.span, format!("champ `{k}` inconnu")));
            }
        }
        if errs.iter().any(Diagnostic::is_error) {
            return Err(errs);
        }
        Ok(Self {
            nom: nom.unwrap(),
            id: id.unwrap(),
            version: version.unwrap(),
            entree: entree.unwrap(),
            vue: vue.unwrap(),
            fenetre: fenetre.unwrap(),
            plateformes: plateformes.unwrap(),
            icone,
            couleurs,
            addons,
            plugins,
            documents,
        })
    }

    /// Le texte `.vk` du manifeste ; `parse(to_source())` redonne le même manifeste.
    pub fn to_source(&self) -> String {
        let q = |s: &str| format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""));
        let mut s = String::from("{\n");
        s += &format!(
            "    nom: {},\n    id: {},\n    version: {},\n",
            q(&self.nom),
            q(&self.id),
            q(&self.version)
        );
        s += &format!("    entree: {},\n    vue: {},\n", q(&self.entree), q(&self.vue));
        s += &format!(
            "    fenetre: {{ titre: {}, largeur: {}, hauteur: {} }},\n",
            q(&self.fenetre.titre),
            self.fenetre.largeur,
            self.fenetre.hauteur
        );
        let p: Vec<String> = self.plateformes.iter().map(|p| q(p.name())).collect();
        s += &format!("    plateformes: [{}],\n", p.join(", "));
        if let Some(i) = &self.icone {
            s += &format!("    icone: {},\n", q(i));
        }
        if let Some(c) = &self.couleurs {
            s += &format!("    couleurs: {},\n", q(c));
        }
        if !self.addons.is_empty() {
            s += &format!("    addons: {},\n", dependencies_source(&self.addons));
        }
        if !self.plugins.is_empty() {
            s += &format!("    plugins: {},\n", dependencies_source(&self.plugins));
        }
        if !self.documents.is_empty() {
            let d: Vec<String> = self
                .documents
                .iter()
                .map(|d| {
                    let e: Vec<String> = d.extensions.iter().map(|x| q(x)).collect();
                    format!("{{ nom: {}, extensions: [{}] }}", q(&d.nom), e.join(", "))
                })
                .collect();
            s += &format!("    documents: [{}],\n", d.join(", "));
        }
        s + "}\n"
    }
}

/// Un texte sans interpolation.
pub(crate) fn string(e: &Expr) -> Option<String> {
    let ExprKind::Str(parts) = &e.kind else {
        return None;
    };
    let mut out = String::new();
    for p in parts {
        match p {
            StrPart::Text(t) => out += t,
            StrPart::Expr(_) => return None,
        }
    }
    Some(out)
}

/// `documents: [{ nom: "Note", extensions: ["note"] }]`.
fn documents(e: &Expr, errs: &mut Vec<Diagnostic>) -> Vec<DocumentSpec> {
    let ExprKind::Array(items) = &e.kind else {
        errs.push(Diagnostic::error(
            e.span,
            "`documents` est un tableau : `[{ nom: \"Note\", extensions: [\"note\"] }]`",
        ));
        return Vec::new();
    };
    let mut out = Vec::new();
    for it in items {
        let ExprKind::Record(f) = &it.kind else {
            errs.push(Diagnostic::error(it.span, "un document : `{ nom, extensions }`"));
            continue;
        };
        let get = |n: &str| f.iter().find(|(k, _)| k == n).map(|(_, v)| v);
        let nom = get("nom").and_then(string);
        let extensions = match get("extensions").map(|e| &e.kind) {
            Some(ExprKind::Array(xs)) => xs.iter().map(string).collect::<Option<Vec<_>>>(),
            _ => None,
        };
        match (nom, extensions) {
            (Some(nom), Some(extensions)) if !extensions.is_empty() => out.push(DocumentSpec {
                nom,
                extensions: extensions
                    .into_iter()
                    .map(|x| x.trim_start_matches('.').to_lowercase())
                    .collect(),
            }),
            _ => errs.push(Diagnostic::error(
                it.span,
                "un document a un `nom` (texte) et des `extensions` (tableau de textes)",
            )),
        }
    }
    out
}

fn int(e: &Expr) -> Option<u32> {
    match e.kind {
        ExprKind::Int(i) => u32::try_from(i).ok().filter(|&n| n > 0),
        _ => None,
    }
}

fn window(e: &Expr, nom: &str, errs: &mut Vec<Diagnostic>) -> Option<WindowSpec> {
    let ExprKind::Record(f) = &e.kind else {
        errs.push(Diagnostic::error(
            e.span,
            "`fenetre` est un enregistrement : `{ titre, largeur, hauteur }`",
        ));
        return None;
    };
    let get = |n: &str| f.iter().find(|(k, _)| k == n).map(|(_, v)| v);
    let dim = |n: &str, default: u32, errs: &mut Vec<Diagnostic>| match get(n) {
        None => default,
        Some(v) => int(v).unwrap_or_else(|| {
            errs.push(Diagnostic::error(
                v.span,
                format!("`{n}` doit être un entier positif"),
            ));
            default
        }),
    };
    let largeur = dim("largeur", 800, errs);
    let hauteur = dim("hauteur", 600, errs);
    let titre = match get("titre") {
        None => nom.to_string(),
        Some(v) => string(v).unwrap_or_else(|| {
            errs.push(Diagnostic::error(v.span, "`titre` doit être un texte"));
            String::new()
        }),
    };
    Some(WindowSpec {
        titre,
        largeur,
        hauteur,
    })
}
