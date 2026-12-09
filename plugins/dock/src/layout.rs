//! The layout of a dock space: a tree of zones, saved as a stable, readable text.
//!
//! ```text
//! veka-dock 1
//! split horizontal
//!   0.25 tabs scene* inspector
//!   0.75 split vertical
//!     0.7 tabs viewport*
//!     0.3 tabs console*
//! float stats 120 80 320 240
//! hidden profiler
//! ```
//!
//! A `split` cuts its zone in rows (`vertical`) or columns (`horizontal`); each child line starts with its
//! share. A `tabs` line lists the ids of its panels, the active one marked with `*`. A `float` line is a
//! panel in its own window, with its frame (points, from the top-left of the space's window). `hidden`
//! lists the panels the person closed. Indentation is two spaces per level.

use std::fmt::Write as _;

/// The first line of the text.
const HEADER: &str = "veka-dock 1";

/// A zone of the layout.
#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    /// Rows (`vertical`) or columns, each with its share of the zone (the shares add up to 1).
    Split {
        vertical: bool,
        children: Vec<(f32, Node)>,
    },
    /// Panels in tabs, and the index of the one shown.
    Tabs { panels: Vec<String>, active: usize },
}

/// Where a panel is dropped on a zone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
    Top,
    Bottom,
    /// In the tabs of the zone.
    Center,
}

impl Side {
    pub fn name(self) -> &'static str {
        match self {
            Side::Left => "left",
            Side::Right => "right",
            Side::Top => "top",
            Side::Bottom => "bottom",
            Side::Center => "center",
        }
    }

    pub fn from_name(s: &str) -> Option<Side> {
        Some(match s {
            "left" => Side::Left,
            "right" => Side::Right,
            "top" => Side::Top,
            "bottom" => Side::Bottom,
            "center" => Side::Center,
            _ => return None,
        })
    }

    /// Where a drop at (`x`, `y`, in a zone of `width` × `height`) puts a panel: near an edge (a fifth of
    /// the zone, at most 48 points), a new zone on that side; on its middle (a quarter of the zone on each
    /// side of it, at most 60 points), in its tabs; anywhere else, `None`: the panel floats there, inside the space.
    pub fn drop_at(x: f32, y: f32, width: f32, height: f32) -> Option<Side> {
        if width <= 0.0 || height <= 0.0 {
            return Some(Side::Center);
        }
        let (eh, ev) = ((width * 0.2).min(48.0), (height * 0.2).min(48.0));
        let edges = [
            (x, eh, Side::Left),
            (width - x, eh, Side::Right),
            (y, ev, Side::Top),
            (height - y, ev, Side::Bottom),
        ];
        let near = edges
            .into_iter()
            .filter(|(d, limit, _)| d < limit)
            .min_by(|a, b| (a.0 / a.1).total_cmp(&(b.0 / b.1)));
        if let Some((_, _, side)) = near {
            return Some(side);
        }
        let (ch, cv) = ((width * 0.25).min(60.0), (height * 0.25).min(60.0));
        ((x - width / 2.0).abs() <= ch && (y - height / 2.0).abs() <= cv).then_some(Side::Center)
    }

    /// The side of a zone of `width` × `height` that a point (`x`, `y`, in the zone) falls on: the
    /// nearest edge within a quarter of the zone, else the center.
    pub fn at(x: f32, y: f32, width: f32, height: f32) -> Side {
        if width <= 0.0 || height <= 0.0 {
            return Side::Center;
        }
        let (u, v) = (x / width, y / height);
        let edges = [
            (u, Side::Left),
            (1.0 - u, Side::Right),
            (v, Side::Top),
            (1.0 - v, Side::Bottom),
        ];
        let (d, side) = edges
            .into_iter()
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .unwrap_or((1.0, Side::Center));
        if d < 0.25 { side } else { Side::Center }
    }
}

/// The layout of a dock space.
#[derive(Clone, Debug, PartialEq)]
pub struct DockLayout {
    pub root: Node,
    /// The panels in their own window, with its frame: x, y, width, height (from the top left corner of
    /// the app's window).
    pub floating: Vec<(String, [f32; 4])>,
    /// The groups of panels floating inside the space, over its zones, each with its tabs and its frame.
    /// The last one is on top.
    pub overlays: Vec<Group>,
    /// The panels the person closed: they stay out of the layout.
    pub hidden: Vec<String>,
}

impl Default for DockLayout {
    fn default() -> Self {
        DockLayout {
            root: Node::Tabs {
                panels: Vec::new(),
                active: 0,
            },
            floating: Vec::new(),
            overlays: Vec::new(),
            hidden: Vec::new(),
        }
    }
}

/// A group of panels floating inside the space: tabs in a frame of its own.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub panels: Vec<String>,
    /// The index of the shown panel.
    pub active: usize,
    /// x, y, width, height, from the top left corner of the space.
    pub frame: [f32; 4],
}

impl Group {
    fn one(id: &str, frame: [f32; 4]) -> Group {
        Group {
            panels: vec![id.to_string()],
            active: 0,
            frame,
        }
    }

    pub fn shown(&self) -> Option<&str> {
        self.panels.get(self.active).map(String::as_str)
    }
}

/// The finite numbers among `words`.
fn numbers<'a>(words: impl Iterator<Item = &'a str>) -> Vec<f32> {
    words
        .filter_map(|n| n.parse().ok())
        .filter(|n: &f32| n.is_finite())
        .collect()
}

