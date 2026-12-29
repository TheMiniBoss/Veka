use veka_ui::schema::{Children, EntryKind, ValueType};

/// Primitive (vue) ou modificateur (`.padding(…)`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComponentKind {
    View,
    Modifier,
}

/// Enfants acceptés.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChildrenInfo {
    None,
    One,
    Many,
}

/// Un paramètre d'un composant.
#[derive(Clone, Debug, PartialEq)]
pub struct ParamInfo {
    pub name: String,
    /// Type en clair : `bool`, `number`, `string`, `color`, `paint`, `theme`, `action`, `animation`,
    /// `transition`, `binding`, `any` ou `enum`.
    pub ty: String,
    /// Pour un `enum` : les valeurs permises.
    pub values: Vec<String>,
    pub required: bool,
    pub doc: String,
}

/// Un composant ou un modificateur.
#[derive(Clone, Debug, PartialEq)]
pub struct ComponentInfo {
    pub name: String,
    pub kind: ComponentKind,
    pub children: ChildrenInfo,
    pub doc: String,
    pub params: Vec<ParamInfo>,
}

fn param_type(ty: ValueType) -> (&'static str, Vec<String>) {
    match ty {
        ValueType::Bool => ("bool", vec![]),
        ValueType::Number => ("number", vec![]),
        ValueType::String => ("string", vec![]),
        ValueType::Color => ("color", vec![]),
        ValueType::Paint => ("paint", vec![]),
        ValueType::Theme => ("theme", vec![]),
        ValueType::Enum(v) => ("enum", v.iter().map(|s| s.to_string()).collect()),
        ValueType::Action => ("action", vec![]),
        ValueType::Animation => ("animation", vec![]),
        ValueType::Transition => ("transition", vec![]),
        ValueType::Material => (
            "material",
            [
                "ultraThin",
                "thin",
                "regular",
                "thick",
                "ultraThick",
                "panel",
                "abstractWaves",
            ]
            .map(str::to_string)
            .to_vec(),
        ),
        ValueType::Binding => ("binding", vec![]),
        ValueType::Any => ("any", vec![]),
        ValueType::Weight => (
            "weight",
            veka_ui::schema::WEIGHTS.iter().map(|s| s.to_string()).collect(),
        ),
    }
}

/// Tous les composants et modificateurs de Veka, triés par nom.
pub fn components() -> Vec<ComponentInfo> {
    let schema = veka_charts::schema::schema();
    let mut all: Vec<ComponentInfo> = schema
        .entries()
        .map(|e| ComponentInfo {
            name: e.name.to_string(),
            kind: match e.kind {
                EntryKind::Primitive => ComponentKind::View,
                EntryKind::Modifier => ComponentKind::Modifier,
            },
            children: match e.children {
                Children::None => ChildrenInfo::None,
                Children::One => ChildrenInfo::One,
                Children::Many => ChildrenInfo::Many,
            },
            doc: e.doc.to_string(),
            params: e
                .params
                .iter()
                .map(|p| {
                    let (ty, values) = param_type(p.ty);
                    ParamInfo {
                        name: p.name.to_string(),
                        ty: ty.to_string(),
                        values,
                        required: p.required,
                        doc: p.doc.to_string(),
                    }
                })
                .collect(),
        })
        .collect();
    all.sort_by(|a, b| a.name.cmp(&b.name));
    all
}

/// Un composant par son nom.
pub fn component(name: &str) -> Option<ComponentInfo> {
    components().into_iter().find(|c| c.name == name)
}
