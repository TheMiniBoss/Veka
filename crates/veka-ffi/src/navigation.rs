//! Navigation: the places of the toolbar (`veka_toolbar_item`), `veka_navigation_stack` with its links and
//! destinations, `veka_navigation_split_view` and `veka_searchable`.
//!
//! The values of a stack are texts: a `veka_navigation_link` pushes its text, and the
//! `veka_navigation_destination` around builds its page.

use std::any::Any;
use std::ffi::{CString, c_char, c_void};
use std::rc::Rc;

use veka_ui::View;
use veka_ui::views::{
    self, Bind, NavigationSplitViewVisibility, PathAccess, SearchFieldPlacement, ToolbarItemPlacement,
};

use crate::state::state;
use crate::{VekaContext, VekaElement, VekaState, boxed, context, guard, string, take, take_all};

/// Where an item of the toolbar goes.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaToolbarItemPlacement {
    /// In the middle, after the others; those that do not fit go into the « … » menu.
    Automatic,
    /// At the start, before the title.
    Navigation,
    /// In the center.
    Principal,
    /// At the end: the main action.
    PrimaryAction,
}

/// Where `veka_searchable` puts its field.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaSearchFieldPlacement {
    /// In the toolbar.
    Automatic,
    /// In the toolbar, at its end.
    Toolbar,
    /// At the top of the view (a sidebar).
    Sidebar,
}

/// Builds the page of a value of a stack (`value` is valid during the call). The element returned is
/// consumed by Veka; NULL: not a value of this destination.
pub type VekaPageFn = Option<
    unsafe extern "C" fn(cx: *mut VekaContext, value: *const c_char, user: *mut c_void) -> *mut VekaElement,
>;

/// Puts `element` (consumed) at its place in the `veka_toolbar` (or the bar of the stack) around.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_toolbar_item(
    element: *mut VekaElement,
    placement: VekaToolbarItemPlacement,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: API contract.
        let e = unsafe { take(element) }?;
        Ok(boxed(views::ToolbarItem(
            match placement {
                VekaToolbarItemPlacement::Automatic => ToolbarItemPlacement::Automatic,
                VekaToolbarItemPlacement::Navigation => ToolbarItemPlacement::Navigation,
                VekaToolbarItemPlacement::Principal => ToolbarItemPlacement::Principal,
                VekaToolbarItemPlacement::PrimaryAction => ToolbarItemPlacement::PrimaryAction,
            },
            e,
        )))
    })
}

/// The title of `element` (consumed) in the toolbar around it; in a stack, the title of the page on top.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_navigation_title(
    element: *mut VekaElement,
    title: *const c_char,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: API contract.
        let title = unsafe { string(title, "veka_navigation_title") }?.to_owned();
        let e = unsafe { take(element) }?;
        Ok(boxed(e.navigation_title(title)))
    })
}

/// The path of a stack kept in a text state: one value per line (`""`: the first page).
fn lines_path(s: veka_ui::State<String>) -> PathAccess {
    let lines = move || -> Vec<String> {
        let t = s.get();
        if t.is_empty() {
            Vec::new()
        } else {
            t.split('\n').map(str::to_owned).collect()
        }
    };
    let (l1, l2, l3) = (lines, lines, lines);
    PathAccess {
        get: Rc::new(move || l1().into_iter().map(|v| Rc::new(v) as Rc<dyn Any>).collect()),
        push: Rc::new(move |v| {
            if let Some(v) = v.downcast_ref::<String>() {
                let mut p = l2();
                p.push(v.replace('\n', " "));
                s.set(p.join("\n"));
            }
        }),
        truncate: Rc::new(move |n| {
            let mut p = l3();
            if n < p.len() {
                p.truncate(n);
                s.set(p.join("\n"));
            }
        }),
    }
}

/// A stack of pages over `root` (consumed): a `veka_navigation_link` shows the page of its value, built by
/// a `veka_navigation_destination` inside the stack; the back button of the toolbar, ⌘[ or Alt+← goes
/// back. `path`: a text state that keeps the values of the pages, one per line (NULL: the stack keeps it).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_navigation_stack(
    root: *mut VekaElement,
    path: *mut VekaState,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: API contract.
        let root = unsafe { take(root) }?;
        if path.is_null() {
            return Ok(boxed(views::NavigationStack(root)));
        }
        let s = state::<String>(path)?;
        Ok(boxed(views::navigation_stack(lines_path(s), root)))
    })
}

