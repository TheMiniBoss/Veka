//! The launch of the editor. Its window is on screen at once, on the loading screen of
//! `apps/editor/loading.vk`; the project's plugins, then the editor, come in behind it.
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

use veka::lang::Val;
use veka_project::Project;

use crate::library::Library;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    /// Only the loading screen: the plugins load once it is shown.
    Project,
    /// The editor opens its project, behind the loading screen.
    Editor,
    Ready,
}

/// Where the launch is, for `editorLaunch()` in `loading.vk`.
#[derive(Clone, Debug)]
pub struct Launch(Rc<State>);

#[derive(Debug)]
struct State {
    step: Cell<Step>,
    frames: Cell<u32>,
    project: RefCell<Option<Project>>,
    name: String,
    plugins: bool,
}

impl Launch {
    /// The launch on the project among `files`, if there is one.
    pub fn new(files: &[PathBuf]) -> Self {
        let project = Library::launch_project(files);
        let manifest = project.as_ref().map(|p| &p.manifest);
        Self(Rc::new(State {
            step: Cell::new(Step::Project),
            frames: Cell::new(0),
            name: manifest.map(|m| m.nom.clone()).unwrap_or_default(),
            plugins: manifest.is_some_and(|m| !m.plugins.is_empty()),
            project: RefCell::new(project),
        }))
    }

    /// What `editorLaunch()` answers.
    pub fn state(&self) -> Val {
        let step = match self.0.step.get() {
            Step::Project => "project",
            Step::Editor => "editor",
            Step::Ready => "ready",
        };
        Val::record([
            ("step", Val::from(step)),
            ("name", Val::from(self.0.name.as_str())),
            ("plugins", Val::Bool(self.0.plugins)),
        ])
    }

    /// The work that follows a frame on screen; `false` when the launch is over
    /// (`App::while_launching`). The views are to be evaluated again after each call.
    pub fn advance(&self, library: &Library) -> bool {
        let launch = &self.0;
        match launch.step.get() {
            Step::Project => {
                // Before the editor is there: its previews call them, and they register their panels.
                if let Some(project) = launch.project.take() {
                    library.load_plugins(&project);
                }
                veka::foundation::startup::mark("project and plugins loaded");
                launch.step.set(Step::Editor);
                true
            }
            // The first frame of the editor opens the project (`onAppear`), the second one shows it.
            Step::Editor if launch.frames.replace(launch.frames.get() + 1) == 0 => true,
            Step::Editor => {
                launch.step.set(Step::Ready);
                veka::foundation::startup::mark("editor ready");
                false
            }
            Step::Ready => false,
        }
    }
}
