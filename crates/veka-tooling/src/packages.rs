//! What the plugins and the add-ons of a project bring to its `.vk` files, for [`complete`](crate::complete).

use std::path::Path;

use veka_project::{AddonLoader, Project, Signature};

/// The plugins and the add-ons a project uses.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Packages {
    pub plugins: Vec<PluginNames>,
    pub addons: Vec<AddonNames>,
}

/// A plugin: `prefix.Scene { … }`, `prefix.greet("Ada")`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PluginNames {
    pub prefix: String,
    pub views: Vec<Signature>,
    pub functions: Vec<Signature>,
}

/// An add-on, and the views its import gives.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AddonNames {
    /// What `import` takes: `@author/name`.
    pub path: String,
    pub views: Vec<Signature>,
}

impl Packages {
    /// The packages of the project the folder `dir` is in (none outside a project).
    pub fn for_dir(dir: &Path) -> Self {
        Project::find_for(dir).map_or_else(Self::default, |p| {
            let loader = p.reading_loader(dir.to_path_buf());
            Self::of(&p, &loader)
        })
    }

    /// The packages of `project`, its add-ons read with `loader`
    /// ([`reading_loader`](Project::reading_loader)). Only manifests and `.vk` files are read: no library is
    /// loaded.
    pub fn of(project: &Project, loader: &AddonLoader) -> Self {
        let plugins = project.active_plugins().into_iter().map(|p| {
            let m = p.manifest;
            let (mut views, functions): (Vec<_>, Vec<_>) =
                m.signatures.into_iter().partition(Signature::is_view);
            for name in m.views {
                if !views.iter().any(|v| v.name == name) {
                    views.push(Signature {
                        name,
                        ..Signature::default()
                    });
                }
            }
            PluginNames {
                prefix: m.prefix,
                views,
                functions,
            }
        });
        // Those the project names itself: what an add-on needs for its own use is not offered.
        let addons = project.manifest.addons.iter().filter_map(|d| {
            let path = format!("@{}", d.id);
            loader.load(&path).ok()?;
            Some(AddonNames {
                views: crate::complete::imported_views(&path, None, &|p| loader.load(p)),
                path,
            })
        });
        Self {
            plugins: plugins.collect(),
            addons: addons.collect(),
        }
    }
}
