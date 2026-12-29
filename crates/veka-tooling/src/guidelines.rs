//! The Veka Guidelines, their rules and the design tokens, readable by tools (MCP, editor, site).
//!
//! The text is the Markdown of `Docs/guidelines/`, built into the binary. A rule is a heading
//! `### VG-AREA-NN (must|should) Statement.` and its body runs to the next heading.

use veka_ui::colora;
use veka_ui::{Color, ColorScheme, DurationToken, Radius, Spacing, Thickness};

macro_rules! pages {
    ($($slug:literal),+ $(,)?) => {
        &[$(($slug, include_str!(concat!("../../../Docs/guidelines/", $slug, ".md")))),+]
    };
}

/// Every page of `Docs/guidelines/`, in reading order (slug, Markdown).
const SOURCES: &[(&str, &str)] = pages!(
    "README",
    "modern-apps",
    "principles",
    "layout",
    "typography",
    "writing",
    "color",
    "material",
    "motion",
    "symbols",
    "components",
    "abstract-waves-controls",
    "navigation-and-panels",
    "presentations",
    "forms-and-feedback",
    "settings",
    "search",
    "states",
    "downloads-and-updates",
    "accessibility",
    "platforms",
    "designing-in-veka-editor",
);

/// A page of the guidelines.
#[derive(Clone, Copy, Debug)]
pub struct GuidelinePage {
    /// The file name without `.md` (`presentations`); `README` is the overview.
    pub slug: &'static str,
    /// The first `#` heading.
    pub title: &'static str,
    pub markdown: &'static str,
}

/// Whether a rule is required or the usual choice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleLevel {
    Must,
    Should,
}

impl RuleLevel {
    pub fn name(self) -> &'static str {
        match self {
            RuleLevel::Must => "must",
            RuleLevel::Should => "should",
        }
    }
}

/// A rule: `VG-BUTTON-03 (must) Put Cancel on the left and the main action on the right.`
#[derive(Clone, Copy, Debug)]
pub struct Rule {
    pub id: &'static str,
    pub level: RuleLevel,
    pub statement: &'static str,
    /// The slug of its page.
    pub page: &'static str,
    /// The Markdown under the heading, without it.
    pub body: &'static str,
    /// Whether Veka Design Check (`check_vk`, `veka check --design`) can report it.
    pub checked: bool,
}

/// The rules Veka Design Check reports.
const CHECKED: &[&str] = &[
    "VG-ALERT-02",
    "VG-BUTTON-01",
    "VG-BUTTON-02",
    "VG-COLOR-01",
    "VG-COLOR-02",
    "VG-COLOR-03",
    "VG-COLOR-04",
    "VG-MODERN-03",
    "VG-MODERN-04",
    "VG-MODERN-05",
    "VG-MODERN-06",
    "VG-MODERN-09",
    "VG-MOTION-01",
    "VG-MOTION-02",
    "VG-MOTION-03",
    "VG-RADIUS-01",
    "VG-SHEET-01",
    "VG-SPACING-01",
    "VG-TOOLBAR-01",
    "VG-TYPE-01",
    "VG-TYPE-02",
    "VG-WRITING-01",
];

pub fn pages() -> Vec<GuidelinePage> {
    SOURCES
        .iter()
        .map(|&(slug, markdown)| GuidelinePage {
            slug,
            title: markdown
                .lines()
                .find_map(|l| l.strip_prefix("# "))
                .unwrap_or(slug)
                .trim(),
            markdown,
        })
        .collect()
}

pub fn page(slug: &str) -> Option<GuidelinePage> {
    let slug = slug.trim_end_matches(".md");
    pages().into_iter().find(|p| p.slug.eq_ignore_ascii_case(slug))
}