/// The path of a zone: the index of each child from the root.
pub type Path = Vec<usize>;

impl DockLayout {
    /// Reads a layout. An empty or unreadable text gives an empty layout (the panels then go to the first
    /// zone, see [`DockLayout::fit`]).
    pub fn parse(text: &str) -> DockLayout {
        let mut lines = text
            .lines()
            .map(|l| (l.len() - l.trim_start().len(), l.trim()))
            .filter(|(_, l)| !l.is_empty())
            .peekable();
        let mut layout = DockLayout::default();
        if lines.peek().is_some_and(|(_, l)| *l == HEADER) {
            lines.next();
        }
        let lines: Vec<(usize, &str)> = lines.collect();
        let mut i = 0;
        let mut root = None;
        while i < lines.len() {
            let (indent, line) = lines[i];
            if let Some(rest) = line.strip_prefix("hidden") {
                layout.hidden.extend(rest.split_whitespace().map(str::to_string));
                i += 1;
            } else if let Some(rest) = line.strip_prefix("float ") {
                let mut w = rest.split_whitespace();
                let id = w.next().unwrap_or("").to_string();
                let n = numbers(w);
                if !id.is_empty() && n.len() == 4 && !layout.floats(&id) {
                    layout
                        .floating
                        .push((id, [n[0], n[1], n[2].max(1.0), n[3].max(1.0)]));
                }
                i += 1;
            } else if let Some(rest) = line.strip_prefix("overlay ") {
                // `overlay a* b c x y w h`: the panels (the shown one marked when there are several), then
                // the frame.
                let words: Vec<&str> = rest.split_whitespace().collect();
                if words.len() >= 5 {
                    let (ids, n) = words.split_at(words.len() - 4);
                    let n = numbers(n.iter().copied());
                    let mut g = Group {
                        panels: Vec::new(),
                        active: 0,
                        frame: [0.0; 4],
                    };
                    for w in ids {
                        let (id, star) = match w.strip_suffix('*') {
                            Some(id) => (id, true),
                            None => (*w, false),
                        };
                        if !id.is_empty() && !layout.floats(id) && !g.panels.iter().any(|p| p == id) {
                            if star {
                                g.active = g.panels.len();
                            }
                            g.panels.push(id.to_string());
                        }
                    }
                    if n.len() == 4 && !g.panels.is_empty() {
                        g.frame = [n[0], n[1], n[2].max(1.0), n[3].max(1.0)];
                        layout.overlays.push(g);
                    }
                }
                i += 1;
            } else if indent == 0 && root.is_none() {
                root = parse_node(&lines, &mut i, 0, line);
            } else {
                i += 1;
            }
        }
        if let Some(r) = root {
            layout.root = r;
        }
        layout.root = normalize(layout.root).unwrap_or(Node::Tabs {
            panels: Vec::new(),
            active: 0,
        });
        layout
    }

