//! The edits of Veka Editor's Design mode on a `.vk` text: each one changes only the bytes it needs, and is
//! refused when the text would no longer read. Shared by the editor (through the `vk…` functions of `.vk`)
//! and the MCP server (`design_edit`).

use std::fs;
use std::path::Path;

use crate::edit::{EditReport, confine, write_file};

/// One edit of the Design mode. Declarations are named by their id in the tree (`"0.2.1"`, see
/// [`veka_lang::declarations`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DesignEdit {
    /// Sets the argument `label` of a declaration (`.vk` code), adding it when it has none.
    SetArgument {
        id: String,
        label: String,
        value: String,
    },
    /// Writes `code` (one view) as the child `index` of `parent` (the last one when past its children).
    InsertChild {
        parent: String,
        index: usize,
        code: String,
    },
    /// Removes a declaration.
    Remove { id: String },
    /// Writes a copy of a declaration right after it.
    Duplicate { id: String },
    /// Moves a declaration into `parent`, where it becomes the child `index`.
    Move {
        id: String,
        parent: String,
        index: usize,
    },
    /// Sets the arguments of a modifier (`.vk` code without parentheses), adding it when it has none.
    SetModifier {
        id: String,
        name: String,
        arguments: String,
    },
    /// Removes a modifier.
    RemoveModifier { id: String, name: String },
    /// Writes `@State var name = value` in the view `view`.
    AddState {
        view: String,
        name: String,
        value: String,
    },
    /// Replaces the statements of a declaration's action (a Button's closure) with `code`.
    SetAction { id: String, code: String },
    /// Prepares the entry view `view` to show the screen `name`, written in `file`, when its name is pushed
    /// on the navigation path (`NavigationLink("…", value: "Name")`, `path.append("Name")`).
    RouteScreen {
        view: String,
        name: String,
        file: String,
    },
    /// Shows the screen `name`, written in `file` (empty: the same file), in a sheet of `view`:
    /// `@State var showName = false` and `.sheet(isPresented: $showName) { Name().on(close) { … } }`.
    /// The screen declares `@Event close` (`emit close` closes it).
    SheetScreen {
        view: String,
        name: String,
        file: String,
    },
    /// The entry view's page `name` (see `RouteScreen`) is listened to for `events` ("go": push the page
    /// it names, "back": take the last one away), so that `emit go("Detail")` and `emit back` navigate.
    ListenScreen { name: String, events: Vec<String> },
}

impl DesignEdit {
    /// The edit named `op` (`"set_argument"`, `"insert_child"`…), its parameters read by `get`.
    pub fn parse(op: &str, get: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let need = |key: &str| get(key).ok_or_else(|| format!("`{op}` needs `{key}`"));
        let index = |key: &str| -> Result<usize, String> {
            match get(key) {
                None => Ok(usize::MAX),
                Some(v) => v.parse().map_err(|_| format!("`{key}` must be a whole number")),
            }
        };
        Ok(match op {
            "set_argument" => Self::SetArgument {
                id: need("id")?,
                label: need("label")?,
                value: need("value")?,
            },
            "insert_child" => Self::InsertChild {
                parent: need("parent")?,
                index: index("index")?,
                code: need("code")?,
            },
            "remove" => Self::Remove { id: need("id")? },
            "duplicate" => Self::Duplicate { id: need("id")? },
            "move" => Self::Move {
                id: need("id")?,
                parent: need("parent")?,
                index: index("index")?,
            },
            "set_modifier" => Self::SetModifier {
                id: need("id")?,
                name: need("name")?,
                arguments: get("arguments").unwrap_or_default(),
            },
            "remove_modifier" => Self::RemoveModifier {
                id: need("id")?,
                name: need("name")?,
            },
            "add_state" => Self::AddState {
                view: need("view")?,
                name: need("name")?,
                value: need("value")?,
            },
            "set_action" => Self::SetAction {
                id: need("id")?,
                code: get("code").unwrap_or_default(),
            },
            "route_screen" => Self::RouteScreen {
                view: need("view")?,
                name: need("name")?,
                file: need("file")?,
            },
            "listen_screen" => Self::ListenScreen {
                name: need("name")?,
                events: need("arguments")?
                    .split(',')
                    .map(|e| e.trim().to_string())
                    .filter(|e| !e.is_empty())
                    .collect(),
            },
            "sheet_screen" => Self::SheetScreen {
                view: need("view")?,
                name: need("name")?,
                file: get("file").unwrap_or_default(),
            },
            _ => return Err(format!("unknown operation `{op}`")),
        })
    }
}

