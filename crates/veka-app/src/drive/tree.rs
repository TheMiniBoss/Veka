//! The views of a window as the driver names them: what a screen reader is given.

use std::collections::HashMap;

use veka_foundation::Rect;
use veka_platform::accesskit::{Action, Node, NodeId, Role, Toggled, TreeUpdate};

#[derive(Clone, Debug, PartialEq)]
pub(super) struct View {
    depth: usize,
    role: Role,
    /// `.accessibility_identifier`.
    id: Option<String>,
    label: Option<String>,
    value: Option<String>,
    /// What an empty field shows.
    placeholder: Option<String>,
    /// `on`, `selected`, `disabled`, `focused`…
    states: Vec<&'static str>,
    /// A click does something there.
    clickable: bool,
    pub rect: Rect,
}

impl std::fmt::Display for View {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}{:?}", "  ".repeat(self.depth), self.role)?;
        if let Some(l) = &self.label {
            write!(f, " “{l}”")?;
        }
        if let Some(v) = &self.value {
            write!(f, " = “{v}”")?;
        }
        if let Some(p) = &self.placeholder {
            write!(f, " ({p})")?;
        }
        if let Some(id) = &self.id {
            write!(f, " #{id}")?;
        }
        for s in &self.states {
            write!(f, " {s}")?;
        }
        let r = self.rect;
        write!(
            f,
            " [{:.0},{:.0} {:.0}×{:.0}]",
            r.x(),
            r.y(),
            r.width(),
            r.height()
        )
    }
}

/// The views of the tree, each one before those inside it.
pub(super) fn views(update: &TreeUpdate) -> Vec<View> {
    let nodes: HashMap<NodeId, &Node> = update.nodes.iter().map(|(id, n)| (*id, n)).collect();
    let mut out = Vec::new();
    let mut stack: Vec<(NodeId, usize)> = update.tree.iter().map(|t| (t.root, 0)).collect();
    while let Some((id, depth)) = stack.pop() {
        let Some(n) = nodes.get(&id) else { continue };
        let mut states = Vec::new();
        let mut state = |on: bool, name| {
            if on {
                states.push(name);
            }
        };
        state(n.toggled() == Some(Toggled::True), "on");
        state(n.toggled() == Some(Toggled::False), "off");
        state(n.is_selected() == Some(true), "selected");
        state(n.is_expanded() == Some(true), "expanded");
        state(n.is_disabled(), "disabled");
        state(update.focus == id && depth > 0, "focused");
        let b = n.bounds().unwrap_or_default();
        let numeric = || n.numeric_value().map(|v| v.to_string());
        out.push(View {
            depth,
            role: n.role(),
            id: n.author_id().map(str::to_string),
            label: n.label().map(str::to_string),
            value: n.value().map(str::to_string).or_else(numeric),
            placeholder: n.placeholder().map(str::to_string),
            states,
            clickable: n.supports_action(Action::Click),
            rect: Rect::new(b.x0 as f32, b.y0 as f32, b.width() as f32, b.height() as f32),
        });
        stack.extend(n.children().iter().rev().map(|&c| (c, depth + 1)));
    }
    out
}

/// The view `target` names: its identifier, its label or its text, whole first, then in part. `Save#2` is
/// the second one of that name; without a number, the only one that can be clicked (a button in a group of its
/// name), or else an error.
pub(super) fn find<'a>(views: &'a [View], target: &str) -> Result<&'a View, String> {
    if target.is_empty() || target.starts_with('#') {
        return Err("give the name of a view (see `tree`)".into());
    }
    let is = |v: &Option<String>, name: &str| v.as_deref() == Some(name);
    let matches = |name: &str| -> Vec<&'a View> {
        let shown = || {
            views
                .iter()
                .filter(|v| v.rect.width() > 0.0 && v.rect.height() > 0.0)
        };
        let exact: Vec<_> = shown()
            .filter(|v| {
                [&v.id, &v.label, &v.value, &v.placeholder]
                    .iter()
                    .any(|t| is(t, name))
            })
            .collect();
        if !exact.is_empty() {
            return exact;
        }
        let name = name.to_lowercase();
        let holds = |v: &Option<String>| v.as_ref().is_some_and(|t| t.to_lowercase().contains(&name));
        shown()
            .filter(|v| [&v.label, &v.value, &v.placeholder].iter().any(|t| holds(t)))
            .collect()
    };
    let list = |found: &[&View]| {
        let lines: Vec<String> = found.iter().map(|v| v.to_string().trim().to_string()).collect();
        lines.join("\n  ")
    };
    let found = matches(target);
    match found.as_slice() {
        [one] => return Ok(one),
        [] => {}
        many => {
            let mut clickable = many.iter().filter(|v| v.clickable);
            if let (Some(one), None) = (clickable.next(), clickable.next()) {
                return Ok(one);
            }
            return Err(format!(
                "{} views are named “{target}”, add #1, #2…:\n  {}",
                many.len(),
                list(many)
            ));
        }
    }
    if let Some((name, n)) = target.rsplit_once('#')
        && let Ok(n) = n.parse::<usize>()
    {
        let found = matches(name);
        return n
            .checked_sub(1)
            .and_then(|i| found.get(i).copied())
            .ok_or_else(|| format!("{} views are named “{name}”:\n  {}", found.len(), list(&found)));
    }
    Err(format!("no view is named “{target}” (see `tree`)"))
}