    /// The text of the layout, stable: the same layout always gives the same text.
    pub fn to_text(&self) -> String {
        let mut out = format!("{HEADER}\n");
        write_node(&mut out, &self.root, 0, None);
        let frame =
            |[x, y, w, h]: [f32; 4]| format!("{} {} {} {}", x.round(), y.round(), w.round(), h.round());
        for (id, f) in &self.floating {
            let _ = writeln!(out, "float {id} {}", frame(*f));
        }
        for g in &self.overlays {
            let ids: Vec<String> = g
                .panels
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    if g.panels.len() > 1 && i == g.active {
                        format!("{p}*")
                    } else {
                        p.clone()
                    }
                })
                .collect();
            let _ = writeln!(out, "overlay {} {}", ids.join(" "), frame(g.frame));
        }
        if !self.hidden.is_empty() {
            let _ = writeln!(out, "hidden {}", self.hidden.join(" "));
        }
        out
    }

    /// A layout of one zone with `panels` in tabs, the first shown.
    pub fn tabs(panels: &[&str]) -> DockLayout {
        DockLayout {
            root: Node::Tabs {
                panels: panels.iter().map(|p| p.to_string()).collect(),
                active: 0,
            },
            floating: Vec::new(),
            overlays: Vec::new(),
            hidden: Vec::new(),
        }
    }

    /// Makes the layout hold exactly the `ids` of the space: an unknown id leaves, a missing one goes in
    /// the tabs of the first zone, unless the person closed it.
    pub fn fit(&mut self, ids: &[String]) {
        self.hidden.retain(|h| ids.contains(h));
        let mut seen: Vec<String> = Vec::new();
        self.floating.retain(|(f, _)| {
            let keep = ids.contains(f) && !seen.contains(f);
            if keep {
                seen.push(f.clone());
            }
            keep
        });
        for g in &mut self.overlays {
            let shown = g.shown().map(str::to_string);
            g.panels.retain(|f| {
                let keep = ids.contains(f) && !seen.contains(f);
                if keep {
                    seen.push(f.clone());
                }
                keep
            });
            g.active = shown
                .and_then(|s| g.panels.iter().position(|p| *p == s))
                .unwrap_or(0);
        }
        self.overlays.retain(|g| !g.panels.is_empty());
        let root = std::mem::replace(
            &mut self.root,
            Node::Tabs {
                panels: Vec::new(),
                active: 0,
            },
        );
        self.root = keep(root, &|id: &str| ids.iter().any(|i| i == id), &mut seen).unwrap_or(Node::Tabs {
            panels: Vec::new(),
            active: 0,
        });
        let missing: Vec<String> = ids
            .iter()
            .filter(|id| !seen.contains(id) && !self.hidden.contains(id))
            .cloned()
            .collect();
        if !missing.is_empty()
            && let Some(Node::Tabs { panels, .. }) = self.node_mut(&self.first_tabs())
        {
            panels.extend(missing);
        }
    }

    /// The path of the first zone of tabs (depth first).
    pub fn first_tabs(&self) -> Path {
        let mut path = Vec::new();
        let mut n = &self.root;
        while let Node::Split { children, .. } = n {
            path.push(0);
            n = &children[0].1;
        }
        path
    }

    pub fn node(&self, path: &[usize]) -> Option<&Node> {
        let mut n = &self.root;
        for &i in path {
            match n {
                Node::Split { children, .. } => n = &children.get(i)?.1,
                Node::Tabs { .. } => return None,
            }
        }
        Some(n)
    }

    pub fn node_mut(&mut self, path: &[usize]) -> Option<&mut Node> {
        let mut n = &mut self.root;
        for &i in path {
            match n {
                Node::Split { children, .. } => n = &mut children.get_mut(i)?.1,
                Node::Tabs { .. } => return None,
            }
        }
        Some(n)
    }

    /// The zone that holds the panel `id`.
    pub fn find(&self, id: &str) -> Option<Path> {
        fn walk(n: &Node, id: &str, path: &mut Path) -> bool {
            match n {
                Node::Tabs { panels, .. } => panels.iter().any(|p| p == id),
                Node::Split { children, .. } => {
                    for (i, (_, c)) in children.iter().enumerate() {
                        path.push(i);
                        if walk(c, id, path) {
                            return true;
                        }
                        path.pop();
                    }
                    false
                }
            }
        }
        let mut path = Vec::new();
        walk(&self.root, id, &mut path).then_some(path)
    }

    /// Shows the tab `index` of the zone `path`.
    pub fn activate(&mut self, path: &[usize], index: usize) -> bool {
        match self.node_mut(path) {
            Some(Node::Tabs { panels, active }) if index < panels.len() && *active != index => {
                *active = index;
                true
            }
            _ => false,
        }
    }

    /// Gives the cut `path` new shares.
    pub fn set_shares(&mut self, path: &[usize], shares: &[f32]) -> bool {
        match self.node_mut(path) {
            Some(Node::Split { children, .. }) if children.len() == shares.len() => {
                let sum: f32 = shares.iter().map(|s| s.max(0.0)).sum();
                if sum <= 0.0 || shares.iter().any(|s| !s.is_finite()) {
                    return false;
                }
                for ((share, _), s) in children.iter_mut().zip(shares) {
                    *share = s.max(0.0) / sum;
                }
                true
            }
            _ => false,
        }
    }

    /// The frame of the panel `id` when it is in its own window.
    pub fn floating_frame(&self, id: &str) -> Option<[f32; 4]> {
        self.floating.iter().find(|(f, _)| f == id).map(|(_, r)| *r)
    }

    /// The frame of the group the panel `id` floats in, inside the space.
    pub fn overlay_frame(&self, id: &str) -> Option<[f32; 4]> {
        self.group_of(id).map(|g| self.overlays[g].frame)
    }

    /// The index of the group the panel `id` floats in, inside the space.
    pub fn group_of(&self, id: &str) -> Option<usize> {
        self.overlays
            .iter()
            .position(|g| g.panels.iter().any(|p| p == id))
    }

    /// Whether `id` floats (in its own window or inside the space).
    fn floats(&self, id: &str) -> bool {
        self.floating.iter().any(|(f, _)| f == id) || self.group_of(id).is_some()
    }

    /// Makes the panel `id` float alone inside the space at `frame` (x, y, width, height from the space's
    /// top left corner), on top of the others: out of its zone, or of its group. Alone in its group
    /// already: the group moves there.
    pub fn overlay(&mut self, id: &str, frame: [f32; 4]) -> bool {
        if let Some(g) = self.group_of(id)
            && self.overlays[g].panels.len() == 1
        {
            return self.move_group(id, frame);
        }
        if self.hidden.iter().any(|h| h == id) || !self.remove(id) {
            return false;
        }
        self.overlays.push(Group::one(id, frame));
        true
    }

    /// Moves the group the panel `id` floats in to `frame`, on top of the others.
    pub fn move_group(&mut self, id: &str, frame: [f32; 4]) -> bool {
        let Some(g) = self.group_of(id) else {
            return false;
        };
        let last = self.overlays.len() - 1;
        if self.overlays[g].frame == frame && g == last {
            return false;
        }
        let mut group = self.overlays.remove(g);
        group.frame = frame;
        self.overlays.push(group);
        true
    }

    /// Puts the panel `id` in the group of the panel `member` (floating inside the space), at `index`
    /// (before the tab there; `None` or past the end: last), shown. `false` when nothing changes.
    pub fn join(&mut self, id: &str, member: &str, index: Option<usize>) -> bool {
        let Some(g) = self.group_of(member) else {
            return false;
        };
        let group = &mut self.overlays[g];
        let end = group.panels.len();
        if let Some(from) = group.panels.iter().position(|p| p == id) {
            let index = index.unwrap_or(end);
            let to = if from < index { index - 1 } else { index }.min(end - 1);
            if to == from && group.active == from {
                return false;
            }
            let p = group.panels.remove(from);
            group.panels.insert(to, p);
            group.active = to;
            return true;
        }
        if self.hidden.iter().any(|h| h == id) || !self.remove(id) {
            return false;
        }
        // Its group may have moved in the list (the one `id` left closed).
        let Some(g) = self.group_of(member) else {
            return false;
        };
        let group = &mut self.overlays[g];
        let index = index.unwrap_or(group.panels.len()).min(group.panels.len());
        group.panels.insert(index, id.to_string());
        group.active = index;
        true
    }

    /// Shows the tab `index` of the group of the panel `member`.
    pub fn activate_in_group(&mut self, member: &str, index: usize) -> bool {
        let Some(g) = self.group_of(member) else {
            return false;
        };
        let group = &mut self.overlays[g];
        if index >= group.panels.len() || group.active == index {
            return false;
        }
        group.active = index;
        true
    }

    /// Brings the panel `id` to the front: shown again when closed, its tab chosen in its zone or its group,
    /// its group put over the others. `false` when nothing changes (already in front, unknown, or in its own
    /// window: the host raises that one).
    pub fn bring_forward(&mut self, id: &str) -> bool {
        if self.hidden.iter().any(|h| h == id) {
            return self.show(id);
        }
        if let Some(path) = self.find(id) {
            let index = match self.node_mut(&path) {
                Some(Node::Tabs { panels, .. }) => panels.iter().position(|p| p == id),
                _ => None,
            };
            return index.is_some_and(|i| self.activate(&path, i));
        }
        if let Some(g) = self.group_of(id) {
            let index = self.overlays[g].panels.iter().position(|p| p == id).unwrap_or(0);
            let frame = self.overlays[g].frame;
            let chosen = self.activate_in_group(id, index);
            return self.move_group(id, frame) | chosen;
        }
        false
    }

    /// The panels in their own window float inside the space instead (for a host without other windows): each
    /// one alone, at its frame moved by `-origin` (the top left corner of the space in the window).
    pub fn windows_inside(&mut self, [ox, oy]: [f32; 2]) -> bool {
        let floating = std::mem::take(&mut self.floating);
        let changed = !floating.is_empty();
        for (id, [x, y, w, h]) in floating {
            self.overlays.push(Group::one(&id, [x - ox, y - oy, w, h]));
        }
        changed
    }

    /// Puts the panel `id` in its own window at `frame` (x, y, width, height), or moves that window.
    pub fn float(&mut self, id: &str, frame: [f32; 4]) -> bool {
        if let Some((_, r)) = self.floating.iter_mut().find(|(f, _)| f == id) {
            if *r == frame {
                return false;
            }
            *r = frame;
            return true;
        }
        if self.hidden.iter().any(|h| h == id) || !self.remove(id) {
            return false;
        }
        self.floating.push((id.to_string(), frame));
        true
    }

    /// Takes the panel `id` out of the layout (its zone closes when it was alone, unless it is the last).
    pub fn remove(&mut self, id: &str) -> bool {
        if let Some(i) = self.floating.iter().position(|(f, _)| f == id) {
            self.floating.remove(i);
            return true;
        }
        if let Some(g) = self.group_of(id) {
            let group = &mut self.overlays[g];
            let i = group.panels.iter().position(|p| p == id).unwrap_or(0);
            group.panels.remove(i);
            if group.active > i || group.active >= group.panels.len() {
                group.active = group.active.saturating_sub(1);
            }
            if group.panels.is_empty() {
                self.overlays.remove(g);
            }
            return true;
        }
        let Some(path) = self.find(id) else {
            return false;
        };
        if let Some(Node::Tabs { panels, active }) = self.node_mut(&path) {
            let i = panels.iter().position(|p| p == id).unwrap_or(0);
            panels.remove(i);
            if *active > i || *active >= panels.len() {
                *active = active.saturating_sub(1);
            }
        }
        let root = std::mem::replace(
            &mut self.root,
            Node::Tabs {
                panels: Vec::new(),
                active: 0,
            },
        );
        self.root = normalize(root).unwrap_or(Node::Tabs {
            panels: Vec::new(),
            active: 0,
        });
        true
    }

    /// The person closed the panel `id`: it leaves the layout and stays out.
    pub fn close(&mut self, id: &str) -> bool {
        if !self.remove(id) {
            return false;
        }
        if !self.hidden.iter().any(|h| h == id) {
            self.hidden.push(id.to_string());
        }
        true
    }

    /// Shows a panel the person closed again, in the tabs of the first zone.
    pub fn show(&mut self, id: &str) -> bool {
        let Some(i) = self.hidden.iter().position(|h| h == id) else {
            return false;
        };
        self.hidden.remove(i);
        self.put_back(id);
        true
    }

    /// Docks the floating panel `id` (in its own window or inside the space) back, in the tabs of the first
    /// zone.
    pub fn unfloat(&mut self, id: &str) -> bool {
        if !self.floats(id) || !self.remove(id) {
            return false;
        }
        self.put_back(id);
        true
    }

    /// Adds `id` to the tabs of the first zone, shown.
    fn put_back(&mut self, id: &str) {
        let path = self.first_tabs();
        if let Some(Node::Tabs { panels, active }) = self.node_mut(&path) {
            panels.push(id.to_string());
            *active = panels.len() - 1;
        }
    }

    /// Puts the panel `id` in the tabs of the zone `target`, at `index` (before the tab that is there now;
    /// past the end: last), shown: a tab dragged along its own bar changes its place. `false` when nothing
    /// changes.
    pub fn insert(&mut self, id: &str, target: &[usize], index: usize) -> bool {
        let Some(Node::Tabs { panels, active }) = self.node_mut(target) else {
            return false;
        };
        if let Some(from) = panels.iter().position(|p| p == id) {
            let to = if from < index { index - 1 } else { index }.min(panels.len() - 1);
            let was_active = *active == from;
            if to == from {
                if was_active {
                    return false;
                }
                *active = to;
                return true;
            }
            let p = panels.remove(from);
            panels.insert(to, p);
            *active = to;
            return true;
        }
        // From another zone or floating: mark the place, take the panel out (paths change when its zone
        // closes), and put it where the mark is.
        const MARK: &str = "\u{0}insert";
        let index = index.min(panels.len());
        panels.insert(index, MARK.to_string());
        if *active >= index {
            *active += 1;
        }
        if !self.remove(id) {
            if let Some(path) = self.find(MARK)
                && let Some(Node::Tabs { panels, active }) = self.node_mut(&path)
            {
                let i = panels.iter().position(|p| p == MARK).unwrap_or(0);
                panels.remove(i);
                if *active > i {
                    *active -= 1;
                }
            }
            return false;
        }
        let Some(path) = self.find(MARK) else {
            return false;
        };
        let Some(Node::Tabs { panels, active }) = self.node_mut(&path) else {
            return false;
        };
        let i = panels.iter().position(|p| p == MARK).unwrap_or(0);
        panels[i] = id.to_string();
        *active = i;
        true
    }

    /// Moves the panel `id` onto the zone `target`, at `side`: in its tabs (center), or in a new zone that
    /// cuts it in two. `false` when nothing changes.
    pub fn dock(&mut self, id: &str, target: &[usize], side: Side) -> bool {
        let Some(Node::Tabs { panels, .. }) = self.node(target) else {
            return false;
        };
        let alone = panels.len() == 1 && panels[0] == id;
        let here = panels.iter().position(|p| p == id);
        if side == Side::Center {
            if let Some(i) = here {
                return self.activate(target, i);
            }
        } else if alone {
            // Cutting a zone to put its only panel beside itself changes nothing.
            return false;
        }
        // Mark the target, so that it is found again once the panel left its zone (paths change when a
        // zone closes).
        const MARK: &str = "\u{0}target";
        if let Some(Node::Tabs { panels, .. }) = self.node_mut(target) {
            panels.push(MARK.to_string());
        }
        self.remove(id);
        let Some(path) = self.find(MARK) else {
            return false;
        };
        let Some(Node::Tabs { panels, active }) = self.node_mut(&path) else {
            return false;
        };
        panels.retain(|p| p != MARK);
        if *active >= panels.len() {
            *active = panels.len().saturating_sub(1);
        }
        if side == Side::Center {
            panels.push(id.to_string());
            *active = panels.len() - 1;
            return true;
        }
        let vertical = matches!(side, Side::Top | Side::Bottom);
        let before = matches!(side, Side::Left | Side::Top);
        let new = Node::Tabs {
            panels: vec![id.to_string()],
            active: 0,
        };
        // In a cut of the same direction, the new zone is a sibling that takes half of the target's share.
        if let Some((&last, parent)) = path.split_last()
            && let Some(Node::Split {
                vertical: v,
                children,
            }) = self.node_mut(parent)
            && *v == vertical
        {
            let half = children[last].0 / 2.0;
            children[last].0 = half;
            children.insert(if before { last } else { last + 1 }, (half, new));
            return true;
        }
        let Some(node) = self.node_mut(&path) else {
            return false;
        };
        let old = std::mem::replace(
            node,
            Node::Tabs {
                panels: Vec::new(),
                active: 0,
            },
        );
        let children = if before {
            vec![(0.5, new), (0.5, old)]
        } else {
            vec![(0.5, old), (0.5, new)]
        };
        *node = Node::Split { vertical, children };
        true
    }
}