/// `source` with the edit made, and the id of the declaration it changed or wrote (empty for a removal or
/// a new state).
pub fn apply(source: &str, edit: &DesignEdit) -> Result<(String, String), String> {
    let refused = || {
        "the edit was refused: no such declaration, view or modifier, or the code would no longer read"
            .to_string()
    };
    let keep = |out: Option<String>, id: &str| out.map(|o| (o, id.to_string())).ok_or_else(refused);
    match edit {
        DesignEdit::SetArgument { id, label, value } => {
            keep(veka_lang::set_argument(source, id, label, value), id)
        }
        DesignEdit::InsertChild { parent, index, code } => {
            let count = veka_lang::declarations(source)
                .iter()
                .filter(|d| d.id.rsplit_once('.').map(|(p, _)| p) == Some(parent.as_str()))
                .count();
            let id = format!("{parent}.{}", (*index).min(count));
            keep(veka_lang::insert_child(source, parent, *index, code), &id)
        }
        DesignEdit::Remove { id } => keep(veka_lang::remove_declaration(source, id), ""),
        DesignEdit::Duplicate { id } => veka_lang::duplicate_declaration(source, id).ok_or_else(refused),
        DesignEdit::Move { id, parent, index } => {
            veka_lang::move_declaration(source, id, parent, *index).ok_or_else(refused)
        }
        DesignEdit::SetModifier { id, name, arguments } => {
            keep(veka_lang::set_modifier(source, id, name, arguments), id)
        }
        DesignEdit::RemoveModifier { id, name } => keep(veka_lang::remove_modifier(source, id, name), id),
        DesignEdit::AddState { view, name, value } => {
            keep(veka_lang::add_state(source, view, name, value), "")
        }
        DesignEdit::SetAction { id, code } => {
            let lines: Vec<String> = code.lines().map(str::to_string).collect();
            keep(veka_lang::set_action(source, id, &lines), id)
        }
        DesignEdit::RouteScreen { view, name, file } => {
            veka_lang::route_screen(source, view, name, file, "").ok_or_else(refused)
        }
        DesignEdit::ListenScreen { name, events } => {
            let events: Vec<&str> = events.iter().map(String::as_str).collect();
            keep(veka_lang::listen_screen(source, name, &events), "")
        }
        DesignEdit::SheetScreen { view, name, file } => keep(
            veka_lang::sheet_screen(source, view, name, file).map(|(code, _)| code),
            "",
        ),
    }
}

/// Makes the edit in the file `path` (confined to `root`, see [`confine`]) and writes it if it has no
/// more problems than before. The report, and the id of the declaration it changed or wrote.
pub fn design_edit_file(root: &Path, path: &Path, edit: &DesignEdit) -> Result<(EditReport, String), String> {
    let path = confine(root, path)?;
    let source = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let (updated, id) = apply(&source, edit)?;
    Ok((write_file(root, &path, &updated, false)?, id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edits_are_parsed_and_applied() {
        let src = "view A {\n    VStack {\n        Text(\"a\")\n    }\n}\n";
        let get = |k: &str| match k {
            "parent" => Some("0".to_string()),
            "code" => Some("Text(\"b\")".to_string()),
            _ => None,
        };
        let e = DesignEdit::parse("insert_child", get).unwrap();
        let (out, id) = apply(src, &e).unwrap();
        assert_eq!(id, "0.1");
        assert!(
            out.contains("        Text(\"a\")\n        Text(\"b\")\n"),
            "{out}"
        );
        assert!(DesignEdit::parse("remove", |_| None).is_err());
        assert!(DesignEdit::parse("explode", |_| None).is_err());
        let gone = DesignEdit::Remove { id: "5".into() };
        assert!(apply(src, &gone).is_err());
    }
}
