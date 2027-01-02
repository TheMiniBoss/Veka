//! The parser: tokens → [`Module`]. Recursive descent written by hand; an error in a line does not prevent
//! from reading the next ones.

use std::rc::Rc;

use veka_foundation::Color;

use crate::ast::*;
use crate::lexer::{StrPiece, Tok, Token, lex};
use crate::{Diagnostic, Span};

type R<T> = Result<T, Diagnostic>;

/// Reads a `.vk` file. Returns the module (at best, even with errors) and the errors.
pub fn parse(source: &str) -> (Module, Vec<Diagnostic>) {
    parse_tokens(lex(source, Span::START))
}

pub(crate) fn parse_tokens((tokens, mut errors): (Vec<Token>, Vec<Diagnostic>)) -> (Module, Vec<Diagnostic>) {
    let mut p = Parser {
        t: tokens,
        i: 0,
        errors: Vec::new(),
        in_loop: false,
        in_switch: false,
    };
    let module = p.module();
    errors.append(&mut p.errors);
    (module, errors)
}

/// Reads a single expression.
pub fn parse_expr(source: &str) -> R<Expr> {
    parse_expr_at(source, Span::START)
}

fn parse_expr_at(source: &str, at: Span) -> R<Expr> {
    let (tokens, errors) = lex(source, at);
    if let Some(e) = errors.into_iter().next() {
        return Err(e);
    }
    let mut p = Parser {
        t: tokens,
        i: 0,
        errors: Vec::new(),
        in_loop: false,
        in_switch: false,
    };
    p.skip_newlines();
    let e = p.expr(false)?;
    p.skip_newlines();
    if !p.at_eof() {
        return Err(p.unexpected("the end of the expression"));
    }
    Ok(e)
}

struct Parser {
    t: Vec<Token>,
    i: usize,
    errors: Vec<Diagnostic>,
    /// What is read is in a loop, in a `switch` (of the same function): `break` and `continue` go there.
    in_loop: bool,
    in_switch: bool,
}

fn describe(t: &Tok) -> String {
    match t {
        Tok::Ident(n) => format!("`{n}`"),
        Tok::Attr(n) => format!("`@{n}`"),
        Tok::Binding(n) => format!("`${n}`"),
        Tok::Int(v) => format!("`{v}`"),
        Tok::Float(v) => format!("`{v}`"),
        Tok::Str(_) => "a string".into(),
        Tok::Color(..) => "a color".into(),
        Tok::Punct(p) => format!("`{p}`"),
        Tok::Newline => "an end of line".into(),
        Tok::Eof => "the end of the file".into(),
    }
}

impl Parser {
    fn peek(&self) -> &Tok {
        &self.t[self.i.min(self.t.len() - 1)].tok
    }

    fn peek_at(&self, k: usize) -> &Tok {
        &self.t[(self.i + k).min(self.t.len() - 1)].tok
    }

    /// After `{` (and possible line ends): `name:` announces a record.
    fn record_ahead(&self) -> bool {
        let mut k = 1;
        while matches!(self.peek_at(k), Tok::Newline) {
            k += 1;
        }
        matches!(
            (self.peek_at(k), self.peek_at(k + 1)),
            (Tok::Ident(_), Tok::Punct(":"))
        )
    }

    fn span(&self) -> Span {
        self.t[self.i.min(self.t.len() - 1)].span
    }

    fn bump(&mut self) -> Token {
        let t = self.t[self.i.min(self.t.len() - 1)].clone();
        if self.i < self.t.len() - 1 {
            self.i += 1;
        }
        t
    }

    fn at_eof(&self) -> bool {
        matches!(self.peek(), Tok::Eof)
    }

    fn is(&self, p: &str) -> bool {
        matches!(self.peek(), Tok::Punct(q) if *q == p)
    }

    fn is_ident(&self, name: &str) -> bool {
        matches!(self.peek(), Tok::Ident(n) if n == name)
    }

    fn eat(&mut self, p: &str) -> bool {
        if self.is(p) {
            self.bump();
            true
        } else {
            false
        }
    }

    fn unexpected(&self, wanted: &str) -> Diagnostic {
        Diagnostic::error(
            self.span(),
            format!("{wanted} is expected, found {}", describe(self.peek())),
        )
    }

    fn expect(&mut self, p: &str) -> R<()> {
        if self.eat(p) {
            Ok(())
        } else {
            Err(self.unexpected(&format!("`{p}`")))
        }
    }

    fn ident(&mut self, what: &str) -> R<String> {
        match self.peek().clone() {
            Tok::Ident(n) => {
                self.bump();
                Ok(n)
            }
            _ => Err(self.unexpected(what)),
        }
    }

    fn skip_newlines(&mut self) {
        while matches!(self.peek(), Tok::Newline | Tok::Punct(";")) {
            self.bump();
        }
    }

    /// After an error: skips to the end of the line (or to the `}` that closes the block).
    fn sync(&mut self) {
        let mut depth = 0i32;
        loop {
            match self.peek() {
                Tok::Eof => return,
                Tok::Newline if depth <= 0 => return,
                Tok::Punct("{") => depth += 1,
                Tok::Punct("}") => {
                    if depth <= 0 {
                        return;
                    }
                    depth -= 1;
                }
                _ => {}
            }
            self.bump();
        }
    }