/// Reads the node of `lines[*i]` and its children (lines indented deeper), moving `i` past them.
fn parse_node(lines: &[(usize, &str)], i: &mut usize, indent: usize, line: &str) -> Option<Node> {
    *i += 1;
    let mut words = line.split_whitespace();
    match words.next()? {
        "tabs" => {
            let mut panels = Vec::new();
            let mut active = 0;
            for w in words {
                let (id, on) = match w.strip_suffix('*') {
                    Some(id) => (id, true),
                    None => (w, false),
                };
                if id.is_empty() || panels.iter().any(|p| p == id) {
                    continue;
                }
                if on {
                    active = panels.len();
                }
                panels.push(id.to_string());
            }
            Some(Node::Tabs { panels, active })
        }
        "split" => {
            let vertical = words.next() == Some("vertical");
            let mut children = Vec::new();
            while *i < lines.len() && lines[*i].0 > indent {
                let (child_indent, child) = lines[*i];
                let (share, rest) = child.split_once(char::is_whitespace).unwrap_or((child, ""));
                match share.parse::<f32>() {
                    Ok(s) if s.is_finite() => {
                        if let Some(n) = parse_node(lines, i, child_indent, rest.trim()) {
                            children.push((s.max(0.0), n));
                        }
                    }
                    _ => *i += 1,
                }
            }
            Some(Node::Split { vertical, children })
        }
        _ => None,
    }
}

