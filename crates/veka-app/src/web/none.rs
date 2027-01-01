//! No engine here: a `WebView` says so.

use std::path::PathBuf;

use raw_window_handle::RawWindowHandle;
use veka_foundation::{Key, Modifiers};
use veka_platform::{Point, WindowId};

use super::{Answer, Mouse, Record, Window};
use crate::output::Output;

pub(super) const SCHEME: Option<&str> = None;
pub(super) const NEEDS_EVENTS: bool = false;

pub(super) fn buttons_held() -> bool {
    false
}

pub(super) struct Engine;

impl Engine {
    pub fn new(_: Option<PathBuf>) -> Self {
        Engine
    }
    pub fn open_window(&mut self, _: WindowId, _: RawWindowHandle, _: &mut Output) -> Result<(), String> {
        Ok(())
    }
    pub fn refuse_window(&mut self, _: WindowId, _: String) {}
    pub fn closing(&mut self, _: WindowId) {}
    pub fn sync(&mut self, _: &[Window<'_>]) {}
    pub fn take_answers(&mut self) -> Vec<Answer> {
        Vec::new()
    }
    pub fn open_profile(&mut self, _: &str, _: Vec<(Record, PathBuf)>) {}
    pub fn add_extension(&mut self, _: &str, _: &Record, _: PathBuf) {}
    pub fn enable_extension(&mut self, _: &str, _: &Record) {}
    pub fn remove_extension(&mut self, _: &str, _: &Record) {}
    pub fn clear(&mut self, _: &str) {}
    pub fn mouse(&mut self, _: u64, _: Mouse, _: Point) {}
    pub fn show_cursor_of(&mut self, _: WindowId, _: Option<u64>) {}
    pub fn let_pointer_through(&mut self, _: WindowId, _: bool) {}
    pub fn focus(&mut self, _: u64) {}
    pub fn unfocus(&mut self, _: WindowId) {}
    pub fn window_moved(&mut self, _: WindowId) {}
    pub fn set_shortcuts(&mut self, _: Vec<(Key, Modifiers)>) {}
}