    fn module(&mut self) -> Module {
        let mut items = Vec::new();
        loop {
            self.skip_newlines();
            if self.at_eof() {
                break;
            }
            let r = if self.is_ident("view") {
                self.view().map(Item::View)
            } else if self.is_ident("theme") {
                self.theme().map(Item::Theme)
            } else if self.is_ident("func") {
                self.func().and_then(|f| {
                    // It changes nothing outside: without a value, it does nothing.
                    if matches!(f.body.last(), None | Some(Stmt::Let { .. } | Stmt::Var { .. })) {
                        return Err(Diagnostic::error(
                            f.span,
                            format!("`func {}`: the last line must be a value", f.name),
                        ));
                    }
                    Ok(Item::Func(f))
                })
            } else if self.is_ident("timeline") {
                self.timeline().map(Item::Timeline)
            } else if self.is_ident("import") {
                self.import().map(Item::Import)
            } else if self.is_ident("use") {
                let span = self.span();
                self.bump();
                self.ident("the prefix of a plugin (`use lyoka`)")
                    .map(|prefix| Item::Use(UseDecl { prefix, span }))
            } else if self.is_ident("window") {
                self.window().map(Item::Window)
            } else if self.is_ident("documentGroup") {
                self.window().map(|mut w| {
                    w.document = true;
                    Item::Window(w)
                })
            } else if matches!(self.peek(), Tok::Attr(a) if a == "Observable") {
                self.class().map(Item::Class)
            } else if self.is_ident("class") {
                Err(Diagnostic::error(
                    self.span(),
                    "a shared class is written `@Observable class Name { var field = value }`",
                ))
            } else {
                Err(self.unexpected(
                    "`view`, `window`, `theme`, `func`, `timeline`, `@Observable class`, `import` or `use`",
                ))
            };
            match r {
                Ok(item) => items.push(item),
                Err(e) => {
                    self.errors.push(e);
                    // Skips to the next declaration.
                    while !self.at_eof() && !TOP.iter().any(|k| self.is_ident(k)) {
                        self.bump();
                    }
                }
            }
        }
        Module { items }
    }

    fn import(&mut self) -> R<ImportDecl> {
        let span = self.span();
        self.bump();
        match self.peek().clone() {
            Tok::Str(pieces) => {
                self.bump();
                let mut path = String::new();
                for p in pieces {
                    match p {
                        StrPiece::Text(t) => path.push_str(&t),
                        StrPiece::Code(_, at) => {
                            return Err(Diagnostic::error(at, "`import`: a path without `\\(…)`"));
                        }
                    }
                }
                let alias = if self.is_ident("as") {
                    self.bump();
                    Some(self.ident("the name of the import")?)
                } else {
                    None
                };
                Ok(ImportDecl { path, alias, span })
            }
            _ => Err(self.unexpected("a path between quotes")),
        }
    }

    fn func(&mut self) -> R<FuncDecl> {
        let span = self.span();
        self.bump();
        let name = self.ident("the name of the function")?;
        self.expect("(")?;
        let mut params = Vec::new();
        loop {
            if self.eat(")") {
                break;
            }
            let p = self.ident("a parameter")?;
            let ty = if self.eat(":") {
                Some(self.type_name()?)
            } else {
                None
            };
            params.push((std::rc::Rc::from(p), ty));
            if !self.eat(",") {
                self.expect(")")?;
                break;
            }
        }
        let ret = if self.eat("->") {
            Some(self.type_name()?)
        } else {
            None
        };
        let body = self.fresh_block()?;
        Ok(FuncDecl {
            name,
            params,
            ret,
            body,
            span,
        })
    }

    fn window(&mut self) -> R<WindowDecl> {
        let span = self.span();
        self.bump();
        let name = self.ident("the name of the window")?;
        let args = if self.eat("(") { self.args()? } else { Vec::new() };
        let body = self.block()?;
        Ok(WindowDecl {
            name,
            args,
            body,
            span,
            document: false,
        })
    }

    fn timeline(&mut self) -> R<TimelineDecl> {
        let span = self.span();
        self.bump();
        let name = self.ident("the name of the timeline")?;
        let args = if self.eat("(") { self.args()? } else { Vec::new() };
        self.expect("{")?;
        let mut tracks = Vec::new();
        let mut events = Vec::new();
        loop {
            self.skip_newlines();
            if self.eat("}") {
                break;
            }
            if self.at_eof() {
                return Err(Diagnostic::error(
                    span,
                    format!("`timeline {name}`: the closing `}}` is missing"),
                ));
            }
            let r = if self.is_ident("track") {
                self.track().map(|t| tracks.push(t))
            } else if self.is_ident("event") {
                self.bump();
                self.expr(true).and_then(|t| {
                    let n = self.ident("the name of the event")?;
                    events.push((t, n));
                    Ok(())
                })
            } else {
                Err(self.unexpected("`track` or `event`"))
            };
            if let Err(e) = r {
                self.errors.push(e);
                self.sync();
            }
        }
        Ok(TimelineDecl {
            name,
            args,
            tracks,
            events,
            span,
        })
    }