/// Every rule, in reading order.
pub fn rules() -> Vec<Rule> {
    let mut out = Vec::new();
    for &(slug, markdown) in SOURCES {
        let mut offset = 0;
        let mut current: Option<(Rule, usize)> = None;
        for line in markdown.split_inclusive('\n') {
            let start = offset;
            offset += line.len();
            if !line.starts_with('#') {
                continue;
            }
            if let Some((mut r, body_start)) = current.take() {
                r.body = markdown[body_start..start].trim();
                out.push(r);
            }
            if let Some(r) = parse_heading(line.trim_end(), slug) {
                current = Some((r, offset));
            }
        }
        if let Some((mut r, body_start)) = current {
            r.body = markdown[body_start..].trim();
            out.push(r);
        }
    }
    out
}

pub fn rule(id: &str) -> Option<Rule> {
    rules().into_iter().find(|r| r.id.eq_ignore_ascii_case(id))
}

fn parse_heading(line: &'static str, page: &'static str) -> Option<Rule> {
    let rest = line.strip_prefix("### ")?;
    let (id, rest) = rest.split_once(' ')?;
    if !id.starts_with("VG-") {
        return None;
    }
    let (level, statement) = if let Some(s) = rest.strip_prefix("(must) ") {
        (RuleLevel::Must, s)
    } else {
        (RuleLevel::Should, rest.strip_prefix("(should) ")?)
    };
    Some(Rule {
        id,
        level,
        statement: statement.trim(),
        page,
        body: "",
        checked: CHECKED.contains(&id),
    })
}

/// The rules whose text names `component` in code (`` `Button` ``, `` `.inspector` ``).
pub fn rules_about(component: &str) -> Vec<Rule> {
    let plain = format!("`{component}`");
    let call = format!("`{component}(");
    let modifier = format!("`.{component}");
    rules()
        .into_iter()
        .filter(|r| {
            let text = r.body;
            text.contains(&plain) || text.contains(&call) || text.contains(&modifier)
        })
        .collect()
}

/// A design token and its value in Veka's default theme.
#[derive(Clone, Debug)]
pub struct TokenInfo {
    /// `spacing`, `radius`, `duration`, `material` or `color`.
    pub family: &'static str,
    /// The name used in `.vk` (`.medium`, `.accent`) and Rust (`Spacing::Medium`, `Token::Accent`).
    pub name: String,
    /// The key a Colora theme sets (`spacing.medium`, `Accent`).
    pub key: String,
    pub value: TokenValue,
}

#[derive(Clone, Debug)]
pub enum TokenValue {
    /// Points, seconds or opacity.
    Number(f32),
    /// `#RRGGBBAA` in the light and the dark appearance.
    Color { light: String, dark: String },
}

/// Every design token: metrics, then the colors of the palette.
pub fn tokens() -> Vec<TokenInfo> {
    let mut out = Vec::new();
    macro_rules! metrics {
        ($family:literal, $ty:ty) => {
            for t in <$ty>::ALL {
                let key = t.key();
                out.push(TokenInfo {
                    family: $family,
                    name: key.split_once('.').map_or(key, |k| k.1).to_string(),
                    key: key.to_string(),
                    value: TokenValue::Number(t.fallback()),
                });
            }
        };
    }
    metrics!("spacing", Spacing);
    metrics!("radius", Radius);
    metrics!("duration", DurationToken);
    metrics!("material", Thickness);
    for t in colora::default_tokens() {
        let hex = |s| colora::default_color(&t, s).map(hex).unwrap_or_default();
        out.push(TokenInfo {
            family: "color",
            name: t.name().to_string(),
            key: t.name().to_string(),
            value: TokenValue::Color {
                light: hex(ColorScheme::Light),
                dark: hex(ColorScheme::Dark),
            },
        });
    }
    out
}

/// A design finding of one `.vk` text, as Veka Design Check reports it.
#[derive(Clone, Debug)]
pub struct DesignFinding {
    pub rule: &'static str,
    pub line: u32,
    pub col: u32,
    pub message: String,
    /// The text that fixes it, when there is one obvious fix.
    pub replacement: Option<String>,
}

