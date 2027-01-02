//! Windowless tools around `.vk`, shared by the MCP server and the Veka editor.
//!
//! - [`components`]: Veka's components and modifiers, with their parameters (taken from the schema, so always
//!   up to date).
//! - [`render_png`]: the preview of a view as a PNG, without a window (needs a GPU, even a software one).
//! - [`check_project`]: a `.veka` project (structure, resources named, each `.vk` of `Sources/`).
//! - [`DesignEdit`] / [`design_edit_file`]: the edits of Veka Editor's Design mode (insert, move, set an
//!   argument or a modifier, add a state…), made on the text without rewriting the rest.
//! - [`strings`]: `veka strings`, the texts of a project in its `.vktrad` catalog.
//! - [`check`] / [`check_file`]: the errors of a `.vk` file, with line and column, imports included.

mod check;
mod complete;
mod components;
mod design;
mod edit;
pub mod guidelines;
mod packages;
mod project;
mod render;
pub mod strings;

pub use check::{Problem, Severity, check, check_file};
pub use complete::{
    Completion, CompletionKind, CompletionList, Hover, complete, complete_in, expand_snippet, fuzzy_score,
    hover,
};
pub use components::{ChildrenInfo, ComponentInfo, ComponentKind, ParamInfo, component, components};
pub use design::{DesignEdit, apply as apply_design_edit, design_edit_file};
pub use edit::{EditReport, confine, create_project_file, edit_file, write_file};
pub use packages::{AddonNames, Packages, PluginNames};
pub use project::{FileProblem, ProjectReport, check_project, project_files};
pub use render::{ParamValue, RenderError, RenderOptions, render_png, render_rgba};