    fn track(&mut self) -> R<TrackDecl> {
        self.bump();
        let name = self.ident("the name of the track")?;
        self.expect("{")?;
        let mut keys = Vec::new();
        loop {
            self.skip_newlines();
            while self.eat(";") {
                self.skip_newlines();
            }
            if self.eat("}") {
                break;
            }
            let time = self.unary(true)?;
            self.expect(":")?;
            let value = self.expr(true)?;
            // `1 .easeOut`: the curve reads as a member of the value.
            let (value, curve) = match value.kind {
                ExprKind::Member { recv, name } if is_curve(&name) => (*recv, Some(name)),
                kind => (
                    Expr {
                        cache: Cache::default(),
                        kind,
                        span: value.span,
                    },
                    None,
                ),
            };
            keys.push(KeyDecl { time, value, curve });
            if !matches!(self.peek(), Tok::Punct(";") | Tok::Punct("}") | Tok::Newline) {
                return Err(self.unexpected("`;` or an end of line"));
            }
        }
        Ok(TrackDecl { name, keys })
    }

    fn class(&mut self) -> R<ClassDecl> {
        let span = self.span();
        self.bump();
        self.skip_newlines();
        if !self.is_ident("class") {
            return Err(self.unexpected("`class` after `@Observable`"));
        }
        self.bump();
        let name = self.ident("the name of the class")?;
        self.expect("{")?;
        let mut fields = Vec::new();
        let mut funcs = Vec::new();
        loop {
            self.skip_newlines();
            if self.eat("}") {
                break;
            }
            if self.at_eof() {
                return Err(Diagnostic::error(
                    span,
                    format!("`class {name}`: the closing `}}` is missing"),
                ));
            }
            if self.is_ident("func") {
                funcs.push(self.func()?);
                continue;
            }
            let at = self.span();
            if !self.is_ident("var") {
                return Err(self.unexpected("`var field = value` or `func name() { … }`"));
            }
            self.bump();
            let field = self.ident("the name of the field")?;
            let ty = if self.eat(":") {
                Some(self.type_name()?)
            } else {
                None
            };
            self.expect("=")?;
            let init = self.expr(false)?;
            fields.push(StateDecl {
                name: field,
                ty,
                init,
                span: at,
                storage: None,
            });
        }
        Ok(ClassDecl {
            name,
            fields,
            funcs,
            span,
        })
    }

    fn view(&mut self) -> R<ViewDecl> {
        let span = self.span();
        self.bump();
        let name = self.ident("the name of the view")?;
        self.expect("{")?;
        let mut states = Vec::new();
        let mut environments = Vec::new();
        let mut params = Vec::new();
        let mut slots = Vec::new();
        let mut events = Vec::new();
        let mut timelines = Vec::new();
        let mut clocks = Vec::new();
        let mut funcs = Vec::new();
        let mut body = Vec::new();
        loop {
            self.skip_newlines();
            if self.eat("}") {
                break;
            }
            if self.at_eof() {
                return Err(Diagnostic::error(
                    span,
                    format!("`view {name}`: the closing `}}` is missing"),
                ));
            }
            let r = match self.peek().clone() {
                Tok::Attr(a) if a == "State" => self.state().map(|s| states.push(s)),
                Tok::Attr(a) if a == "AppStorage" || a == "SceneStorage" => {
                    self.stored(a == "SceneStorage").map(|s| states.push(s))
                }
                Tok::Attr(a) if a == "Timeline" => self.state().map(|s| timelines.push(s)),
                Tok::Attr(a) if a == "Environment" => self.environment().map(|e| environments.push(e)),
                Tok::Attr(a) if a == "Param" => self.param().map(|p| params.push(p)),
                Tok::Attr(a) if a == "Slot" => {
                    self.bump();
                    self.ident("the name of the slot").map(|n| slots.push(n))
                }
                Tok::Attr(a) if a == "Clock" => {
                    self.bump();
                    self.is_ident("var").then(|| self.bump());
                    self.ident("the name of the clock").map(|n| clocks.push(n))
                }
                Tok::Attr(a) if a == "Event" => {
                    let at = self.span();
                    self.bump();
                    self.ident("the name of the event").and_then(|n| {
                        let ty = if self.eat("(") {
                            let t = self.type_name()?;
                            self.expect(")")?;
                            Some(t)
                        } else {
                            None
                        };
                        events.push(EventDecl {
                            name: n,
                            ty,
                            span: at,
                        });
                        Ok(())
                    })
                }
                Tok::Attr(a) => Err(Diagnostic::error(
                    self.span(),
                    format!(
                        "unknown `@{a}` (`@State`, `@AppStorage`, `@SceneStorage`, `@Param`, `@Slot`, `@Event`, `@Timeline`, `@Clock`, `@Environment`)"
                    ),
                )),
                Tok::Ident(n) if n == "func" && matches!(self.peek_at(1), Tok::Ident(_)) => {
                    self.func().map(|f| funcs.push(f))
                }
                _ => self.stmt().map(|s| body.push(s)),
            };
            if let Err(e) = r {
                self.errors.push(e);
                self.sync();
            }
        }
        Ok(ViewDecl {
            name,
            params,
            slots,
            events,
            states,
            environments,
            timelines,
            clocks,
            funcs,
            body,
            span,
        })
    }

