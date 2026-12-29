//! Veka Design Check on the views as they are shown: the subset of the `.vk` checks that a built tree can
//! answer, for apps written in Rust (`Surface::design_check`). The host runs it in debug builds.

use std::any::Any;

use crate::layout::{Gap, Padding, Stack};
use crate::surface::Surface;
use crate::tree::{Node, NodeId};
use crate::views::{ButtonPrim, ButtonRole, ButtonRoleMark, ButtonStyle, HelpPrim, TextPrim};
use crate::{Axis, Spacing};

/// A design warning on the views shown, with the rule of the Veka Guidelines it comes from.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct DesignWarning {
    /// `VG-SPACING-01`…
    pub rule: &'static str,
    pub message: String,
}

fn downcast<T: 'static>(n: &Node) -> Option<&T> {
    (n.prim.as_ref() as &dyn Any).downcast_ref::<T>()
}

/// The spacing token that a distance of `points` is, if any.
fn on_scale(points: f32) -> bool {
    points <= 0.0 || Spacing::ALL.iter().any(|s| (s.fallback() - points).abs() < 0.01)
}

fn nearest(points: f32) -> Spacing {
    *Spacing::ALL
        .iter()
        .min_by(|a, b| {
            (a.fallback() - points)
                .abs()
                .total_cmp(&(b.fallback() - points).abs())
        })
        .unwrap_or(&Spacing::Small)
}

fn name(s: Spacing) -> &'static str {
    let key = s.key();
    key.split_once('.').map_or(key, |k| k.1)
}

/// What one scope (the window, or a sheet or popover) holds.
#[derive(Default)]
struct Scope {
    prominent: Vec<String>,
    destructive: bool,
    cancel: bool,
    is_presentation: bool,
    /// How many times each button title shows.
    titles: std::collections::BTreeMap<String, usize>,
}

impl Surface {
    /// Veka Design Check on the views shown: spacing off the scale (VG-SPACING-01), more than one prominent
    /// button in a window or sheet (VG-BUTTON-01), an icon-only button without a name (VG-BUTTON-02), a
    /// destructive choice without Cancel (VG-ALERT-02), and what looks dated: the same buttons on every row
    /// (VG-MODERN-03), a wall of buttons (VG-MODERN-04), a screen cut by lines (VG-MODERN-05). `allow` lists rule ids to skip. Each warning once.
    pub fn design_check(&self, allow: &[String]) -> Vec<DesignWarning> {
        let mut out = Vec::new();
        let mut scope = Scope::default();
        self.design_walk(self.root, &mut scope, &mut out);
        close_scope(scope, &mut out);
        out.retain(|w| !allow.iter().any(|a| a == w.rule));
        let mut seen = std::collections::HashSet::new();
        out.retain(|w| seen.insert(w.clone()));
        out
    }

    fn design_walk(&self, id: NodeId, scope: &mut Scope, out: &mut Vec<DesignWarning>) {
        let node = &self.tree.nodes[id];
        let presentation = matches!(node.prim.name(), "Sheet" | "Popover");
        if presentation {
            let mut inner = Scope {
                is_presentation: true,
                ..Scope::default()
            };
            for c in self.tree.live_children_iter(id) {
                self.design_walk(c, &mut inner, out);
            }
            close_scope(inner, out);
            return;
        }
        if let Some(stack) = downcast::<Stack>(node)
            && let Gap::Points(p) = stack.spacing
            && !on_scale(p)
        {
            out.push(spacing_warning(node.prim.name(), "spacing", p));
        }
        if let Some(stack) = downcast::<Stack>(node) {
            self.design_dated(id, stack.axis, out);
        }
        if let Some(padding) = downcast::<Padding>(node) {
            let values = match *padding {
                // `padding_insets`: exact edges on purpose.
                Padding::Fixed(_) => vec![],
                Padding::Axes(h, v) => [h, v]
                    .into_iter()
                    .filter_map(|g| match g {
                        Gap::Points(p) => Some(p),
                        Gap::Token(_) | Gap::Exact(_) => None,
                    })
                    .collect(),
            };
            if let Some(p) = values.into_iter().find(|p| !on_scale(*p)) {
                out.push(spacing_warning("padding", "", p));
            }
        }
        if let Some(mark) = downcast::<ButtonRoleMark>(node) {
            match mark.0 {
                ButtonRole::Destructive => scope.destructive = true,
                ButtonRole::Cancel => scope.cancel = true,
                _ => {}
            }
        }
        if downcast::<ButtonPrim>(node).is_some() {
            let label = self.texts_under(id).join(" ");
            if is_word(&label) {
                *scope.titles.entry(label.clone()).or_default() += 1;
            }
            if node.env.button_style == ButtonStyle::Prominent {
                scope.prominent.push(if label.is_empty() {
                    "an icon".into()
                } else {
                    format!("“{label}”")
                });
            }
            if label.trim().is_empty() && !self.named(id) {
                out.push(DesignWarning {
                    rule: "VG-BUTTON-02",
                    message: "a button shows only a symbol: give it a name with `.help(\"…\")` or a `Label`"
                        .into(),
                });
            }
        }
        for c in self.tree.live_children_iter(id) {
            self.design_walk(c, scope, out);
        }
    }

