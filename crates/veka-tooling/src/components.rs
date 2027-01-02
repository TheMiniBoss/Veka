use veka_ui::schema::{Children, EntryKind, ValueType};

/// Primitive (view) or modifier (`.padding(…)`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComponentKind {
    View,
    Modifier,
}

/// Children accepted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChildrenInfo {
    None,
    One,
    Many,
}

/// A parameter of a component.
#[derive(Clone, Debug, PartialEq)]
pub struct ParamInfo {
    pub name: String,
    /// Type in plain words: `bool`, `number`, `string`, `color`, `paint`, `theme`, `action`, `animation`,
    /// `transition`, `binding`, `any` or `enum`.
    pub ty: String,
    /// For an `enum`: the values allowed.
    pub values: Vec<String>,
    pub required: bool,
    pub doc: String,
}

/// A component or a modifier.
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

/// All of Veka's components and modifiers, sorted by name.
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

/// A component by its name.
pub fn component(name: &str) -> Option<ComponentInfo> {
    components().into_iter().find(|c| c.name == name)
}