    /// `@Environment(Document.self) var doc`, `@Environment(\.undoManager) var undo`.
    fn environment(&mut self) -> R<EnvironmentDecl> {
        let span = self.span();
        self.bump();
        self.expect("(")?;
        // `@Environment(\.undoManager) var undo`: a value of the environment, by its key.
        let ty = if self.eat("\\") {
            self.expect(".")?;
            format!("\\.{}", self.ident("the name of a value (`\\.undoManager`)")?)
        } else {
            let ty = self.ident("the name of a class")?;
            self.expect(".")?;
            if !self.is_ident("self") {
                return Err(self.unexpected("`.self` (`@Environment(Document.self)`)"));
            }
            self.bump();
            ty
        };
        self.expect(")")?;
        if !self.is_ident("var") {
            return Err(self.unexpected("`var`"));
        }
        self.bump();
        let name = self.ident("the name of the model")?;
        Ok(EnvironmentDecl { name, ty, span })
    }

    /// `@AppStorage("key") var name = default`, `@SceneStorage("key") var name = default`.
    fn stored(&mut self, scene: bool) -> R<StateDecl> {
        let span = self.span();
        self.bump();
        self.expect("(")?;
        let Tok::Str(pieces) = self.peek().clone() else {
            return Err(self.unexpected("the key, a text (`@AppStorage(\"fontSize\")`)"));
        };
        self.bump();
        let mut key = String::new();
        for p in pieces {
            match p {
                StrPiece::Text(t) => key.push_str(&t),
                StrPiece::Code(_, at) => {
                    return Err(Diagnostic::error(
                        at,
                        "the key of `@AppStorage` is a text without `\\(…)`",
                    ));
                }
            }
        }
        self.expect(")")?;
        // `state` reads `var name = …` after the attribute: put the attribute back in its place.
        let mut s = self.state_after_attr(span)?;
        s.storage = Some(StorageDecl { scene, key });
        Ok(s)
    }

    fn state(&mut self) -> R<StateDecl> {
        let span = self.span();
        self.bump();
        self.state_after_attr(span)
    }

    fn state_after_attr(&mut self, span: Span) -> R<StateDecl> {
        if !self.is_ident("var") {
            return Err(self.unexpected("`var`"));
        }
        self.bump();
        let name = self.ident("the name of the state")?;
        let ty = if self.eat(":") {
            Some(self.type_name()?)
        } else {
            None
        };
        self.expect("=")?;
        let init = self.expr(false)?;
        Ok(StateDecl {
            name,
            ty,
            init,
            span,
            storage: None,
        })
    }

    fn param(&mut self) -> R<ParamDecl> {
        let span = self.span();
        self.bump();
        if !self.is_ident("var") {
            return Err(self.unexpected("`var`"));
        }
        self.bump();
        let name = self.ident("the name of the parameter")?;
        let ty = if self.eat(":") {
            Some(self.type_name()?)
        } else {
            None
        };
        let default = if self.eat("=") {
            Some(self.expr(false)?)
        } else {
            None
        };
        Ok(ParamDecl {
            name,
            ty,
            default,
            span,
        })
    }

    fn type_name(&mut self) -> R<TypeName> {
        let mut ty = if self.eat("[") {
            let inner = Box::new(self.type_name()?);
            let ty = if self.eat(":") {
                TypeName::Dict(inner, Box::new(self.type_name()?))
            } else {
                TypeName::Array(inner)
            };
            self.expect("]")?;
            ty
        } else {
            TypeName::Named(self.ident("a type")?)
        };
        while self.eat("?") {
            ty = TypeName::Optional(Box::new(ty));
        }
        Ok(ty)
    }

    fn theme(&mut self) -> R<ThemeDecl> {
        let span = self.span();
        self.bump();
        let name = self.ident("the name of the theme")?;
        let parent = if self.eat(":") {
            Some(self.ident("the parent theme")?)
        } else {
            None
        };
        self.expect("{")?;
        let mut entries = Vec::new();
        loop {
            self.skip_newlines();
            if self.eat("}") {
                break;
            }
            if self.at_eof() {
                return Err(Diagnostic::error(
                    span,
                    format!("`theme {name}`: the closing `}}` is missing"),
                ));
            }
            match self.theme_entry() {
                Ok(e) => entries.push(e),
                Err(e) => {
                    self.errors.push(e);
                    self.sync();
                }
            }
        }
        Ok(ThemeDecl {
            name,
            parent,
            entries,
            span,
        })
    }

    fn theme_entry(&mut self) -> R<ThemeEntry> {
        let span = self.span();
        let mut token = self.ident("a token")?;
        while self.eat(".") {
            token.push('.');
            token.push_str(&self.ident("a name")?);
        }
        self.expect(":")?;
        let value = self.expr(false)?;
        // `clair / sombre`.
        let (light, dark) = match value.kind {
            ExprKind::Binary {
                op: BinaryOp::Div,
                lhs,
                rhs,
            } if !matches!(lhs.kind, ExprKind::Int(_) | ExprKind::Float(_)) => (*lhs, Some(*rhs)),
            kind => (
                Expr {
                    cache: Cache::default(),
                    kind,
                    span: value.span,
                },
                None,
            ),
        };
        Ok(ThemeEntry {
            token,
            light,
            dark,
            span,
        })
    }