/// A row that shows the page of `value` in the stack around.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_navigation_link(
    title: *const c_char,
    value: *const c_char,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: API contract.
        let title = unsafe { string(title, "veka_navigation_link") }?.to_owned();
        let value = unsafe { string(value, "veka_navigation_link") }?.replace('\n', " ");
        Ok(boxed(views::NavigationLink(title, value)))
    })
}

/// The pages of the values of the stack around: `page(cx, value, user)` builds the page of `value` (NULL:
/// another destination builds it). `element` is consumed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_navigation_destination(
    element: *mut VekaElement,
    page: VekaPageFn,
    user: *mut c_void,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: API contract.
        let e = unsafe { take(element) }?;
        let page = page.ok_or("veka_navigation_destination : fonction NULL")?;
        Ok(boxed(e.navigation_destination_any(
            std::any::TypeId::of::<String>(),
            move |v| {
                let v = v.downcast_ref::<String>()?;
                let c = CString::new(v.as_str()).ok()?;
                // SAFETY: the function and `user` come from C, valid while the interface exists.
                let p = unsafe { page(context(), c.as_ptr(), user) };
                // SAFETY: an element given by C, not consumed yet.
                unsafe { take(p) }.ok()
            },
        )))
    })
}

/// Columns side by side: `sidebar`, an optional `content` (NULL: two columns) and `detail`, all consumed;
/// a button of the toolbar hides the sidebar. `visibility`: a text state (`"all"`, `"doubleColumn"`,
/// `"detailOnly"`) that keeps which columns are shown, or NULL.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_navigation_split_view(
    sidebar: *mut VekaElement,
    content: *mut VekaElement,
    detail: *mut VekaElement,
    visibility: *mut VekaState,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: API contract.
        let content = if content.is_null() {
            None
        } else {
            Some(unsafe { take(content) })
        };
        let sidebar = unsafe { take(sidebar) };
        let detail = unsafe { take(detail) };
        let (sidebar, detail) = (sidebar?, detail?);
        let mut v = views::NavigationSplitView(sidebar, detail);
        if let Some(c) = content {
            v = v.content(c?);
        }
        if !visibility.is_null() {
            let s = state::<String>(visibility)?;
            v = v.column_visibility(Bind::new(
                move || NavigationSplitViewVisibility::from_name(&s.get()).unwrap_or_default(),
                move |v: NavigationSplitViewVisibility| {
                    s.set(NavigationSplitViewVisibility::NAMES[v as usize].to_owned())
                },
            ));
        }
        Ok(boxed(v.into_element()))
    })
}

/// The width of a column of a `veka_navigation_split_view` (put on the column, consumed).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_navigation_split_view_column_width(
    element: *mut VekaElement,
    min: f32,
    ideal: f32,
    max: f32,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: API contract.
        let e = unsafe { take(element) }?;
        Ok(boxed(e.navigation_split_view_column_width(min, ideal, max)))
    })
}

/// A search field for the text state `text`, in the toolbar around `element` (consumed), or at its top
/// (`VEKA_SEARCH_FIELD_PLACEMENT_SIDEBAR`). `prompt` is shown while it is empty (NULL: « Search »). ⌘F
/// goes to it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_searchable(
    element: *mut VekaElement,
    text: *mut VekaState,
    placement: VekaSearchFieldPlacement,
    prompt: *const c_char,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: API contract.
        let e = unsafe { take(element) }?;
        let s = state::<String>(text)?;
        let prompt = if prompt.is_null() {
            "Search".to_owned()
        } else {
            unsafe { string(prompt, "veka_searchable") }?.to_owned()
        };
        Ok(boxed(e.searchable(
            s,
            match placement {
                VekaSearchFieldPlacement::Automatic => SearchFieldPlacement::Automatic,
                VekaSearchFieldPlacement::Toolbar => SearchFieldPlacement::Toolbar,
                VekaSearchFieldPlacement::Sidebar => SearchFieldPlacement::Sidebar,
            },
            prompt,
        )))
    })
}

/// Suggestions (the `count` elements, consumed) under the search field of the `veka_searchable` around
/// `element` (consumed) while one types.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_search_suggestions(
    element: *mut VekaElement,
    items: *const *mut VekaElement,
    count: usize,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: API contract.
        let items = unsafe { take_all(items, count) };
        let e = unsafe { take(element) }?;
        Ok(boxed(e.search_suggestions(items?)))
    })
}

/// The text a search suggestion (`element`, consumed) puts in the field when it is chosen.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_search_completion(
    element: *mut VekaElement,
    text: *const c_char,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: API contract.
        let text = unsafe { string(text, "veka_search_completion") }?.to_owned();
        let e = unsafe { take(element) }?;
        Ok(boxed(e.search_completion(text)))
    })
}
