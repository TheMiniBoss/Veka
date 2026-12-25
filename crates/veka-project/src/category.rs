//! The category of an add-on or a plugin: where the Library and Veka Editor list it.

use veka_lang::Diagnostic;
use veka_lang::ast::Expr;

use crate::manifest::string;

/// `category: "effects"` in `addon.vk`, `plugin.vk` or an entry of the registry. In the order of the lists.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Category {
    Graphics3d,
    Layout,
    Effects,
    Charts,
    Media,
    Tools,
    #[default]
    Other,
}

impl Category {
    pub const ALL: [Category; 7] = [
        Category::Graphics3d,
        Category::Layout,
        Category::Effects,
        Category::Charts,
        Category::Media,
        Category::Tools,
        Category::Other,
    ];

    /// What a manifest writes.
    pub fn id(self) -> &'static str {
        match self {
            Category::Graphics3d => "3d",
            Category::Layout => "layout",
            Category::Effects => "effects",
            Category::Charts => "charts",
            Category::Media => "media",
            Category::Tools => "tools",
            Category::Other => "other",
        }
    }

    /// What people read (in English: the views translate it).
    pub fn title(self) -> &'static str {
        match self {
            Category::Graphics3d => "3D and graphics",
            Category::Layout => "Layout",
            Category::Effects => "Effects and animation",
            Category::Charts => "Charts and data",
            Category::Media => "Media",
            Category::Tools => "Developer tools",
            Category::Other => "Other",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.id() == id)
    }

    /// The category of the package `id`, whose manifest says `declared`. Lyoka's releases up to 0.2.2 name
    /// none.
    pub(crate) fn of(id: &str, declared: Option<Self>) -> Self {
        declared.unwrap_or(match id {
            "veka/lyoka" => Category::Graphics3d,
            _ => Category::Other,
        })
    }

    /// Reads `category` in a manifest. An unknown one is only a warning, so that a package made for a later
    /// Veka still loads.
    pub(crate) fn read(e: Option<&Expr>, errs: &mut Vec<Diagnostic>) -> Option<Self> {
        let e = e?;
        let category = string(e).and_then(|s| Self::from_id(&s));
        if category.is_none() {
            let known: Vec<String> = Self::ALL.iter().map(|c| format!("\"{}\"", c.id())).collect();
            errs.push(Diagnostic::warning(
                e.span,
                format!("`category` is one of {}", known.join(", ")),
            ));
        }
        category
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AddonManifest, PluginManifest};

    #[test]
    fn a_manifest_names_its_category() {
        let addon = |category: &str| {
            let text =
                format!("{{ id: \"a/b\", name: \"B\", version: \"1.0.0\", entry: \"a.vk\"{category} }}");
            AddonManifest::parse(&text).unwrap().category
        };
        assert_eq!(addon(", category: \"effects\""), Category::Effects);
        assert_eq!(addon(""), Category::Other);
        // From a later Veka: the package still loads.
        assert_eq!(addon(", category: \"smells\""), Category::Other);

        let plugin = |id: &str| {
            let text = format!("{{ id: \"{id}\", name: \"B\", version: \"1.0.0\", abi: \"1.0\" }}");
            PluginManifest::parse(&text).unwrap().category
        };
        assert_eq!(plugin("ada/shader"), Category::Other);
        assert_eq!(plugin("veka/lyoka"), Category::Graphics3d);
        assert_eq!(plugin("theminiboss/lyoka"), Category::Graphics3d);
    }
}