    fn block(&mut self) -> R<Vec<Stmt>> {
        self.expect("{")?;
        self.block_rest()
    }

    /// After `{`: the statements up to `}`.
    fn block_rest(&mut self) -> R<Vec<Stmt>> {
        let start = self.span();
        let mut out = Vec::new();
        loop {
            self.skip_newlines();
            if self.eat("}") {
                return Ok(out);
            }
            if self.at_eof() {
                return Err(Diagnostic::error(start, "`}` de fin manquante"));
            }
            match self.stmt() {
                Ok(s) => out.push(s),
                Err(e) => {
                    self.errors.push(e);
                    self.sync();
                }
            }
        }
    }

    fn stmt(&mut self) -> R<Stmt> {
        let span = self.span();
        if self.is_ident("if") {
            return self.if_stmt();
        }
        if self.is_ident("emit") {
            self.bump();
            let name = self.ident("the name of the event")?;
            let value = if self.eat("(") {
                let v = if self.is(")") {
                    None
                } else {
                    Some(self.expr(false)?)
                };
                self.expect(")")?;
                v
            } else {
                None
            };
            return Ok(Stmt::Emit { name, value, span });
        }
        if self.is_ident("let") {
            self.bump();
            let name = self.ident("a name")?;
            self.expect("=")?;
            let value = self.expr(false)?;
            return Ok(Stmt::Let {
                name: name.into(),
                value,
                span,
            });
        }
        if self.keyword("var") {
            self.bump();
            let name = self.ident("a name")?;
            let ty = if self.eat(":") {
                Some(self.type_name()?)
            } else {
                None
            };
            self.expect("=")?;
            let value = self.expr(false)?;
            return Ok(Stmt::Var {
                name: name.into(),
                ty,
                value,
                span,
            });
        }
        if self.keyword("for") {
            return self.for_stmt();
        }
        if self.keyword("while") {
            self.bump();
            let cond = self.expr(true)?;
            let body = self.loop_block()?;
            return Ok(Stmt::While { cond, body, span });
        }
        if self.keyword("switch") {
            return self.switch_stmt();
        }
        if self.keyword("break") {
            self.bump();
            if !self.in_loop && !self.in_switch {
                return Err(Diagnostic::error(
                    span,
                    "`break` only goes in a loop or a `switch`",
                ));
            }
            return Ok(Stmt::Break { span });
        }
        if self.keyword("continue") {
            self.bump();
            if !self.in_loop {
                return Err(Diagnostic::error(span, "`continue` only goes in a loop"));
            }
            return Ok(Stmt::Continue { span });
        }
        if self.keyword("return") {
            self.bump();
            let value = if self.at_stmt_end() {
                None
            } else {
                Some(self.expr(false)?)
            };
            return Ok(Stmt::Return { value, span });
        }
        let e = self.expr(false)?;
        let op = match self.peek() {
            Tok::Punct("=") => Some(AssignOp::Set),
            Tok::Punct("+=") => Some(AssignOp::Add),
            Tok::Punct("-=") => Some(AssignOp::Sub),
            Tok::Punct("*=") => Some(AssignOp::Mul),
            Tok::Punct("/=") => Some(AssignOp::Div),
            _ => None,
        };
        let stmt = match op {
            Some(op) => {
                self.bump();
                let value = self.expr(false)?;
                Stmt::Assign {
                    target: e,
                    op,
                    value,
                    span,
                }
            }
            None => Stmt::Expr(e),
        };
        if !self.at_stmt_end() {
            return Err(self.unexpected("an end of line"));
        }
        Ok(stmt)
    }

    fn at_stmt_end(&self) -> bool {
        matches!(
            self.peek(),
            Tok::Newline | Tok::Eof | Tok::Punct("}") | Tok::Punct(";")
        )
    }

    /// The word `name` at the start of a statement, unless a variable has that name (`switch = true`,
    /// `switch.toggle()`).
    fn keyword(&self, name: &str) -> bool {
        self.is_ident(name)
            && !matches!(self.peek_at(1), Tok::Punct("=" | "+=" | "-=" | "*=" | "/="))
            && !(matches!(self.peek_at(1), Tok::Punct("."))
                && matches!(self.peek_at(2), Tok::Ident(_))
                && matches!(self.peek_at(3), Tok::Punct("(" | "." | "=")))
    }

    /// A block that loops around do not reach: the body of a function or of a closure.
    fn fresh_block(&mut self) -> R<Vec<Stmt>> {
        self.expect("{")?;
        self.fresh_rest()
    }

    fn fresh_rest(&mut self) -> R<Vec<Stmt>> {
        let around = (self.in_loop, self.in_switch);
        (self.in_loop, self.in_switch) = (false, false);
        let body = self.block_rest();
        (self.in_loop, self.in_switch) = around;
        body
    }

    fn loop_block(&mut self) -> R<Vec<Stmt>> {
        let around = std::mem::replace(&mut self.in_loop, true);
        let body = self.block();
        self.in_loop = around;
        body
    }