/// Veka Design Check on a `.vk` text; `allow` lists rule ids to skip (`veka.toml`'s `[design] allow`).
/// Empty when the text does not parse: fix the errors of [`check`](crate::check) first.
pub fn design_check(source: &str, allow: &[String]) -> Vec<DesignFinding> {
    veka_lang::design::check(source, allow)
        .into_iter()
        .map(|f| DesignFinding {
            rule: f.rule,
            line: f.diagnostic.span.line,
            col: f.diagnostic.span.col,
            message: f.diagnostic.message,
            replacement: f.replacement,
        })
        .collect()
}

/// `#RRGGBB`, or `#RRGGBBAA` when not opaque.
fn hex(c: Color) -> String {
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    if c.a >= 1.0 {
        format!("#{:02X}{:02X}{:02X}", b(c.r), b(c.g), b(c.b))
    } else {
        format!("#{:02X}{:02X}{:02X}{:02X}", b(c.r), b(c.g), b(c.b), b(c.a))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_page_is_built_in() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../Docs/guidelines");
        let mut files: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .filter_map(|e| e.ok()?.file_name().into_string().ok())
            .filter_map(|n| n.strip_suffix(".md").map(str::to_owned))
            .collect();
        files.sort();
        let mut built: Vec<String> = SOURCES.iter().map(|s| s.0.to_owned()).collect();
        built.sort();
        assert_eq!(files, built, "add new pages of Docs/guidelines to SOURCES");
    }

    #[test]
    fn rules_are_unique_and_checked_rules_exist() {
        let rules = rules();
        assert!(rules.len() > 50);
        let mut ids: Vec<_> = rules.iter().map(|r| r.id).collect();
        ids.sort();
        let n = ids.len();
        ids.dedup();
        assert_eq!(ids.len(), n, "duplicate rule ids");
        for id in CHECKED {
            assert!(rule(id).is_some(), "{id} is checked but has no heading");
        }
        // Every rule Design Check can report is in CHECKED.
        let src = include_str!("../../veka-lang/src/design.rs");
        for (i, _) in src.match_indices("\"VG-") {
            let id = &src[i + 1..i + 1 + src[i + 1..].find('"').unwrap()];
            assert!(
                CHECKED.contains(&id),
                "{id} reported by design.rs but not in CHECKED"
            );
        }
        let r = rule("VG-BUTTON-03").unwrap();
        assert_eq!(r.level, RuleLevel::Must);
        assert_eq!(r.page, "presentations");
        assert!(r.body.contains("ActionRow") && !r.body.contains("### "));
    }

    /// An AI copies the screens of the page: they read, and follow every rule. The Rust one is an example that builds.
    #[test]
    fn the_screens_to_copy_are_right() {
        let text = page("modern-apps").unwrap().markdown.replace("\r\n", "\n");
        let fences = |lang: &str| {
            text.split(&format!("```{lang}\n"))
                .skip(1)
                .map(|t| t.split("```").next().unwrap().to_string())
                .collect::<Vec<_>>()
        };
        let screens = fences("vk");
        assert_eq!(screens.len(), 3);
        for screen in screens {
            let errors = crate::check(&screen, |_| Err(String::new()));
            assert!(errors.is_empty(), "{errors:?}");
            let findings = design_check(&screen, &[]);
            assert!(findings.is_empty(), "{findings:?}");
        }
        let example = include_str!("../../veka/examples/modern_app.rs");
        assert_eq!(fences("rust"), [example.replace("\r\n", "\n")]);
    }

    #[test]
    fn tokens_have_values() {
        let t = tokens();
        assert!(
            t.iter()
                .any(|t| t.key == "spacing.medium" && matches!(t.value, TokenValue::Number(v) if v == 12.0))
        );
        assert!(t.iter().any(|t| t.family == "color" && t.name == "Danger"));
    }
}