fn write_node(out: &mut String, n: &Node, depth: usize, share: Option<f32>) {
    out.push_str(&"  ".repeat(depth));
    if let Some(s) = share {
        // Three decimals: enough for a handle, and the text stays stable.
        let s = format!("{:.3}", s);
        let s = s.trim_end_matches('0').trim_end_matches('.');
        let _ = write!(out, "{s} ");
    }
    match n {
        Node::Tabs { panels, active } => {
            out.push_str("tabs");
            for (i, p) in panels.iter().enumerate() {
                let _ = write!(out, " {p}{}", if i == *active { "*" } else { "" });
            }
            out.push('\n');
        }
        Node::Split { vertical, children } => {
            let _ = writeln!(out, "split {}", if *vertical { "vertical" } else { "horizontal" });
            for (s, c) in children {
                write_node(out, c, depth + 1, Some(*s));
            }
        }
    }
}

/// Closes the empty zones, replaces a cut of one zone by that zone, merges a cut into its parent of the
/// same direction, and makes the shares add up to 1. `None`: nothing is left.
fn normalize(n: Node) -> Option<Node> {
    match n {
        Node::Tabs { panels, active } => {
            if panels.is_empty() {
                return None;
            }
            let active = active.min(panels.len() - 1);
            Some(Node::Tabs { panels, active })
        }
        Node::Split { vertical, children } => {
            let mut kept: Vec<(f32, Node)> = Vec::new();
            for (s, c) in children {
                match normalize(c) {
                    Some(Node::Split {
                        vertical: v,
                        children: inner,
                    }) if v == vertical => {
                        // A cut of the same direction: its zones join this one, with their part of its share.
                        kept.extend(inner.into_iter().map(|(cs, c)| (s * cs, c)));
                    }
                    Some(c) => kept.push((s, c)),
                    None => {}
                }
            }
            match kept.len() {
                0 => None,
                1 => kept.pop().map(|(_, c)| c),
                n => {
                    let sum: f32 = kept.iter().map(|(s, _)| *s).sum();
                    for (s, _) in &mut kept {
                        *s = if sum > 0.0 { *s / sum } else { 1.0 / n as f32 };
                    }
                    Some(Node::Split {
                        vertical,
                        children: kept,
                    })
                }
            }
        }
    }
}