    fn for_stmt(&mut self) -> R<Stmt> {
        let span = self.span();
        self.bump();
        let mut names: Vec<std::rc::Rc<str>> = Vec::new();
        if self.eat("(") {
            names.push(self.ident("a name")?.into());
            self.expect(",")?;
            names.push(self.ident("a name")?.into());
            self.expect(")")?;
        } else {
            names.push(self.ident("a name")?.into());
        }
        if !self.is_ident("in") {
            return Err(self.unexpected("`in` (`for x in list { … }`)"));
        }
        self.bump();
        let seq = self.expr(true)?;
        let body = self.loop_block()?;
        Ok(Stmt::For {
            names,
            seq,
            body,
            span,
        })
    }

    fn switch_stmt(&mut self) -> R<Stmt> {
        let span = self.span();
        self.bump();
        let value = self.expr(true)?;
        self.expect("{")?;
        let mut cases = Vec::new();
        let mut default = None;
        loop {
            self.skip_newlines();
            if self.eat("}") {
                break;
            }
            if self.is_ident("case") {
                if default.is_some() {
                    return Err(Diagnostic::error(
                        self.span(),
                        "`default` comes after every `case`",
                    ));
                }
                self.bump();
                let mut patterns = Vec::new();
                loop {
                    self.skip_newlines();
                    patterns.push(self.binary(0, true)?);
                    if !self.eat(",") {
                        break;
                    }
                }
                self.expect(":")?;
                let body = self.case_body()?;
                cases.push(Case { patterns, body });
            } else if self.is_ident("default") && default.is_none() {
                self.bump();
                self.expect(":")?;
                default = Some(self.case_body()?);
            } else {
                return Err(self.unexpected("`case value:`, `default:` or `}`"));
            }
        }
        Ok(Stmt::Switch {
            value,
            cases,
            default,
            span,
        })
    }

    /// The statements of a `case`, up to the next one or the end of the `switch`.
    fn case_body(&mut self) -> R<Vec<Stmt>> {
        let around = std::mem::replace(&mut self.in_switch, true);
        let mut body = Vec::new();
        loop {
            self.skip_newlines();
            let next = self.is_ident("case")
                || (self.is_ident("default") && matches!(self.peek_at(1), Tok::Punct(":")));
            if next || self.is("}") || self.at_eof() {
                break;
            }
            match self.stmt() {
                Ok(s) => body.push(s),
                Err(e) => {
                    self.errors.push(e);
                    self.sync();
                }
            }
        }
        self.in_switch = around;
        Ok(body)
    }

    fn if_stmt(&mut self) -> R<Stmt> {
        let span = self.span();
        self.bump();
        let cond = self.expr(true)?;
        let then = self.block()?;
        // `else` may be on the next line.
        let save = self.i;
        self.skip_newlines();
        let els = if self.is_ident("else") {
            self.bump();
            if self.is_ident("if") {
                Some(vec![self.if_stmt()?])
            } else {
                Some(self.block()?)
            }
        } else {
            self.i = save;
            None
        };
        Ok(Stmt::If {
            cond,
            then,
            els,
            span,
        })
    }

    /// `no_trailing`: in a condition (`if x { … }`), `{` opens the block, not a closure.
    fn expr(&mut self, no_trailing: bool) -> R<Expr> {
        let cond = self.binary(0, no_trailing)?;
        if self.is("?") {
            let span = cond.span;
            self.bump();
            let then = self.expr(no_trailing)?;
            self.expect(":")?;
            let els = self.expr(no_trailing)?;
            return Ok(Expr {
                cache: Cache::default(),
                kind: ExprKind::Ternary {
                    cond: Box::new(cond),
                    then: Box::new(then),
                    els: Box::new(els),
                },
                span,
            });
        }
        Ok(cond)
    }

    fn binary_op(&self) -> Option<(BinaryOp, u8)> {
        let op = match self.peek() {
            Tok::Punct("+") => BinaryOp::Add,
            Tok::Punct("-") => BinaryOp::Sub,
            Tok::Punct("*") => BinaryOp::Mul,
            Tok::Punct("/") => BinaryOp::Div,
            Tok::Punct("%") => BinaryOp::Rem,
            Tok::Punct("==") => BinaryOp::Eq,
            Tok::Punct("!=") => BinaryOp::Ne,
            Tok::Punct("<") => BinaryOp::Lt,
            Tok::Punct("<=") => BinaryOp::Le,
            Tok::Punct(">") => BinaryOp::Gt,
            Tok::Punct(">=") => BinaryOp::Ge,
            Tok::Punct("&&") => BinaryOp::And,
            Tok::Punct("||") => BinaryOp::Or,
            Tok::Punct("??") => BinaryOp::Coalesce,
            _ => return None,
        };
        Some((op, op.precedence()))
    }

    fn binary(&mut self, min: u8, nt: bool) -> R<Expr> {
        let mut lhs = self.range(nt)?;
        while let Some((op, prec)) = self.binary_op() {
            if prec < min {
                break;
            }
            self.bump();
            let rhs = self.binary(prec + 1, nt)?;
            let span = lhs.span;
            lhs = Expr {
                cache: Cache::default(),
                kind: ExprKind::Binary {
                    op,
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                },
                span,
            };
        }
        Ok(lhs)
    }