    /// A row with a wall of buttons, or a column cut by lines.
    fn design_dated(&self, id: NodeId, axis: Axis, out: &mut Vec<DesignWarning>) {
        // Under the modifiers of each child.
        let children = self.tree.live_children_iter(id).map(|mut c| {
            loop {
                let node = &self.tree.nodes[c];
                if downcast::<ButtonPrim>(node).is_some() {
                    return c;
                }
                let mut inner = self.tree.live_children_iter(c);
                match (inner.next(), inner.next()) {
                    (Some(only), None) => c = only,
                    _ => return c,
                }
            }
        });
        match axis {
            Axis::Horizontal => {
                let words = children
                    .filter(|&c| downcast::<ButtonPrim>(&self.tree.nodes[c]).is_some())
                    .map(|c| self.texts_under(c).join(" "))
                    .filter(|t| is_word(t))
                    .collect::<Vec<_>>();
                if words.len() > 3 {
                    out.push(DesignWarning {
                        rule: "VG-MODERN-04",
                        message: format!(
                            "{} buttons side by side ({}) look dated: keep the main action and move the others to \
                             the toolbar or a menu",
                            words.len(),
                            words.join(", ")
                        ),
                    });
                }
            }
            Axis::Vertical => {
                let lines = children
                    .filter(|&c| self.tree.nodes[c].prim.name() == "Divider")
                    .count();
                if lines > 2 {
                    out.push(DesignWarning {
                        rule: "VG-MODERN-05",
                        message: format!(
                            "{lines} dividers in one column look dated: group with space and tiles"
                        ),
                    });
                }
            }
            Axis::Depth => {}
        }
    }

    fn texts_under(&self, id: NodeId) -> Vec<String> {
        let mut out = Vec::new();
        self.walk(id, &mut |n| {
            if let Some(t) = downcast::<TextPrim>(n) {
                out.push(t.content.clone());
            }
        });
        out
    }

    /// Whether a `.help` wraps the node.
    fn named(&self, mut id: NodeId) -> bool {
        for _ in 0..4 {
            let Some(parent) = self.tree.nodes[id].parent else {
                return false;
            };
            if downcast::<HelpPrim>(&self.tree.nodes[parent]).is_some() {
                return true;
            }
            id = parent;
        }
        false
    }
}

/// A title made of a word: not a symbol, nor the key of a calculator.
fn is_word(title: &str) -> bool {
    title.trim().chars().count() > 2
}

fn spacing_warning(what: &str, param: &str, p: f32) -> DesignWarning {
    let token = nearest(p);
    let what = if param.is_empty() {
        what.to_string()
    } else {
        format!("{what} {param}")
    };
    DesignWarning {
        rule: "VG-SPACING-01",
        message: format!(
            "{what} of {p} is not on the spacing scale: use `Spacing::{:?}` ({}, `.{}`)",
            token,
            token.fallback(),
            name(token)
        ),
    }
}

fn close_scope(scope: Scope, out: &mut Vec<DesignWarning>) {
    if scope.prominent.len() > 1 {
        out.push(DesignWarning {
            rule: "VG-BUTTON-01",
            message: format!(
                "{} prominent buttons in one {} ({}): keep one main action",
                scope.prominent.len(),
                if scope.is_presentation { "sheet" } else { "window" },
                scope.prominent.join(", ")
            ),
        });
    }
    // Two actions or more, each on three rows or more.
    let repeated: Vec<_> = scope
        .titles
        .iter()
        .filter(|(_, n)| **n > 2)
        .map(|(t, _)| format!("“{t}”"))
        .collect();
    if repeated.len() > 1 {
        out.push(DesignWarning {
            rule: "VG-MODERN-03",
            message: format!(
                "the same buttons on every row ({}) look dated: open the row with a click and put its actions in a \
                 context menu",
                repeated.join(", ")
            ),
        });
    }
    if scope.destructive && !scope.cancel && scope.is_presentation {
        out.push(DesignWarning {
            rule: "VG-ALERT-02",
            message: "a destructive choice without a Cancel button: add one with `.role(ButtonRole::Cancel)`"
                .into(),
        });
    }
}