/// Keeps only the panels `known`, once each, noting them in `seen`; then normalizes.
fn keep(n: Node, known: &dyn Fn(&str) -> bool, seen: &mut Vec<String>) -> Option<Node> {
    let n = match n {
        Node::Tabs { panels, active } => {
            let shown = panels.get(active).cloned();
            let panels: Vec<String> = panels
                .into_iter()
                .filter(|p| known(p) && !seen.contains(p))
                .collect();
            seen.extend(panels.iter().cloned());
            let active = shown
                .and_then(|s| panels.iter().position(|p| *p == s))
                .unwrap_or(0);
            Node::Tabs { panels, active }
        }
        Node::Split { vertical, children } => Node::Split {
            vertical,
            children: children
                .into_iter()
                .filter_map(|(s, c)| keep(c, known, seen).map(|c| (s, c)))
                .collect(),
        },
    };
    normalize(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    const EDITOR: &str = "veka-dock 1
split horizontal
  0.25 tabs scene* inspector
  0.75 split vertical
    0.7 tabs viewport*
    0.3 tabs console*
hidden profiler
";

    fn ids(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn the_text_goes_and_comes_back() {
        let l = DockLayout::parse(EDITOR);
        assert_eq!(l.to_text(), EDITOR);
        assert_eq!(l.find("console"), Some(vec![1, 1]));
        assert_eq!(l.hidden, ids(&["profiler"]));
    }

    #[test]
    fn unknown_ids_leave_and_missing_ones_go_to_the_first_zone() {
        let mut l = DockLayout::parse(EDITOR);
        l.fit(&ids(&["scene", "viewport", "console", "assets", "profiler"]));
        // `inspector` is unknown: gone. `assets` is new: in the first zone. `profiler` stays closed.
        assert_eq!(
            l.node(&[0]),
            Some(&Node::Tabs {
                panels: ids(&["scene", "assets"]),
                active: 0
            })
        );
        assert_eq!(l.hidden, ids(&["profiler"]));
        // Nothing known: one zone with every panel.
        let mut e = DockLayout::parse("");
        e.fit(&ids(&["a", "b"]));
        assert_eq!(e.to_text(), "veka-dock 1\ntabs a* b\n");
        // A text that is not a layout is ignored.
        let mut bad = DockLayout::parse("hello\n  world 12\n");
        bad.fit(&ids(&["a"]));
        assert_eq!(bad.to_text(), "veka-dock 1\ntabs a*\n");
    }

    #[test]
    fn dropping_on_each_side_cuts_the_zone() {
        for (side, text) in [
            (
                Side::Left,
                "veka-dock 1\nsplit horizontal\n  0.5 tabs b*\n  0.5 tabs a*\n",
            ),
            (
                Side::Right,
                "veka-dock 1\nsplit horizontal\n  0.5 tabs a*\n  0.5 tabs b*\n",
            ),
            (
                Side::Top,
                "veka-dock 1\nsplit vertical\n  0.5 tabs b*\n  0.5 tabs a*\n",
            ),
            (
                Side::Bottom,
                "veka-dock 1\nsplit vertical\n  0.5 tabs a*\n  0.5 tabs b*\n",
            ),
        ] {
            let mut l = DockLayout::tabs(&["a", "b"]);
            assert!(l.dock("b", &[], side), "{side:?}");
            assert_eq!(l.to_text(), text, "{side:?}");
        }
    }

    #[test]
    fn dropping_in_the_center_joins_the_tabs_and_closes_the_empty_zone() {
        let mut l = DockLayout::parse(EDITOR);
        assert!(l.dock("console", &[1, 0], Side::Center));
        assert_eq!(
            l.to_text(),
            "veka-dock 1\nsplit horizontal\n  0.25 tabs scene* inspector\n  0.75 tabs viewport console*\nhidden profiler\n"
        );
        // Onto its own zone: it only becomes the shown tab.
        assert!(l.dock("viewport", &[1], Side::Center));
        assert!(!l.dock("viewport", &[1], Side::Center));
    }

    #[test]
    fn a_cut_of_the_same_direction_gets_a_sibling() {
        let mut l = DockLayout::parse(EDITOR);
        assert!(l.dock("inspector", &[1, 1], Side::Bottom));
        assert_eq!(
            l.to_text(),
            "veka-dock 1\nsplit horizontal\n  0.25 tabs scene*\n  0.75 split vertical\n    0.7 tabs viewport*\n    0.15 tabs console*\n    0.15 tabs inspector*\nhidden profiler\n"
        );
        // A zone's only panel beside itself: nothing.
        assert!(!l.dock("inspector", &[1, 2], Side::Left));
        // Only a zone of tabs takes a drop.
        assert!(!l.dock("scene", &[1], Side::Left));
    }

    #[test]
    fn closing_and_showing_a_panel() {
        let mut l = DockLayout::parse(EDITOR);
        assert!(l.close("console"));
        assert_eq!(
            l.to_text(),
            "veka-dock 1\nsplit horizontal\n  0.25 tabs scene* inspector\n  0.75 tabs viewport*\nhidden profiler console\n"
        );
        l.fit(&ids(&["scene", "inspector", "viewport", "console", "profiler"]));
        assert!(l.find("console").is_none(), "a closed panel stays closed");
        assert!(l.show("console"));
        assert_eq!(l.find("console"), Some(vec![0]));
    }

    #[test]
    fn floating_panels() {
        let mut l = DockLayout::parse(EDITOR);
        assert!(l.float("console", [120.0, 80.0, 320.0, 240.0]));
        assert_eq!(
            l.to_text(),
            "veka-dock 1\nsplit horizontal\n  0.25 tabs scene* inspector\n  0.75 tabs viewport*\nfloat console 120 80 320 240\nhidden profiler\n"
        );
        // The text goes and comes back; a floating panel is not missing.
        let mut back = DockLayout::parse(&l.to_text());
        back.fit(&ids(&["scene", "inspector", "viewport", "console", "profiler"]));
        assert_eq!(back, l);
        // Moved by the person.
        assert!(l.float("console", [10.0, 20.0, 300.0, 200.0]));
        assert!(!l.float("console", [10.0, 20.0, 300.0, 200.0]));
        assert_eq!(l.floating_frame("console"), Some([10.0, 20.0, 300.0, 200.0]));
        // Docked onto a zone, or back to the first zone.
        assert!(l.dock("console", &[1], Side::Center));
        assert!(l.floating.is_empty());
        assert_eq!(l.find("console"), Some(vec![1]));
        assert!(l.float("scene", [0.0, 0.0, 100.0, 100.0]));
        assert!(l.unfloat("scene"));
        assert_eq!(l.find("scene"), Some(vec![0]));
        // Closed while floating: hidden.
        assert!(l.float("scene", [0.0, 0.0, 100.0, 100.0]));
        assert!(l.close("scene"));
        assert!(l.floating.is_empty() && l.hidden.contains(&"scene".to_string()));
        // Unknown floating ids leave.
        let mut u = DockLayout::parse("float ghost 1 2 3 4\ntabs a\n");
        u.fit(&ids(&["a"]));
        assert!(u.floating.is_empty());
    }

    #[test]
    fn panels_inside_the_space() {
        let all = ids(&["scene", "inspector", "viewport", "console", "profiler"]);
        let mut l = DockLayout::parse(EDITOR);
        assert!(l.overlay("console", [50.0, 60.0, 320.0, 240.0]));
        assert!(l.find("console").is_none());
        assert!(
            l.to_text()
                .ends_with("overlay console 50 60 320 240\nhidden profiler\n"),
            "{}",
            l.to_text()
        );
        // The text goes and comes back.
        let mut back = DockLayout::parse(&l.to_text());
        back.fit(&all);
        assert_eq!(back, l);
        // The one that moves comes on top.
        assert!(l.overlay("scene", [0.0, 0.0, 200.0, 150.0]));
        assert!(l.overlay("console", [70.0, 60.0, 320.0, 240.0]));
        assert_eq!(
            l.overlays
                .iter()
                .map(|g| g.panels[0].as_str())
                .collect::<Vec<_>>(),
            ["scene", "console"]
        );
        assert!(!l.overlay("console", [70.0, 60.0, 320.0, 240.0]));
        // Into its own window, and back inside.
        assert!(l.float("console", [10.0, 10.0, 300.0, 200.0]));
        assert!(l.overlay_frame("console").is_none() && l.floating_frame("console").is_some());
        assert!(l.overlay("console", [5.0, 5.0, 300.0, 200.0]));
        assert!(l.floating.is_empty());
        // Docked on the side of a zone, or back to the first zone.
        assert!(l.dock("console", &[1], Side::Bottom));
        assert!(l.overlay_frame("console").is_none());
        assert!(l.find("console").is_some());
        assert!(l.unfloat("scene"));
        assert_eq!(l.find("scene"), Some(vec![0]));
        assert!(l.overlays.is_empty());
        // Closed: hidden.
        assert!(l.overlay("scene", [0.0, 0.0, 200.0, 150.0]));
        assert!(l.close("scene"));
        assert!(l.overlays.is_empty() && l.hidden.contains(&"scene".to_string()));
        // An id is in one place only.
        let mut u =
            DockLayout::parse("tabs a b\noverlay a 1 2 3 4\nfloat a 5 6 7 8\noverlay ghost 1 2 3 4\n");
        u.fit(&ids(&["a", "b"]));
        assert_eq!(u.overlays.len(), 1);
        assert!(u.floating.is_empty() && u.find("a").is_none());
    }

    #[test]
    fn tabs_in_another_order() {
        let mut l = DockLayout::parse("veka-dock 1\nsplit horizontal\n  0.5 tabs a* b c\n  0.5 tabs d*\n");
        // Along its own bar: before the tab at the index.
        assert!(l.insert("a", &[0], 2));
        assert!(l.to_text().contains("tabs b a* c\n"), "{}", l.to_text());
        assert!(l.insert("a", &[0], 3));
        assert!(l.to_text().contains("tabs b c a*\n"), "{}", l.to_text());
        assert!(l.insert("a", &[0], 0));
        assert!(l.to_text().contains("tabs a* b c\n"), "{}", l.to_text());
        assert!(!l.insert("a", &[0], 1), "already there and shown");
        // From another zone: at its place; the zone it left closes.
        assert!(l.insert("d", &[0], 1));
        assert_eq!(l.to_text(), "veka-dock 1\ntabs a d* b c\n");
        // A floating panel too.
        assert!(l.overlay("b", [0.0, 0.0, 200.0, 100.0]));
        assert!(l.insert("b", &[], 0));
        assert_eq!(l.to_text(), "veka-dock 1\ntabs b* a d c\n");
        // A closed panel does not come back this way.
        assert!(l.close("c"));
        assert!(!l.insert("c", &[], 0));
        assert_eq!(l.to_text(), "veka-dock 1\ntabs b* a d\nhidden c\n");
    }

    #[test]
    fn floating_groups() {
        let all = ids(&["a", "b", "c", "d"]);
        let mut l = DockLayout::parse("veka-dock 1\ntabs a* b c d\n");
        assert!(l.overlay("b", [10.0, 20.0, 300.0, 200.0]));
        // Another panel joins its group: tabs in one frame, the new one shown.
        assert!(l.join("c", "b", None));
        assert_eq!(
            l.to_text(),
            "veka-dock 1\ntabs a* d\noverlay b c* 10 20 300 200\n"
        );
        assert!(l.join("d", "b", Some(0)));
        assert_eq!(l.overlays[0].panels, ["d", "b", "c"]);
        // The text goes and comes back.
        let mut back = DockLayout::parse(&l.to_text());
        back.fit(&all);
        assert_eq!(back, l);
        // In another order, another tab shown.
        assert!(l.join("d", "b", Some(3)));
        assert_eq!(l.overlays[0].panels, ["b", "c", "d"]);
        assert!(l.activate_in_group("b", 0));
        // The group moves as one.
        assert!(l.move_group("c", [50.0, 60.0, 300.0, 200.0]));
        assert_eq!(l.overlay_frame("d"), Some([50.0, 60.0, 300.0, 200.0]));
        // A tab dragged out floats alone; one docked or closed leaves the group.
        assert!(l.overlay("d", [0.0, 0.0, 200.0, 100.0]));
        assert_eq!(l.overlays.len(), 2);
        assert!(l.insert("c", &[], 0));
        assert!(l.close("b"));
        assert_eq!(
            l.to_text(),
            "veka-dock 1\ntabs c* a\noverlay d 0 0 200 100\nhidden b\n"
        );
        // Unknown and repeated ids leave; a group left empty goes.
        let mut u = DockLayout::parse("tabs a\noverlay x* a b 1 2 3 4\noverlay ghost 1 2 3 4\n");
        u.fit(&ids(&["a", "b"]));
        assert_eq!(u.overlays.len(), 1);
        assert_eq!(u.overlays[0].panels, ["a", "b"]);
        assert_eq!(u.overlays[0].active, 0);
    }

    #[test]
    fn shares_and_sides() {
        let mut l = DockLayout::parse(EDITOR);
        assert!(l.set_shares(&[1], &[1.0, 3.0]));
        assert!(
            l.to_text()
                .contains("    0.25 tabs viewport*\n    0.75 tabs console*\n")
        );
        assert!(!l.set_shares(&[1], &[1.0]));
        assert_eq!(Side::at(5.0, 50.0, 100.0, 100.0), Side::Left);
        assert_eq!(Side::at(95.0, 50.0, 100.0, 100.0), Side::Right);
        assert_eq!(Side::at(50.0, 5.0, 100.0, 100.0), Side::Top);
        assert_eq!(Side::at(50.0, 90.0, 100.0, 100.0), Side::Bottom);
        assert_eq!(Side::at(50.0, 50.0, 100.0, 100.0), Side::Center);
        assert_eq!(Side::drop_at(5.0, 50.0, 100.0, 100.0), Some(Side::Left));
        assert_eq!(Side::drop_at(50.0, 95.0, 100.0, 100.0), Some(Side::Bottom));
        assert_eq!(Side::drop_at(55.0, 45.0, 100.0, 100.0), Some(Side::Center));
        assert_eq!(Side::drop_at(22.0, 24.0, 100.0, 100.0), None);
    }
}