    /// `a..<b`, `a...b`: between comparisons and additions.
    fn range(&mut self, nt: bool) -> R<Expr> {
        let lo = self.additive(nt)?;
        let inclusive = match self.peek() {
            Tok::Punct("..<") => false,
            Tok::Punct("...") => true,
            _ => return Ok(lo),
        };
        self.bump();
        let hi = self.additive(nt)?;
        let span = lo.span;
        Ok(Expr {
            cache: Cache::default(),
            kind: ExprKind::Range {
                lo: Box::new(lo),
                hi: Box::new(hi),
                inclusive,
            },
            span,
        })
    }

    fn additive(&mut self, nt: bool) -> R<Expr> {
        let mut lhs = self.unary(nt)?;
        while let Some((op, prec)) = self.binary_op() {
            if prec < 5 {
                break;
            }
            self.bump();
            let rhs = self.unary(nt)?;
            // Multiplications first.
            let rhs = if prec == 5 { self.mul_tail(rhs, nt)? } else { rhs };
            lhs = bin(op, lhs, rhs);
        }
        Ok(lhs)
    }

    fn mul_tail(&mut self, mut lhs: Expr, nt: bool) -> R<Expr> {
        while let Some((op, 6)) = self.binary_op() {
            self.bump();
            let rhs = self.unary(nt)?;
            lhs = bin(op, lhs, rhs);
        }
        Ok(lhs)
    }

    fn unary(&mut self, nt: bool) -> R<Expr> {
        let span = self.span();
        let op = match self.peek() {
            Tok::Punct("-") => UnaryOp::Neg,
            Tok::Punct("!") => UnaryOp::Not,
            _ => return self.postfix(nt),
        };
        self.bump();
        let expr = self.unary(nt)?;
        // `-3` stays a literal.
        if op == UnaryOp::Neg {
            match expr.kind {
                ExprKind::Int(v) => {
                    return Ok(Expr {
                        cache: Cache::default(),
                        kind: ExprKind::Int(-v),
                        span,
                    });
                }
                ExprKind::Float(v) => {
                    return Ok(Expr {
                        cache: Cache::default(),
                        kind: ExprKind::Float(-v),
                        span,
                    });
                }
                _ => {}
            }
        }
        Ok(Expr {
            cache: Cache::default(),
            kind: ExprKind::Unary {
                op,
                expr: Box::new(expr),
            },
            span,
        })
    }

    fn postfix(&mut self, nt: bool) -> R<Expr> {
        let mut e = self.primary(nt)?;
        loop {
            if self.is("(") {
                self.bump();
                let args = self.args()?;
                let trailing = if !nt && self.is("{") {
                    Some(self.trailing()?)
                } else {
                    None
                };
                let span = e.span;
                e = Expr {
                    cache: Cache::default(),
                    kind: ExprKind::Call {
                        callee: Box::new(e),
                        args,
                        trailing,
                    },
                    span,
                };
                continue;
            }
            if self.is("[") {
                self.bump();
                let index = self.expr(false)?;
                self.expect("]")?;
                let span = e.span;
                e = Expr {
                    cache: Cache::default(),
                    kind: ExprKind::Index {
                        recv: Box::new(e),
                        index: Box::new(index),
                    },
                    span,
                };
                continue;
            }
            // `.name`, also at the start of the next line (modifiers).
            let mut k = 0;
            while matches!(self.peek_at(k), Tok::Newline) {
                k += 1;
            }
            if matches!(self.peek_at(k), Tok::Punct(".")) && matches!(self.peek_at(k + 1), Tok::Ident(_)) {
                for _ in 0..=k {
                    self.bump();
                }
                let span = self.span();
                let name = self.ident("a name")?;
                e = Expr {
                    cache: Cache::default(),
                    kind: ExprKind::Member {
                        recv: Box::new(e),
                        name,
                    },
                    span,
                };
                // `.onTapGesture { … }`: a call without arguments, with a closure.
                if !nt && self.is("{") {
                    let trailing = Some(self.trailing()?);
                    e = Expr {
                        cache: Cache::default(),
                        kind: ExprKind::Call {
                            callee: Box::new(e),
                            args: Vec::new(),
                            trailing,
                        },
                        span,
                    };
                }
                continue;
            }
            return Ok(e);
        }
    }

    fn args(&mut self) -> R<Vec<Arg>> {
        let mut args = Vec::new();
        loop {
            if self.eat(")") {
                return Ok(args);
            }
            let label = match (self.peek().clone(), self.peek_at(1)) {
                (Tok::Ident(n), Tok::Punct(":")) => {
                    self.bump();
                    self.bump();
                    Some(n)
                }
                _ => None,
            };
            let value = self.expr(false)?;
            args.push(Arg { label, value });
            if !self.eat(",") {
                self.expect(")")?;
                return Ok(args);
            }
        }
    }

    /// The closure after a call, and its `label: { … }`.
    fn trailing(&mut self) -> R<Closure> {
        let mut c = self.closure()?;
        if matches!(self.peek(), Tok::Ident(n) if n == "label")
            && matches!(self.peek_at(1), Tok::Punct(":"))
            && matches!(self.peek_at(2), Tok::Punct("{"))
        {
            self.bump();
            self.bump();
            self.bump();
            c.label = Some(Rc::new(self.block_rest()?));
        }
        Ok(c)
    }

    fn closure(&mut self) -> R<Closure> {
        self.expect("{")?;
        // `{ a, b in … }`.
        let mut params = Vec::new();
        let mut k = 0;
        loop {
            match (self.peek_at(k), self.peek_at(k + 1)) {
                (Tok::Ident(_), Tok::Punct(",")) => k += 2,
                (Tok::Ident(_), Tok::Ident(n)) if n == "in" => {
                    for _ in 0..=k / 2 {
                        if let Tok::Ident(n) = self.bump().tok {
                            params.push(n.into());
                        }
                        self.eat(",");
                    }
                    self.bump();
                    break;
                }
                _ => break,
            }
        }
        let body = self.fresh_rest()?;
        Ok(Closure {
            params: params.into(),
            body: Rc::new(body),
            label: None,
        })
    }

    fn primary(&mut self, nt: bool) -> R<Expr> {
        let span = self.span();
        let kind = match self.peek().clone() {
            Tok::Int(v) => {
                self.bump();
                ExprKind::Int(v)
            }
            Tok::Float(v) => {
                self.bump();
                ExprKind::Float(v)
            }
            Tok::Color(v, alpha) => {
                self.bump();
                let c = if alpha {
                    let a = (v & 0xFF) as f32 / 255.0;
                    let rgb = Color::hex(v >> 8);
                    Color::rgba(rgb.r, rgb.g, rgb.b, a)
                } else {
                    Color::hex(v)
                };
                ExprKind::Color(c)
            }
            Tok::Str(pieces) => {
                self.bump();
                let mut parts = Vec::new();
                for p in pieces {
                    match p {
                        StrPiece::Text(t) => parts.push(StrPart::Text(t)),
                        StrPiece::Code(code, at) => parts.push(StrPart::Expr(parse_expr_at(&code, at)?)),
                    }
                }
                ExprKind::Str(parts)
            }
            Tok::Binding(n) => {
                self.bump();
                ExprKind::Binding(n)
            }
            Tok::Ident(n) => {
                self.bump();
                match n.as_str() {
                    "true" => ExprKind::Bool(true),
                    "false" => ExprKind::Bool(false),
                    "nil" => ExprKind::Nil,
                    _ => {
                        let e = Expr {
                            cache: Cache::default(),
                            kind: ExprKind::Ident(n),
                            span,
                        };
                        // `VStack { … }`: a closure without parentheses.
                        if !nt && self.is("{") {
                            let trailing = Some(self.trailing()?);
                            return Ok(Expr {
                                cache: Cache::default(),
                                kind: ExprKind::Call {
                                    callee: Box::new(e),
                                    args: Vec::new(),
                                    trailing,
                                },
                                span,
                            });
                        }
                        return Ok(e);
                    }
                }
            }
            Tok::Punct(".") => {
                self.bump();
                ExprKind::Symbol(self.ident("a name after `.`")?)
            }
            // `{ x: 1, y: 2 }`: a record, on one or several lines.
            Tok::Punct("{") if self.record_ahead() => {
                self.bump();
                let mut fields = Vec::new();
                loop {
                    self.skip_newlines();
                    if self.eat("}") {
                        break;
                    }
                    let n = self.ident("a field")?;
                    self.expect(":")?;
                    fields.push((n, self.expr(false)?));
                    self.skip_newlines();
                    if !self.eat(",") {
                        self.skip_newlines();
                        self.expect("}")?;
                        break;
                    }
                }
                ExprKind::Record(fields)
            }
            Tok::Punct("(") => {
                self.bump();
                let e = self.expr(false)?;
                self.expect(")")?;
                return Ok(e);
            }
            Tok::Punct("[") => {
                self.bump();
                if self.eat(":") {
                    self.expect("]")?;
                    return Ok(Expr {
                        kind: ExprKind::Dict(Vec::new()),
                        span,
                        cache: Cache::default(),
                    });
                }
                let mut items = Vec::new();
                let mut pairs = Vec::new();
                loop {
                    if self.eat("]") {
                        break;
                    }
                    let item = self.expr(false)?;
                    // `["Paris": 18]`: a dictionary, known from its first key.
                    if items.is_empty() && self.eat(":") {
                        pairs.push((item, self.expr(false)?));
                    } else if pairs.is_empty() {
                        items.push(item);
                    } else {
                        return Err(self.unexpected("`:` and the value of this key"));
                    }
                    if !self.eat(",") {
                        self.expect("]")?;
                        break;
                    }
                }
                if pairs.is_empty() {
                    ExprKind::Array(items)
                } else {
                    ExprKind::Dict(pairs)
                }
            }
            _ => return Err(self.unexpected("an expression")),
        };
        Ok(Expr {
            kind,
            span,
            cache: Cache::default(),
        })
    }
}

/// The words that start a declaration (to resume after an error).
const TOP: &[&str] = &[
    "view", "window", "theme", "func", "timeline", "import", "use", "class",
];

pub(crate) fn is_curve(name: &str) -> bool {
    matches!(
        name,
        "linear" | "easeIn" | "easeOut" | "easeInOut" | "circEaseIn" | "circEaseOut" | "circEaseInOut"
    )
}

fn bin(op: BinaryOp, lhs: Expr, rhs: Expr) -> Expr {
    let span = lhs.span;
    Expr {
        cache: Cache::default(),
        kind: ExprKind::Binary {
            op,
            lhs: Box::new(lhs),
            rhs: Box::new(rhs),
        },
        span,
    }
}
