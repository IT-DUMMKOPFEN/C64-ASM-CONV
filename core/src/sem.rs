//! Symbol resolution, constant evaluation and the names used in the target.

use crate::ast::*;
use crate::ops;
use crate::parse::{Loader, Project};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SK {
    Label,
    Const,
    Var,
    LoopVar,
    Param,
    Macro,
    Func,
    Scope,
    Define,
}

#[derive(Clone, Debug)]
pub struct AnonInfo {
    pub name: String,
    pub plus: bool,
    pub minus: bool,
    pub zone: usize,
    /// printed as a normal label
    pub named: bool,
    pub level: usize,
}

/// How 64tass reaches a label inside a macro: the label of the call.
#[derive(Clone, Debug)]
pub enum Via {
    Sym(Id),
    New(String),
}

#[derive(Clone, Debug, Default)]
pub struct Sid {
    pub file: String,
    pub skip: i64,
    pub size: i64,
    pub koala: bool,
}

#[derive(Clone, Debug)]
pub struct Sym {
    pub name: String,
    pub kind: SK,
    pub order: usize,
    pub body: usize,
    pub def_bodies: Vec<usize>,
    pub expr: Option<Expr>,
    pub defs: usize,
    pub refs: Vec<(usize, usize)>,
    pub out: String,
    pub export: bool,
    pub predeclare: bool,
    pub zp: bool,
    /// last fixed address in front of the label
    pub base: f64,
    pub region: String,
    pub anon: Option<AnonInfo>,
    /// body that holds the names inside this label
    pub inner: Option<usize>,
    pub media: Option<Sid>,
    /// constants made from `music.init` and the like
    pub members: Vec<Id>,
    /// 64tass: label of the macro call that creates this name
    pub via: Option<Via>,
    /// conditions around the definition: (condition, must be true)
    pub conds: Vec<(Expr, bool)>,
    /// the target has the same constant built in
    pub builtin: bool,
    pub file: usize,
    pub line: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BK {
    Root,
    Macro,
    Func,
    Loop,
    If,
    /// Kick `#if`: no scope of its own
    PreIf,
    Zone,
    Block,
    /// can be opened several times, so it is no block in 64tass
    Space,
    Pseudo,
    Plain,
}

#[derive(Clone, Debug)]
pub struct BodyInfo {
    pub parent: usize,
    pub kind: BK,
    pub scoped: bool,
    pub names: HashMap<String, Id>,
    pub label: Option<Id>,
    /// contains labels (loops become `.bfor` / get a zone)
    pub labels: bool,
    /// a macro whose names are used from outside
    pub open_macro: bool,
    pub uses_param: bool,
}

pub struct Sem<'a> {
    pub src: Dialect,
    pub dst: Dialect,
    pub files: Vec<SourceFile>,
    pub load: Loader<'a>,
    pub syms: Vec<Sym>,
    pub bodies: Vec<BodyInfo>,
    pub messages: Vec<Message>,
    pub samples: HashMap<Id, Vec<f64>>,
    pub pseudo: HashSet<Id>,
    /// macros that get an operand with a comma, like `tab,x`
    pub comma_args: HashSet<Id>,
    /// ACME macros that give a value back (`~name`)
    pub byref: HashSet<Id>,
    pub atomic: HashMap<Id, bool>,
    pub unknown: HashSet<String>,
    /// names tested with ifdef that are never defined
    pub undefined_flags: Vec<String>,
    pub illegal: bool,
    pub has_cpu: bool,
    /// macro calls: (macro, arguments, file, line)
    calls: Vec<(Id, Vec<Expr>, usize, usize, Option<Id>)>,
    /// macro body -> position and body of its calls
    call_pos: HashMap<usize, Vec<(usize, usize)>>,
    /// constants ACME treats as 16 bit because they are used before they are defined
    late: HashSet<Id>,
    /// labels put in front of macro calls
    pub call_names: HashMap<(usize, usize), String>,
    conds: Vec<(Expr, bool)>,
    call_labels: Vec<(Id, String)>,
    /// all conditions: branches and else branch
    ifs: Vec<(Vec<(Cond, usize)>, Option<usize>)>,
    /// functions: parameters, result, longer body
    pub funcs: HashMap<Id, (Vec<Id>, Expr, Vec<Stmt>)>,
    pass: u8,
    order: usize,
    body: usize,
    zone: usize,
    zone_cnt: usize,
    zone_name: String,
    zones: Vec<HashMap<String, Id>>,
    cheap: usize,
    cheap_cnt: usize,
    cheaps: Vec<HashMap<String, Id>>,
    region: String,
    zp_area: bool,
    org: f64,
    anon_cursor: usize,
    anons: Vec<Id>,
    visited: HashSet<usize>,
    cur: (usize, usize),
}

fn lower_builtin(n: &str) -> Option<i64> {
    Some(match n {
        "BLACK" => 0,
        "WHITE" => 1,
        "RED" => 2,
        "CYAN" => 3,
        "PURPLE" => 4,
        "GREEN" => 5,
        "BLUE" => 6,
        "YELLOW" => 7,
        "ORANGE" => 8,
        "BROWN" => 9,
        "LIGHT_RED" => 10,
        "DARK_GRAY" | "DARK_GREY" => 11,
        "GRAY" | "GREY" => 12,
        "LIGHT_GREEN" => 13,
        "LIGHT_BLUE" => 14,
        "LIGHT_GRAY" | "LIGHT_GREY" => 15,
        _ => return None,
    })
}
pub fn kick_color(n: &str) -> Option<i64> {
    lower_builtin(n)
}

/// Kick keeps functions, macros and values apart, only these are taken.
const KICK_WORDS: &[&str] = &["true", "false", "null", "var"];
const TASS_WORDS: &[&str] = &[
    "a", "x", "y", "s", "p", "d", "b", "k", "z", "r", "abs", "acos", "address", "all", "any",
    "asin", "atan", "atan2", "bits", "bool", "bytes", "cbrt", "ceil", "code", "cos", "cosh", "deg",
    "dict", "exp", "false", "float", "floor", "format", "frac", "gap", "hypot", "int", "len",
    "list", "log", "log10", "pi", "pow", "rad", "random", "range", "register", "repr", "round",
    "sign", "sin", "sinh", "size", "sort", "sqrt", "str", "symbol", "tan", "tanh", "true", "trunc",
    "tuple", "type", "in",
];
const ACME_WORDS: &[&str] = &[
    "xor",
    "eor",
    "mod",
    "div",
    "and",
    "or",
    "not",
    "asl",
    "lsl",
    "asr",
    "lsr",
    "int",
    "float",
    "sin",
    "cos",
    "tan",
    "arcsin",
    "arccos",
    "arctan",
    "addr",
    "address",
    "len",
    "is_number",
    "is_list",
    "is_string",
    "pi",
];

pub fn reserved(d: Dialect, n: &str) -> bool {
    let l = n.to_ascii_lowercase();
    // in Kick a label may be called like an instruction
    if d != Dialect::Kick && ops::canon(d, &l, true).is_some() {
        return true;
    }
    match d {
        Dialect::Kick => KICK_WORDS.contains(&n),
        Dialect::Tass => TASS_WORDS.contains(&n),
        Dialect::Acme => ACME_WORDS.contains(&l.as_str()),
    }
}

fn sanitize(d: Dialect, n: &str) -> String {
    let local = n.starts_with(['.', '@']);
    let n = n.trim_start_matches(['.', '@', '\\', '!']);
    let mut o = String::new();
    for c in n.chars() {
        if c.is_ascii_alphanumeric() || c == '_' {
            o.push(c);
        } else if d == Dialect::Kick {
            o.push_str(match c {
                'ä' => "ae",
                'ö' => "oe",
                'ü' => "ue",
                'Ä' => "Ae",
                'Ö' => "Oe",
                'Ü' => "Ue",
                'ß' => "ss",
                _ => "_",
            });
        } else if c.is_alphabetic() {
            o.push(c);
        } else {
            o.push('_');
        }
    }
    // a leading underscore marks local labels in 64tass
    if local {
        o = o.trim_start_matches('_').to_string();
    } else if d == Dialect::Tass {
        let t = o.trim_start_matches('_');
        if t.len() != o.len() {
            o = format!("u_{}", t);
        }
    }
    if o.is_empty() || o.starts_with(|c: char| c.is_ascii_digit()) {
        o = format!("l{}", o);
    }
    o
}

pub fn is_float_call(f: &str) -> bool {
    matches!(
        f,
        "sin"
            | "cos"
            | "tan"
            | "asin"
            | "acos"
            | "atan"
            | "arcsin"
            | "arccos"
            | "arctan"
            | "sqrt"
            | "float"
            | "rad"
            | "deg"
            | "toRadians"
            | "toDegrees"
            | "random"
            | "log"
            | "log10"
            | "exp"
            | "pow"
            | "sinh"
            | "cosh"
            | "tanh"
    )
}

impl<'a> Sem<'a> {
    pub fn new(p: Project<'a>, dst: Dialect) -> Sem<'a> {
        Sem {
            src: p.d,
            dst,
            files: p.files,
            load: p.load,
            syms: vec![],
            bodies: vec![BodyInfo {
                parent: 0,
                kind: BK::Root,
                scoped: true,
                names: HashMap::new(),
                label: None,
                labels: false,
                open_macro: false,
                uses_param: false,
            }],
            messages: p.messages,
            samples: HashMap::new(),
            pseudo: HashSet::new(),
            comma_args: HashSet::new(),
            byref: HashSet::new(),
            atomic: HashMap::new(),
            unknown: HashSet::new(),
            undefined_flags: vec![],
            illegal: false,
            has_cpu: false,
            calls: vec![],
            call_pos: HashMap::new(),
            late: HashSet::new(),
            call_names: HashMap::new(),
            conds: vec![],
            call_labels: vec![],
            ifs: vec![],
            funcs: HashMap::new(),
            pass: 0,
            order: 0,
            body: 0,
            zone: 0,
            zone_cnt: 0,
            zone_name: String::new(),
            zones: vec![HashMap::new()],
            cheap: 0,
            cheap_cnt: 0,
            cheaps: vec![HashMap::new()],
            region: String::new(),
            zp_area: false,
            org: 0.0,
            anon_cursor: 0,
            anons: vec![],
            visited: HashSet::new(),
            cur: (0, 0),
        }
    }

    pub fn msg(&mut self, level: Level, de: &str, en: &str) {
        let (file, line) = self.cur;
        self.messages.push(Message {
            level,
            file,
            line,
            de: de.into(),
            en: en.into(),
        });
    }

    pub fn run(&mut self) {
        self.start(1);
        // "name #macro": the labels of the macro are name.label
        for (l, m) in std::mem::take(&mut self.call_labels) {
            let inner = self.bodies[0]
                .names
                .get(&if self.src == Dialect::Kick {
                    format!("\u{3}{}", m)
                } else {
                    m.clone()
                })
                .and_then(|i| self.syms[*i].inner);
            if self.syms[l].inner.is_none() {
                self.syms[l].inner = inner;
            }
        }
        self.start(2);
        self.late = (0..self.syms.len())
            .filter(|&i| {
                let s = &self.syms[i];
                s.kind == SK::Const && s.refs.iter().any(|r| self.when(r.0, r.1, 0) < s.order)
            })
            .collect();
        self.assign_names();
        self.start(3);
    }

    fn start(&mut self, pass: u8) {
        self.pass = pass;
        self.order = 0;
        self.body = 0;
        self.zone = 0;
        self.zone_cnt = 0;
        self.zone_name.clear();
        self.cheap = 0;
        self.cheap_cnt = 0;
        self.region.clear();
        self.zp_area = false;
        self.anon_cursor = 0;
        self.visited.clear();
        if self.files.is_empty() {
            return;
        }
        self.file(0);
    }

    fn file(&mut self, i: usize) {
        if !self.visited.insert(i) {
            return;
        }
        let mut s = std::mem::take(&mut self.files[i].stmts);
        self.stmts(&mut s);
        self.files[i].stmts = s;
    }

    fn stmts(&mut self, v: &mut [Stmt]) {
        for s in v {
            self.stmt(s);
        }
    }

    // ---- scopes ---------------------------------------------------------

    fn new_zone(&mut self) -> usize {
        self.zone_cnt += 1;
        if self.zones.len() <= self.zone_cnt {
            self.zones.push(HashMap::new());
        }
        self.zone_cnt
    }
    fn new_cheap(&mut self) {
        self.cheap_cnt += 1;
        if self.cheaps.len() <= self.cheap_cnt {
            self.cheaps.push(HashMap::new());
        }
        self.cheap = self.cheap_cnt;
    }

    fn enter(&mut self, sid: &mut usize, kind: BK, scoped: bool) -> usize {
        let parent = self.body;
        if self.pass == 1 {
            self.bodies.push(BodyInfo {
                parent,
                kind,
                scoped,
                names: HashMap::new(),
                label: None,
                labels: false,
                open_macro: false,
                uses_param: false,
            });
            *sid = self.bodies.len() - 1;
        }
        self.body = *sid;
        parent
    }

    fn walk_body(&mut self, b: &mut Body, kind: BK, scoped: bool) {
        let parent = self.enter(&mut b.sid, kind, scoped);
        self.stmts(&mut b.stmts);
        self.body = parent;
    }

    /// Nearest body that holds names, starting at `b`.
    fn holder(&self, mut b: usize) -> usize {
        while !self.bodies[b].scoped {
            b = self.bodies[b].parent;
        }
        b
    }

    pub fn inside(&self, mut b: usize, outer: usize) -> bool {
        loop {
            if b == outer {
                return true;
            }
            if b == 0 {
                return false;
            }
            b = self.bodies[b].parent;
        }
    }

    pub fn in_kind(&self, mut b: usize, k: BK) -> Option<usize> {
        loop {
            if self.bodies[b].kind == k {
                return Some(b);
            }
            if b == 0 {
                return None;
            }
            b = self.bodies[b].parent;
        }
    }

    fn table_get(t: &HashMap<String, Id>, n: &str, ci: bool) -> Option<Id> {
        if let Some(i) = t.get(n) {
            return Some(*i);
        }
        if ci {
            return t.get(&format!("\u{1}{}", n.to_lowercase())).copied();
        }
        None
    }

    fn lookup(&self, name: &str) -> Option<Id> {
        let ci = self.src == Dialect::Tass;
        match self.src {
            Dialect::Acme if name.starts_with('.') => {
                return self
                    .macro_param(name)
                    .or_else(|| self.zones[self.zone].get(name).copied())
            }
            Dialect::Acme if name.starts_with('@') => {
                return self.cheaps[self.cheap].get(name).copied()
            }
            Dialect::Tass if name.starts_with('_') => {
                return Self::table_get(&self.cheaps[self.cheap], name, true)
            }
            Dialect::Kick if name.starts_with('@') => {
                return self.bodies[0].names.get(&name[1..]).copied()
            }
            _ => {}
        }
        let mut b = self.body;
        loop {
            if self.bodies[b].scoped {
                if let Some(i) = Self::table_get(&self.bodies[b].names, name, ci) {
                    return Some(i);
                }
            }
            if b == 0 {
                return None;
            }
            b = self.bodies[b].parent;
        }
    }

    fn macro_param(&self, name: &str) -> Option<Id> {
        let m = self.in_kind(self.body, BK::Macro)?;
        self.bodies[m].names.get(name).copied()
    }

    fn insert(&mut self, name: &str, id: Id, holder: usize) {
        match self.src {
            Dialect::Acme if name.starts_with('.') && self.syms[id].kind != SK::Param => {
                self.zones[self.zone].insert(name.into(), id);
            }
            Dialect::Acme if name.starts_with('@') => {
                self.cheaps[self.cheap].insert(name.into(), id);
            }
            Dialect::Tass if name.starts_with('_') => {
                let t = &mut self.cheaps[self.cheap];
                t.insert(name.into(), id);
                t.insert(format!("\u{1}{}", name.to_lowercase()), id);
            }
            _ => {
                let t = &mut self.bodies[holder].names;
                t.insert(name.into(), id);
                if self.src == Dialect::Tass {
                    t.entry(format!("\u{1}{}", name.to_lowercase()))
                        .or_insert(id);
                }
            }
        }
    }

    pub fn new_sym(&mut self, name: &str, kind: SK, body: usize) -> Id {
        self.syms.push(Sym {
            name: name.into(),
            kind,
            order: self.order,
            body,
            def_bodies: vec![body],
            expr: None,
            defs: 1,
            refs: vec![],
            out: String::new(),
            export: false,
            predeclare: false,
            zp: self.zp_area && kind == SK::Label,
            base: self.org,
            region: if name.starts_with('.') && !self.zone_name.is_empty() {
                self.zone_name.clone()
            } else {
                self.region.clone()
            },
            anon: None,
            inner: None,
            media: None,
            members: vec![],
            via: None,
            conds: self.conds.clone(),
            builtin: false,
            file: self.cur.0,
            line: self.cur.1,
        });
        self.syms.len() - 1
    }

    /// Define (pass 1) or find (later passes) a name.
    fn define(&mut self, name: &str, kind: SK, id: &mut Option<Id>, expr: Option<&Expr>) {
        if self.pass != 1 {
            if let (2, Some(i)) = (self.pass, *id) {
                self.syms[i].conds = self.conds.clone();
            }
            return;
        }
        let (name, root) = if self.src == Dialect::Kick && name.starts_with('@') {
            (&name[1..], true)
        } else {
            (name, false)
        };
        let mut holder = if root || self.src == Dialect::Acme {
            0
        } else {
            self.holder(self.body)
        };
        let cheap_or_zone = matches!(self.src, Dialect::Acme)
            && (name.starts_with('.') || name.starts_with('@'))
            || self.src == Dialect::Tass && name.starts_with('_');
        // variables of 64tass loops belong to the surrounding scope
        let mut home = self.body;
        // 64tass .segment has no scope of its own
        while self.src == Dialect::Tass
            && self.bodies[holder].kind == BK::Macro
            && self.bodies[holder].open_macro
            && kind != SK::Param
        {
            holder = self.holder(self.bodies[holder].parent);
        }
        if self.src == Dialect::Tass && kind == SK::Var {
            if let Some(i) = self.lookup(name) {
                if matches!(self.syms[i].kind, SK::Var | SK::Const) {
                    let b = self.body;
                    let s = &mut self.syms[i];
                    s.defs += 1;
                    s.def_bodies.push(b);
                    s.kind = SK::Var;
                    *id = Some(i);
                    return;
                }
            } else {
                while self.bodies[holder].kind == BK::Loop {
                    holder = self.holder(self.bodies[holder].parent);
                    home = holder;
                }
            }
        }
        // Kick keeps functions, macros and values apart
        let key = match (self.src, kind) {
            (Dialect::Kick, SK::Func) => format!("\u{2}{}", name),
            (Dialect::Kick, SK::Macro) => format!("\u{3}{}", name),
            _ => name.to_string(),
        };
        let old = if cheap_or_zone {
            self.lookup(name)
        } else {
            Self::table_get(&self.bodies[holder].names, &key, false)
        };
        if let Some(i) = old {
            if self.syms[i].kind == SK::Param {
                *id = Some(i);
                return;
            }
            let s = &mut self.syms[i];
            s.defs += 1;
            s.def_bodies.push(self.body);
            if kind == SK::Var {
                s.kind = SK::Var;
            }
            *id = Some(i);
            return;
        }
        let i = self.new_sym(name, kind, home);
        self.syms[i].expr = expr.cloned();
        self.syms[i].def_bodies[0] = self.body;
        self.insert(&key, i, holder);
        *id = Some(i);
        if matches!(kind, SK::Label | SK::Scope) {
            let mut b = self.body;
            while b != 0 {
                self.bodies[b].labels = true;
                b = self.bodies[b].parent;
            }
        }
    }

    // ---- walking --------------------------------------------------------

    fn stmt(&mut self, s: &mut Stmt) {
        self.order += 1;
        s.order = self.order;
        self.cur = (s.file, s.line);
        for l in &mut s.labels {
            match l {
                Label::Named { name, id } => {
                    self.define(name, SK::Label, id, None);
                    let local = match self.src {
                        Dialect::Acme => name.starts_with('.') || name.starts_with('@'),
                        Dialect::Tass => name.starts_with('_'),
                        Dialect::Kick => false,
                    };
                    if !local {
                        self.new_cheap();
                        self.region = name.clone();
                    }
                }
                Label::Anon {
                    name,
                    plus,
                    minus,
                    id,
                } => {
                    if self.pass == 1 {
                        let b = self.body;
                        let i = self.new_sym(name, SK::Label, b);
                        self.syms[i].anon = Some(AnonInfo {
                            name: name.clone(),
                            plus: *plus,
                            minus: *minus,
                            zone: self.zone,
                            named: false,
                            level: 1,
                        });
                        self.anons.push(i);
                        *id = Some(i);
                    }
                }
            }
        }
        if self.pass == 2 {
            self.media(&mut s.kind);
        }
        match &mut s.kind {
            Kind::Assign {
                name,
                id,
                expr,
                kind,
            } => {
                self.expr(expr);
                let k = match kind {
                    AssignKind::Const | AssignKind::Label => SK::Const,
                    _ => SK::Var,
                };
                if *kind == AssignKind::Set {
                    // assignment to an existing Kick variable
                    if self.pass == 1 {
                        *id = self.lookup(name);
                        if let Some(i) = *id {
                            let b = self.body;
                            self.syms[i].defs += 1;
                            self.syms[i].def_bodies.push(b);
                            self.syms[i].kind = SK::Var;
                        }
                    }
                } else {
                    self.define(name, k, id, Some(expr));
                }
                if self.pass == 2 && *kind != AssignKind::Set {
                    let e = expr.clone();
                    if let Some(i) = *id {
                        if self.syms[i].defs == 1 {
                            self.syms[i].expr = Some(e);
                        }
                    }
                }
            }
            Kind::Org { expr, .. } => {
                self.expr(expr);
                if let Expr::Num { v, .. } = expr {
                    self.org = *v;
                }
                if self.pass > 1 {
                    self.zp_area = self.eval(expr).is_some_and(|v| v < 256.0);
                } else {
                    self.zp_area = matches!(expr, Expr::Num { v, .. } if *v < 256.0);
                }
            }
            Kind::Fill {
                var: Some(v),
                value,
                count,
                lohi,
                size,
            } => {
                if self.pass == 1 {
                    let mut sid = 0;
                    let p = self.enter(&mut sid, BK::Plain, true);
                    let i = self.new_sym("i", SK::LoopVar, sid);
                    self.bodies[sid].names.insert("i".into(), i);
                    *v = i;
                    self.body = p;
                    if *lohi {
                        // tbl.lo and tbl.hi
                        if let Some(Label::Named { id: Some(l), .. }) = s.labels.last() {
                            let l = *l;
                            let mut sid = 0;
                            let p = self.enter(&mut sid, BK::Plain, true);
                            for n in ["lo", "hi"] {
                                let i = self.new_sym(
                                    &format!("{}_{}", self.syms[l].name.clone(), n),
                                    SK::Label,
                                    p,
                                );
                                self.bodies[sid].names.insert(n.into(), i);
                                self.syms[l].members.push(i);
                            }
                            self.syms[l].inner = Some(sid);
                            self.body = p;
                        }
                    }
                }
                self.expr(count);
                let save = self.body;
                self.body = self.syms[*v].body;
                self.expr(value);
                self.body = save;
                if self.pass == 3 {
                    if let Some(n) = self.eval(count) {
                        self.samples.insert(
                            *v,
                            (0..n.clamp(0.0, 4096.0) as i64).map(|x| x as f64).collect(),
                        );
                    }
                }
                let _ = size;
            }
            Kind::Include { idx, .. } => {
                if let Some(i) = *idx {
                    let save = self.cur;
                    self.file(i);
                    self.cur = save;
                }
            }
            Kind::If { branches, other } => {
                let mut pre = self.src == Dialect::Kick
                    && branches.iter().any(|(c, _)| {
                        matches!(c, Cond::IfDef(..) | Cond::IfNDef(..))
                            || matches!(c, Cond::Expr(e) if has_defined(e))
                    });
                for (c, _) in branches.iter_mut() {
                    match c {
                        Cond::Expr(e) => self.expr(e),
                        Cond::IfDef(n, id) | Cond::IfNDef(n, id) => {
                            if self.pass > 1 {
                                *id = self.lookup(n).filter(|i| self.syms[*i].order < self.order);
                                if id.is_none() && self.dst == Dialect::Kick {
                                    pre = true;
                                }
                                if self.pass == 2
                                    && self.lookup(n).is_none()
                                    && !self.undefined_flags.contains(n)
                                {
                                    self.undefined_flags.push(n.clone());
                                }
                                let (o, b) = (self.order, self.body);
                                if let Some(i) = *id {
                                    self.syms[i].refs.push((o, b));
                                }
                            }
                        }
                    }
                }
                let scoped = self.src == Dialect::Kick && !pre;
                let kind = if pre { BK::PreIf } else { BK::If };
                let depth = self.conds.len();
                for (c, b) in branches.iter_mut() {
                    let e = match c {
                        Cond::Expr(e) => e.clone(),
                        _ => Expr::Str(String::new()),
                    };
                    self.conds.push((e, true));
                    self.walk_body(b, kind, scoped);
                    if self.pass < 3 {
                        self.bodies[b.sid].kind = kind;
                    }
                    self.conds.last_mut().unwrap().1 = false;
                }
                if let Some(b) = other {
                    self.walk_body(b, kind, scoped);
                    if self.pass < 3 {
                        self.bodies[b.sid].kind = kind;
                    }
                }
                if self.pass == 2 {
                    self.ifs.push((
                        branches.iter().map(|(c, b)| (c.clone(), b.sid)).collect(),
                        other.as_ref().map(|b| b.sid),
                    ));
                }
                self.conds.truncate(depth);
            }
            Kind::For {
                var,
                id,
                kind,
                body,
            } => {
                match kind {
                    LoopKind::Range { start, end } => {
                        self.expr(start);
                        self.expr(end);
                    }
                    LoopKind::C { init, .. } => self.expr(init),
                    LoopKind::In(e) => self.expr(e),
                }
                let parent = self.enter(&mut body.sid, BK::Loop, self.src != Dialect::Acme);
                if self.pass == 1 {
                    let i = self.new_sym(var, SK::LoopVar, body.sid);
                    if self.src == Dialect::Acme {
                        let old = self.lookup(var);
                        match old {
                            Some(o) if self.syms[o].kind == SK::LoopVar => {
                                self.syms.pop();
                                *id = Some(o);
                                self.syms[o].defs += 1;
                                let b = body.sid;
                                self.syms[o].def_bodies.push(b);
                            }
                            _ => {
                                self.insert(var, i, 0);
                                *id = Some(i);
                            }
                        }
                    } else {
                        self.insert(var, i, body.sid);
                        *id = Some(i);
                    }
                }
                if let LoopKind::C { cond, step, .. } = kind {
                    self.expr(cond);
                    self.expr(&mut step.1);
                }
                if self.pass == 3 {
                    if let Some(i) = *id {
                        match self.sample(i, kind) {
                            Some(v) => {
                                self.samples.insert(i, v);
                            }
                            None => {
                                self.samples.remove(&i);
                            }
                        }
                    }
                }
                self.stmts(&mut body.stmts);
                self.body = parent;
            }
            Kind::While { cond, body, .. } => {
                self.expr(cond);
                self.walk_body(body, BK::Loop, self.src != Dialect::Acme);
            }
            Kind::Rept { count, body } => {
                self.expr(count);
                self.walk_body(body, BK::Loop, true);
            }
            Kind::Macro {
                name,
                id,
                params,
                body,
                pseudo,
                open,
            } => {
                let key = if self.src == Dialect::Acme {
                    format!("+{}/{}", name, params.len())
                } else {
                    name.clone()
                };
                self.define(&key, SK::Macro, id, None);
                let (z, c, zp) = (self.zone, self.cheap, self.zp_area);
                let (r, zn) = (self.region.clone(), std::mem::take(&mut self.zone_name));
                self.zone = self.new_zone();
                self.new_cheap();
                let parent = self.enter(&mut body.sid, BK::Macro, true);
                let conds = std::mem::take(&mut self.conds);
                self.bodies[body.sid].open_macro |= *open;
                if self.pass == 1 {
                    if *pseudo {
                        self.pseudo.insert(id.unwrap());
                    }
                    self.syms[id.unwrap()].inner = Some(body.sid);
                    if params.iter().any(|p| p.byref) {
                        self.byref.insert(id.unwrap());
                    }
                    for p in params.iter_mut() {
                        let n = if self.src == Dialect::Tass {
                            format!("\\{}", p.name)
                        } else {
                            p.name.clone()
                        };
                        let i = self.new_sym(&n, SK::Param, body.sid);
                        self.bodies[body.sid].names.insert(n, i);
                        p.id = Some(i);
                    }
                }
                if self.pass == 1 && self.src == Dialect::Kick {
                    let mut looks = false;
                    crate::tass::each_expr(&mut body.stmts, &mut |e| {
                        looks |=
                            matches!(e, Expr::Method(_, m, _) if m == "getType" || m == "getValue");
                    });
                    fn operand_calls(v: &mut [Stmt]) -> bool {
                        v.iter_mut().any(|s| {
                            matches!(&s.kind, Kind::Instr { mode: Mode::Addr(Expr::Call(..)), .. })
                                || matches!(&s.kind, Kind::Call { args, .. } if args.iter().any(|a| matches!(a, Arg::Op(_))))
                                || s.bodies_mut().into_iter().any(|b| operand_calls(&mut b.stmts))
                        })
                    }
                    if looks || *pseudo && operand_calls(&mut body.stmts) {
                        self.pseudo.insert(id.unwrap());
                        self.comma_args.insert(id.unwrap());
                    }
                }
                self.stmts(&mut body.stmts);
                self.conds = conds;
                self.body = parent;
                self.zone = z;
                self.cheap = c;
                self.zp_area = zp;
                self.region = r;
                self.zone_name = zn;
            }
            Kind::Func {
                name,
                id,
                params,
                ret,
                sid,
                body,
            } => {
                self.define(name, SK::Func, id, None);
                let parent = self.enter(sid, BK::Func, true);
                if self.pass == 1 {
                    for p in params.iter_mut() {
                        let i = self.new_sym(&p.name, SK::Param, *sid);
                        self.bodies[*sid].names.insert(p.name.clone(), i);
                        self.syms[i].expr = p.default.clone();
                        p.id = Some(i);
                    }
                }
                self.expr(ret);
                self.stmts(body);
                if self.pass == 2 {
                    let ids = params.iter().filter_map(|p| p.id).collect();
                    self.funcs
                        .insert(id.unwrap(), (ids, ret.clone(), body.clone()));
                }
                self.body = parent;
            }
            Kind::Call { name, id, args } => {
                if self.pass == 1 {
                    // "+macro ~result" creates the variable
                    for a in args.iter_mut() {
                        if let Arg::Ref(Expr::Sym { name, .. }) = a {
                            let mut i = None;
                            self.define(&name.clone(), SK::Var, &mut i, None);
                            if let Some(i) = i.filter(|i| self.syms[*i].kind == SK::Var) {
                                self.syms[i].predeclare = true;
                            }
                        }
                    }
                }
                for a in args.iter_mut() {
                    match a {
                        Arg::Val(e) | Arg::Ref(e) => self.expr(e),
                        Arg::Op(m) => m.exprs_mut().into_iter().for_each(|e| self.expr(e)),
                    }
                }
                if let (1, Some(Label::Named { id: Some(l), .. })) = (self.pass, s.labels.last()) {
                    self.call_labels.push((*l, name.clone()));
                }
                if self.pass == 2 {
                    let key = if self.src == Dialect::Acme {
                        format!("+{}/{}", name, args.len())
                    } else {
                        name.clone()
                    };
                    *id = self.resolve_kind(&key, "\u{3}");
                    if let Some(i) = *id {
                        let r = (self.order, self.body);
                        self.syms[i].refs.push(r);
                        if self.src != Dialect::Acme
                            && args
                                .iter()
                                .any(|a| matches!(a, Arg::Op(m) if !matches!(m, Mode::Addr(_))))
                        {
                            self.pseudo.insert(i);
                        }
                        let vals = args
                            .iter()
                            .map(|a| match a {
                                Arg::Val(e) | Arg::Ref(e) | Arg::Op(Mode::Addr(e)) => e.clone(),
                                _ => Expr::Pc,
                            })
                            .collect();
                        let lab = s.labels.iter().rev().find_map(|l| {
                            if let Label::Named { id, .. } = l {
                                *id
                            } else {
                                None
                            }
                        });
                        if let Some(b) = self.syms[i].inner {
                            let r = (self.order, self.body);
                            self.call_pos.entry(b).or_default().push(r);
                        }
                        self.calls.push((i, vals, self.cur.0, self.cur.1, lab));
                        if args.iter().any(|a| {
                            matches!(
                                a,
                                Arg::Op(
                                    Mode::AddrX(_) | Mode::AddrY(_) | Mode::IndX(_) | Mode::IndY(_)
                                )
                            )
                        }) {
                            self.comma_args.insert(i);
                        }
                        // simple arguments need no brackets inside a text macro
                        let inner = self.syms[i].inner.unwrap_or(0);
                        let ps: Vec<Id> = self.param_ids(inner);
                        for (k, p) in ps.iter().enumerate() {
                            let simple = match args.get(k) {
                                None => true,
                                Some(Arg::Val(e)) | Some(Arg::Op(Mode::Addr(e))) => matches!(
                                    e,
                                    Expr::Num { .. } | Expr::Sym { .. } | Expr::Paren(_) | Expr::Pc
                                ),
                                _ => true,
                            };
                            let e = self.atomic.entry(*p).or_insert(true);
                            *e &= simple;
                        }
                    }
                }
            }
            Kind::Scope {
                name,
                id,
                kind,
                body,
            } => {
                let bk = match kind {
                    ScopeKind::Zone => BK::Zone,
                    ScopeKind::Namespace => BK::Space,
                    _ => BK::Block,
                };
                if self.src == Dialect::Acme {
                    let (z, zn) = (self.zone, self.zone_name.clone());
                    self.zone = self.new_zone();
                    self.zone_name = name.clone().unwrap_or_default();
                    self.walk_body(body, bk, false);
                    self.zone = z;
                    self.zone_name = zn;
                    return;
                }
                if let Some(n) = name {
                    let k = if *kind == ScopeKind::Namespace {
                        SK::Scope
                    } else {
                        SK::Label
                    };
                    self.define(n, k, id, None);
                    self.region = n.clone();
                }
                self.new_cheap();
                let parent = self.enter(&mut body.sid, bk, true);
                if self.pass == 1 {
                    if let Some(i) = *id {
                        // a namespace may be opened again
                        if let Some(old) = self.syms[i].inner {
                            let names = self.bodies[old].names.clone();
                            self.bodies[body.sid].names = names;
                        }
                        self.syms[i].inner = Some(body.sid);
                        self.bodies[body.sid].label = Some(i);
                    }
                }
                self.stmts(&mut body.stmts);
                self.body = parent;
                self.new_cheap();
            }
            Kind::ZoneSwitch(n) => {
                self.zone = self.new_zone();
                self.zone_name = n.clone().unwrap_or_default().trim_matches('"').to_string();
            }
            Kind::PseudoPc { addr, body } => {
                self.expr(addr);
                let z = self.zp_area;
                self.zp_area = matches!(addr, Expr::Num { v, .. } if *v < 256.0)
                    || self.pass > 1 && self.eval(addr).is_some_and(|v| v < 256.0);
                self.walk_body(body, BK::Pseudo, false);
                self.zp_area = z;
            }
            Kind::Virtual { body } | Kind::Weak { body } | Kind::Section { body, .. } => {
                let z = self.zp_area;
                self.walk_body(body, BK::Plain, false);
                self.zp_area = z;
            }
            Kind::Instr {
                mode,
                force,
                mn,
                arg_label,
            } => {
                if ops::is_illegal(mn) || mn == "nop" && *mode != Mode::None {
                    self.illegal = true;
                }
                if let Some((n, id)) = arg_label {
                    self.define(n, SK::Label, id, None);
                }
                for e in mode.exprs_mut() {
                    self.expr(e);
                }
                if self.pass == 3 {
                    let w = self.when(self.order, self.body, 0);
                    *force = self.force(mn, mode, *force, w);
                }
            }
            Kind::Define(n) => {
                let mut id = None;
                self.define(&n.clone(), SK::Define, &mut id, Some(&Expr::int(1)));
            }
            Kind::Cpu(_) => self.has_cpu = true,
            k => {
                for e in crate::tass::stmt_exprs(k) {
                    self.expr(e);
                }
            }
        }
    }

    /// Name without the marks of the source dialect, legal in the target.
    fn plain(&self, n: &str) -> String {
        if self.src == Dialect::Tass && n.starts_with('_') {
            return sanitize(self.dst, &format!(".{}", n));
        }
        sanitize(self.dst, n)
    }

    pub fn param_ids(&self, body: usize) -> Vec<Id> {
        let mut v: Vec<Id> = self.bodies[body]
            .names
            .values()
            .copied()
            .filter(|i| self.syms[*i].kind == SK::Param)
            .collect();
        v.sort();
        v.dedup();
        v
    }

    /// SID and picture files that Kick reads at assembly time.
    fn media(&mut self, k: &mut Kind) {
        if self.src != Dialect::Kick {
            return;
        }
        if let Kind::Assign {
            id: Some(id),
            expr: Expr::Call(f, a),
            ..
        } = k
        {
            let Some(Expr::Str(file)) = a.first() else {
                return;
            };
            let file = file.clone();
            if f == "LoadSid" {
                let Some(b) = (self.load)(&file) else {
                    self.msg(
                        Level::Warn,
                        &format!("SID-Datei „{}“ nicht gefunden: Adressen (init, play …) können nicht eingesetzt werden.", file),
                        &format!("SID file \"{}\" not found: addresses (init, play …) cannot be filled in.", file),
                    );
                    return;
                };
                let w = |o: usize| {
                    b.get(o)
                        .map_or(0, |h| (*h as i64) << 8 | *b.get(o + 1).unwrap_or(&0) as i64)
                };
                if b.len() < 0x7c || &b[1..4] != b"SID" {
                    return;
                }
                let mut data = w(6);
                let mut load = w(8);
                if load == 0 {
                    load = b.get(data as usize).copied().unwrap_or(0) as i64
                        | (b.get(data as usize + 1).copied().unwrap_or(0) as i64) << 8;
                    data += 2;
                }
                let init = if w(10) == 0 { load } else { w(10) };
                let vals = [
                    ("location", load),
                    ("init", init),
                    ("play", w(12)),
                    ("songs", w(14)),
                    ("startSong", w(16)),
                    ("size", b.len() as i64 - data),
                ];
                self.syms[*id].media = Some(Sid {
                    file,
                    skip: data,
                    size: b.len() as i64 - data,
                    koala: false,
                });
                let (name, body) = (self.syms[*id].name.clone(), self.syms[*id].body);
                let ord = self.syms[*id].order;
                for (n, v) in vals {
                    let i = self.new_sym(&format!("{}_{}", name, n), SK::Const, body);
                    self.syms[i].order = ord;
                    self.syms[i].expr = Some(if v > 255 { Expr::hex(v) } else { Expr::int(v) });
                    self.syms[*id].members.push(i);
                }
            } else if f == "LoadBinary" {
                let koala = matches!(a.get(1), Some(Expr::Sym { name, .. }) if name == "BF_KOALA");
                if a.len() == 1 || koala {
                    let size = (self.load)(&file).map_or(-1, |b| b.len() as i64);
                    self.syms[*id].media = Some(Sid {
                        file,
                        skip: 0,
                        size,
                        koala,
                    });
                }
            }
            return;
        }
        // .fill music.size, music.getData(i)
        if let Kind::Fill {
            value: Expr::Method(o, m, a),
            ..
        } = k
        {
            let Expr::Sym { name, .. } = &**o else { return };
            let Some(md) = self.lookup(name).and_then(|i| self.syms[i].media.clone()) else {
                return;
            };
            if !matches!(a.as_slice(), [Expr::Sym { name, .. }] if name == "i") {
                return;
            }
            let r = match (m.as_str(), md.koala) {
                ("getData", _) => Some((md.skip, None)),
                ("get", false) => Some((0, None)),
                ("getBitmap", true) => Some((2, Some(8000))),
                ("getScreenRam", true) => Some((8002, Some(1000))),
                ("getColorRam", true) => Some((9002, Some(1000))),
                _ => None,
            };
            if let Some((skip, len)) = r {
                *k = Kind::Binary {
                    file: md.file,
                    skip: if skip == 0 {
                        None
                    } else {
                        Some(Expr::int(skip))
                    },
                    len: len.map(Expr::int),
                };
            }
        } else if let Kind::Data { items, .. } = k {
            for e in items {
                if let Expr::Method(o, m, _) = e {
                    if let Expr::Sym { name, .. } = &**o {
                        if let Some(md) = self.lookup(name).and_then(|i| self.syms[i].media.clone())
                        {
                            if md.koala && m == "getBackgroundColor" {
                                if let Some(b) = (self.load)(&md.file) {
                                    *e = Expr::int(*b.get(10002).unwrap_or(&0) as i64);
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    /// Resolve `a`, `a.b.c`.
    fn resolve_path(&mut self, name: &str) -> Option<Id> {
        self.resolve_kind(name, "")
    }

    /// `mark`: which of Kick's name tables is meant for the last part.
    fn resolve_kind(&mut self, name: &str, mark: &str) -> Option<Id> {
        let mark = if self.src == Dialect::Kick { mark } else { "" };
        if let Some(i) = self.lookup(&format!("{}{}", mark, name)) {
            return Some(i);
        }
        if self.src == Dialect::Acme {
            return None;
        }
        let parts: Vec<&str> = name.split('.').collect();
        if parts.len() < 2 {
            return None;
        }
        let mut id = self.lookup(parts[0])?;
        for (k, part) in parts.iter().enumerate().skip(1) {
            let last = k == parts.len() - 1;
            if self.syms[id].media.is_some() {
                let want = format!("{}_{}", self.syms[id].name, part);
                id = *self.syms[id]
                    .members
                    .iter()
                    .find(|m| self.syms[**m].name == want)?;
                continue;
            }
            let inner = self.syms[id].inner?;
            let n = format!("{}{}", if last { mark } else { "" }, part);
            id = Self::table_get(&self.bodies[inner].names, &n, self.src == Dialect::Tass)?;
        }
        Some(id)
    }

    fn expr(&mut self, e: &mut Expr) {
        match self.pass {
            2 => {
                let mut e2 = std::mem::replace(e, Expr::Pc);
                e2.walk_mut(&mut |x| self.resolve(x));
                *e = e2;
            }
            3 => {
                let mut e2 = std::mem::replace(e, Expr::Pc);
                e2.walk_mut(&mut |x| {
                    if let Expr::Sym { id: Some(i), .. } = x {
                        if self.syms[*i].anon.as_ref().is_some_and(|a| !a.named) {
                            *x = Expr::Anon {
                                name: String::new(),
                                plus: true,
                                count: 1,
                                id: Some(*i),
                            };
                        }
                    }
                    if let Expr::Anon { id: Some(i), .. } = x {
                        let i = *i;
                        let a = self.syms[i].anon.clone().unwrap();
                        if a.named {
                            *x = Expr::Sym {
                                name: self.syms[i].out.clone(),
                                id: Some(i),
                            };
                        } else {
                            let o = self.order;
                            let (fwd, n) = self.distance(i, o);
                            if let Expr::Anon {
                                plus, count, name, ..
                            } = x
                            {
                                *plus = fwd;
                                *count = n;
                                name.clear();
                            }
                        }
                    }
                });
                *e = e2;
            }
            _ => {}
        }
    }

    fn resolve(&mut self, x: &mut Expr) {
        let (o, b) = (self.order, self.body);
        match x {
            Expr::Sym { name, id } => {
                *id = self.resolve_path(name);
                if let Some(i) = *id {
                    self.syms[i].refs.push((o, b));
                    if self.syms[i].kind == SK::Param {
                        let mut k = b;
                        while k != 0 {
                            self.bodies[k].uses_param = true;
                            k = self.bodies[k].parent;
                        }
                    }
                    return;
                }
                let n = name.clone();
                match (self.src, n.as_str()) {
                    (Dialect::Kick, "PI") | (Dialect::Tass, "pi") => {
                        *x = Expr::Call("pi".into(), vec![])
                    }
                    (Dialect::Kick, "E") => {
                        *x = Expr::Num {
                            v: std::f64::consts::E,
                            digits: std::f64::consts::E.to_string(),
                            kind: NumKind::Float,
                        }
                    }
                    (_, "true") if self.src != Dialect::Acme => {
                        *x = Expr::Call("true".into(), vec![])
                    }
                    (_, "false") if self.src != Dialect::Acme => {
                        *x = Expr::Call("false".into(), vec![])
                    }
                    (Dialect::Kick, c) if lower_builtin(c).is_some() => {
                        *x = Expr::int(lower_builtin(c).unwrap());
                        if self.unknown.insert("\u{1}colors".into()) {
                            self.msg(Level::Info, "Farbnamen von KickAss (BLACK, WHITE …) werden als Zahlen eingesetzt.", "Colour names of KickAss (BLACK, WHITE …) are replaced by numbers.");
                        }
                    }
                    (Dialect::Kick, a) if a.starts_with("AT_") || a.starts_with("BF_") => {}
                    _ => {
                        if self.unknown.insert(n.clone()) {
                            self.msg(
                                Level::Warn,
                                &format!("„{}“ ist im Quelltext nicht definiert (fehlende Include-Datei oder Kommandozeile?).", n),
                                &format!("\"{}\" is not defined in the source (missing include file or command line?).", n),
                            );
                        }
                    }
                }
            }
            Expr::Anon {
                name,
                plus,
                count,
                id,
            } => {
                let vis = |s: &Self, i: Id| -> bool {
                    let a = s.syms[i].anon.as_ref().unwrap();
                    match s.src {
                        Dialect::Acme => a.name == *name && a.zone == s.zone,
                        Dialect::Tass => {
                            (if *plus { a.plus } else { a.minus })
                                && s.inside(b, s.holder(s.syms[i].body))
                        }
                        Dialect::Kick => a.name == *name && s.inside(b, s.holder(s.syms[i].body)),
                    }
                };
                let found = if *plus {
                    self.anons
                        .iter()
                        .copied()
                        .filter(|i| self.syms[*i].order > o && vis(self, *i))
                        .nth(*count - 1)
                } else {
                    self.anons
                        .iter()
                        .rev()
                        .copied()
                        .filter(|i| self.syms[*i].order <= o && vis(self, *i))
                        .nth(*count - 1)
                };
                *id = found;
                match found {
                    Some(i) => self.syms[i].refs.push((o, b)),
                    None => {
                        let t = if *plus { "+" } else { "-" }.repeat(*count);
                        self.msg(
                            Level::Warn,
                            &format!(
                                "Für den Sprung „{}{}“ wurde keine namenlose Marke gefunden.",
                                name.trim_matches(['+', '-']),
                                t
                            ),
                            &format!(
                                "No anonymous label found for \"{}{}\".",
                                name.trim_matches(['+', '-']),
                                t
                            ),
                        );
                    }
                }
            }
            Expr::Method(o, m, _) if m == "getBackgroundColor" => {
                if let Expr::Sym { name, .. } = &**o {
                    let md = self.lookup(name).and_then(|i| self.syms[i].media.clone());
                    if let Some(b) = md.filter(|m| m.koala).and_then(|m| (self.load)(&m.file)) {
                        *x = Expr::int(*b.get(10002).unwrap_or(&0) as i64);
                    }
                }
            }
            Expr::Call(f, _) => {
                let f = f.clone();
                if let Some(i) = self.resolve_kind(&f, "\u{2}") {
                    if self.syms[i].kind == SK::Func {
                        self.syms[i].refs.push((o, b));
                    }
                }
            }
            _ => {}
        }
    }

    /// Function symbol that `name(...)` calls from the current place.
    pub fn func(&self, name: &str) -> Option<Id> {
        let name = name.rsplit('.').next().unwrap_or(name);
        self.syms
            .iter()
            .position(|s| s.kind == SK::Func && s.name == name)
    }

    // ---- evaluation -----------------------------------------------------

    pub fn eval(&self, e: &Expr) -> Option<f64> {
        self.eval_in(e, &HashMap::new(), 0)
    }

    pub fn eval_in(&self, e: &Expr, env: &HashMap<Id, f64>, depth: usize) -> Option<f64> {
        if depth > 40 {
            return None;
        }
        let ev = |x: &Expr| self.eval_in(x, env, depth + 1);
        let int = |v: f64| v as i64;
        let truth = |b: bool| if b { 1.0 } else { 0.0 };
        Some(match e {
            Expr::Num { v, .. } => *v,
            Expr::Chr { code, .. } => (*code)? as f64,
            Expr::Paren(a) => ev(a)?,
            Expr::Sym { id, .. } => {
                let i = (*id)?;
                if let Some(v) = env.get(&i) {
                    return Some(*v);
                }
                let s = &self.syms[i];
                if s.kind == SK::Const && s.defs == 1 {
                    ev(s.expr.as_ref()?)?
                } else {
                    return None;
                }
            }
            Expr::Un(op, a) => {
                let a = ev(a)?;
                match op {
                    UnOp::Neg => -a,
                    UnOp::Not => !int(a) as f64,
                    UnOp::LNot => truth(a == 0.0),
                    UnOp::Lo => (int(a) & 255) as f64,
                    UnOp::Hi => (int(a) >> 8 & 255) as f64,
                    UnOp::Bank => (int(a) >> 16 & 255) as f64,
                }
            }
            Expr::Bin(op, a, b) => {
                let fl = self.is_float(a) || self.is_float(b);
                let (a, b) = (ev(a)?, ev(b)?);
                match op {
                    BinOp::Add => a + b,
                    BinOp::Sub => a - b,
                    BinOp::Mul => a * b,
                    BinOp::Pow => a.powf(b),
                    BinOp::Div | BinOp::IDiv => {
                        if b == 0.0 {
                            return None;
                        }
                        let q = a / b;
                        match self.src {
                            _ if fl && *op == BinOp::Div => q,
                            Dialect::Kick => q,
                            Dialect::Acme => q.trunc(),
                            Dialect::Tass => q.floor(),
                        }
                    }
                    BinOp::Mod => {
                        if b == 0.0 {
                            return None;
                        }
                        if self.src == Dialect::Tass {
                            a - b * (a / b).floor()
                        } else {
                            a % b
                        }
                    }
                    BinOp::Shl => (int(a).checked_shl(b as u32)?) as f64,
                    BinOp::Shr => (int(a) >> (b as u32).min(63)) as f64,
                    BinOp::Lshr => ((int(a) as i32 as u32) >> (b as u32).min(31)) as f64,
                    BinOp::Lt => truth(a < b),
                    BinOp::Le => truth(a <= b),
                    BinOp::Gt => truth(a > b),
                    BinOp::Ge => truth(a >= b),
                    BinOp::Eq => truth(a == b),
                    BinOp::Ne => truth(a != b),
                    BinOp::And => (int(a) & int(b)) as f64,
                    BinOp::Or => (int(a) | int(b)) as f64,
                    BinOp::Xor => (int(a) ^ int(b)) as f64,
                    BinOp::LAnd => truth(a != 0.0 && b != 0.0),
                    BinOp::LOr => truth(a != 0.0 || b != 0.0),
                    BinOp::Concat => return None,
                }
            }
            Expr::Tern(c, a, b) => {
                if ev(c)? != 0.0 {
                    ev(a)?
                } else {
                    ev(b)?
                }
            }
            Expr::Call(f, a) => {
                if let Some(fi) = self.func(f) {
                    let (ids, ret, body) = self.funcs.get(&fi)?;
                    let mut inner = HashMap::new();
                    for (k, i) in ids.iter().enumerate() {
                        let d = self.syms[*i].expr.as_ref();
                        inner.insert(*i, ev(a.get(k).or(d)?)?);
                    }
                    if body.is_empty() {
                        return self.eval_in(ret, &inner, depth + 1);
                    }
                    let mut steps = 20000;
                    return self.exec(body, &mut inner, depth + 1, &mut steps)?;
                }
                if f == "pi" {
                    return Some(std::f64::consts::PI);
                }
                if f == "true" || f == "false" {
                    return Some(truth(f == "true"));
                }
                let x = ev(a.first()?)?;
                let y = a.get(1).and_then(ev);
                match f.as_str() {
                    "sin" => x.sin(),
                    "cos" => x.cos(),
                    "tan" => x.tan(),
                    "asin" | "arcsin" => x.asin(),
                    "acos" | "arccos" => x.acos(),
                    "atan" | "arctan" => x.atan(),
                    "sqrt" => x.sqrt(),
                    "exp" => x.exp(),
                    "log" => x.ln(),
                    "log10" => x.log10(),
                    "abs" => x.abs(),
                    "floor" => x.floor(),
                    "ceil" => x.ceil(),
                    "round" => (x + 0.5).floor(),
                    "int" | "trunc" => x.trunc(),
                    "float" => x,
                    "rad" | "toRadians" => x.to_radians(),
                    "deg" | "toDegrees" => x.to_degrees(),
                    "sign" | "signum" => x.signum(),
                    "min" => x.min(y?),
                    "max" => x.max(y?),
                    "pow" => x.powf(y?),
                    "mod" => x % y?,
                    _ => return None,
                }
            }
            _ => return None,
        })
    }

    /// Runs the body of a function. `Some(Some(x))` is a returned value,
    /// `None` means that something could not be calculated.
    fn exec(
        &self,
        v: &[Stmt],
        env: &mut HashMap<Id, f64>,
        d: usize,
        steps: &mut usize,
    ) -> Option<Option<f64>> {
        for s in v {
            *steps = steps.checked_sub(1)?;
            match &s.kind {
                Kind::Empty | Kind::Drop(_) => {}
                Kind::Return(e) => return Some(Some(self.eval_in(e, env, d)?)),
                Kind::Assign {
                    id: Some(i), expr, ..
                } => {
                    let x = self.eval_in(expr, env, d)?;
                    env.insert(*i, x);
                }
                Kind::If { branches, other } => {
                    let mut hit = None;
                    for (c, b) in branches {
                        let Cond::Expr(e) = c else { return None };
                        if self.eval_in(e, env, d)? != 0.0 {
                            hit = Some(b);
                            break;
                        }
                    }
                    if let Some(b) = hit.or(other.as_ref()) {
                        if let Some(r) = self.exec(&b.stmts, env, d, steps)? {
                            return Some(Some(r));
                        }
                    }
                }
                Kind::For {
                    id: Some(i),
                    kind: LoopKind::C { init, cond, step },
                    body,
                    ..
                } => {
                    let x = self.eval_in(init, env, d)?;
                    env.insert(*i, x);
                    while self.eval_in(cond, env, d)? != 0.0 {
                        *steps = steps.checked_sub(1)?;
                        if let Some(r) = self.exec(&body.stmts, env, d, steps)? {
                            return Some(Some(r));
                        }
                        let x = self.eval_in(&step.1, env, d)?;
                        env.insert(*i, x);
                    }
                }
                Kind::While { cond, body, .. } => {
                    while self.eval_in(cond, env, d)? != 0.0 {
                        *steps = steps.checked_sub(1)?;
                        if let Some(r) = self.exec(&body.stmts, env, d, steps)? {
                            return Some(Some(r));
                        }
                    }
                }
                _ => return None,
            }
        }
        Some(None)
    }

    pub fn is_float(&self, e: &Expr) -> bool {
        self.fl(e, 0)
    }
    fn fl(&self, e: &Expr, d: usize) -> bool {
        if d > 40 {
            return false;
        }
        match e {
            Expr::Num { kind, .. } => *kind == NumKind::Float,
            Expr::Paren(a) | Expr::Un(UnOp::Neg, a) => self.fl(a, d + 1),
            Expr::Sym { id: Some(i), .. } => {
                let s = &self.syms[*i];
                matches!(s.kind, SK::Const | SK::Var)
                    && s.expr.as_ref().is_some_and(|x| self.fl(x, d + 1))
            }
            Expr::Bin(op, a, b) => match op {
                BinOp::Div if self.src == Dialect::Kick => {
                    if self.fl(a, d + 1) || self.fl(b, d + 1) {
                        return true;
                    }
                    match (
                        self.eval_in(a, &HashMap::new(), d + 1),
                        self.eval_in(b, &HashMap::new(), d + 1),
                    ) {
                        (Some(x), Some(y)) if y != 0.0 => x % y != 0.0,
                        _ => true,
                    }
                }
                BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Pow | BinOp::Mod => {
                    self.fl(a, d + 1) || self.fl(b, d + 1)
                }
                _ => false,
            },
            Expr::Tern(_, a, b) => self.fl(a, d + 1) || self.fl(b, d + 1),
            Expr::Call(f, a) => {
                f == "pi"
                    || is_float_call(f)
                    || matches!(f.as_str(), "abs" | "min" | "max" | "mod")
                        && a.iter().any(|x| self.fl(x, d + 1))
            }
            _ => false,
        }
    }

    /// Values a loop variable takes, when they can be calculated.
    fn sample(&self, id: Id, k: &LoopKind) -> Option<Vec<f64>> {
        const MAX: usize = 4096;
        match k {
            LoopKind::Range { start, end } => {
                let (a, b) = (self.eval(start)?, self.eval(end)?);
                let n = ((b - a).abs() as usize).min(MAX);
                let s = if b < a { -1.0 } else { 1.0 };
                Some((0..=n).map(|i| a + s * i as f64).collect())
            }
            LoopKind::C { init, cond, step } => {
                let mut v = self.eval(init)?;
                let mut out = vec![];
                while out.len() < MAX {
                    let env = HashMap::from([(id, v)]);
                    if self.eval_in(cond, &env, 0)? == 0.0 {
                        break;
                    }
                    out.push(v);
                    v = self.eval_in(&step.1, &env, 0)?;
                }
                Some(out)
            }
            LoopKind::In(Expr::List(l)) => l.iter().map(|e| self.eval(e)).collect(),
            _ => None,
        }
    }

    /// Smallest and largest value of an expression over all loop runs.
    pub fn range(&self, e: &Expr) -> Option<(f64, f64)> {
        let mut vars: Vec<Id> = vec![];
        e.walk(&mut |x| {
            if let Expr::Sym { id: Some(i), .. } = x {
                if self.syms[*i].kind == SK::LoopVar && !vars.contains(i) {
                    vars.push(*i);
                }
            }
        });
        if vars.is_empty() {
            return self.eval(e).map(|v| (v, v));
        }
        let lists: Option<Vec<&Vec<f64>>> = vars.iter().map(|v| self.samples.get(v)).collect();
        let lists = lists?;
        let total: usize = lists.iter().map(|l| l.len()).product();
        if total == 0 || total > 16384 {
            return None;
        }
        let mut r: Option<(f64, f64)> = None;
        for n in 0..total {
            let mut k = n;
            let mut env = HashMap::new();
            for (v, l) in vars.iter().zip(&lists) {
                env.insert(*v, l[k % l.len()]);
                k /= l.len();
            }
            let x = self.eval_in(e, &env, 0)?;
            r = Some(match r {
                None => (x, x),
                Some((a, b)) => (a.min(x), b.max(x)),
            });
        }
        r
    }

    /// Position at which a line is really assembled: inside a macro that is
    /// the first call.
    pub fn when(&self, order: usize, body: usize, d: usize) -> usize {
        let Some(m) = self.in_kind(body, BK::Macro) else {
            return order;
        };
        if d > 8 {
            return order;
        }
        self.call_pos.get(&m).map_or(usize::MAX, |c| {
            c.iter()
                .map(|r| self.when(r.0, r.1, d + 1))
                .min()
                .unwrap_or(usize::MAX)
        })
    }

    /// Contains a constant that ACME has to treat as 16 bit?
    fn has_late(&self, e: &Expr, d: usize) -> bool {
        let mut w = false;
        if d < 40 {
            e.walk(&mut |x| {
                if let Expr::Sym { id: Some(i), .. } = x {
                    w |= self.late.contains(i)
                        || self.syms[*i].kind == SK::Const
                            && self.syms[*i]
                                .expr
                                .as_ref()
                                .is_some_and(|x| self.has_late(x, d + 1));
                }
            });
        }
        w && !matches!(e.strip(), Expr::Un(UnOp::Lo | UnOp::Hi | UnOp::Bank, _))
    }

    /// ACME: literals with leading zeros are 16 bit wide.
    fn wide(&self, e: &Expr, d: usize) -> bool {
        if d > 40 {
            return false;
        }
        let mut w = false;
        e.walk(&mut |x| match x {
            Expr::Num {
                digits,
                kind: NumKind::Hex,
                ..
            } => w |= digits.len() > 2,
            Expr::Num {
                digits,
                kind: NumKind::Bin,
                ..
            } => w |= digits.len() > 8,
            Expr::Sym { id: Some(i), .. } => {
                if let Some(x) = &self.syms[*i].expr {
                    if self.syms[*i].kind == SK::Const {
                        w |= self.wide(x, d + 1);
                    }
                }
            }
            _ => {}
        });
        // <$1234 is an 8 bit value again
        if matches!(e.strip(), Expr::Un(UnOp::Lo | UnOp::Hi | UnOp::Bank, _)) {
            return false;
        }
        w
    }

    /// Addressing width that has to be written down so both assemblers agree.
    pub fn force(&self, mn: &str, mode: &Mode, given: Force, order: usize) -> Force {
        let (e, idx) = match mode {
            Mode::Addr(e) => (e, 0),
            Mode::AddrX(e) => (e, 1),
            Mode::AddrY(e) => (e, 2),
            _ => return Force::No,
        };
        if !ops::has_zp_and_abs(mn, idx) {
            return Force::No;
        }
        if given != Force::No {
            return given;
        }
        let mut zp_label = false;
        let mut fwd = false;
        e.walk(&mut |x| {
            if let Expr::Sym { id: Some(i), .. } = x {
                let s = &self.syms[*i];
                fwd |= s.order > order;
                zp_label |= s.zp;
            }
        });
        let small = match self.eval(e) {
            Some(v) => (0.0..256.0).contains(&v),
            None => zp_label && !matches!(e.strip(), Expr::Un(..)),
        };
        if !small {
            return Force::No;
        }
        let src = match self.src {
            Dialect::Acme => fwd || self.wide(e, 0) || self.has_late(e, 0),
            Dialect::Tass => false,
            Dialect::Kick => fwd,
        };
        let dst = match self.dst {
            Dialect::Acme => fwd || self.has_late(e, 0),
            Dialect::Kick => fwd,
            Dialect::Tass => false,
        };
        match (src, dst) {
            (true, false) => Force::Abs,
            (false, true) => Force::Zp,
            _ => Force::No,
        }
    }

    // ---- names ----------------------------------------------------------

    /// Is this body a scope of its own in the target?
    pub fn is_cont(&self, b: usize) -> bool {
        let i = &self.bodies[b];
        match (self.dst, i.kind) {
            (_, BK::Root | BK::Macro | BK::Func) => true,
            (Dialect::Tass, BK::Block) | (Dialect::Kick, BK::Block | BK::Space) => true,
            (Dialect::Tass | Dialect::Acme, BK::Loop) => i.labels,
            (Dialect::Kick, BK::Loop | BK::If) => true,
            _ => false,
        }
    }

    pub fn cont(&self, mut b: usize) -> usize {
        while !self.is_cont(b) {
            b = self.bodies[b].parent;
        }
        b
    }

    fn mark_labels(&mut self, i: Id) {
        let mut b = self.syms[i].body;
        while b != 0 {
            self.bodies[b].labels = true;
            b = self.bodies[b].parent;
        }
    }

    /// Kick knows a name only once at the top level, even when the two
    /// definitions are in branches that exclude each other.
    fn double_names(&mut self) {
        if self.dst != Dialect::Kick {
            return;
        }
        for i in 0..self.syms.len() {
            let s = &self.syms[i];
            if s.defs < 2 || !matches!(s.kind, SK::Const | SK::Label) || s.anon.is_some() {
                continue;
            }
            let early = s.refs.iter().any(|r| self.when(r.0, r.1, 0) < s.order);
            if s.kind == SK::Const && !early {
                // set in every branch, read afterwards: a variable does it
                self.syms[i].kind = SK::Var;
                self.syms[i].predeclare = true;
                continue;
            }
            let bodies = s.def_bodies.clone();
            for mut b in bodies {
                while b != 0 {
                    if self.bodies[b].kind == BK::If {
                        self.fix_if(b);
                    }
                    b = self.bodies[b].parent;
                }
            }
        }
    }

    /// Turn an `.if` whose conditions are known now into `#if`.
    fn fix_if(&mut self, b: usize) {
        let Some(f) = self
            .ifs
            .iter()
            .find(|f| f.1 == Some(b) || f.0.iter().any(|x| x.1 == b))
            .cloned()
        else {
            return;
        };
        let known = f.0.iter().all(|(c, _)| match c {
            Cond::Expr(e) => self.eval(e).is_some(),
            _ => true,
        });
        if !known {
            let (file, line) = self
                .syms
                .iter()
                .find(|s| s.body == b)
                .map_or((0, 1), |s| (s.file, s.line));
            self.messages.push(Message {
                level: Level::Warn,
                file,
                line,
                de: "Derselbe Name wird in mehreren Zweigen einer Bedingung definiert, die erst beim Assemblieren feststeht. Das kann KickAss nicht.".into(),
                en: "The same name is defined in several branches of a condition that is only known while assembling. KickAss cannot do that.".into(),
            });
            return;
        }
        for x in f.0.iter().map(|x| x.1).chain(f.1) {
            self.bodies[x].kind = BK::PreIf;
        }
    }

    fn assign_names(&mut self) {
        let dst = self.dst;
        if dst == Dialect::Acme {
            // a label in a loop inside a macro would need a zone, which hides
            // the macro parameters: an anonymous label does the same job
            for i in 0..self.syms.len() {
                let s = &self.syms[i];
                if s.kind != SK::Label || s.anon.is_some() || s.defs > 1 {
                    continue;
                }
                let (Some(l), Some(m)) = (
                    self.in_kind(s.body, BK::Loop),
                    self.in_kind(s.body, BK::Macro),
                ) else {
                    continue;
                };
                let back = s.refs.iter().any(|r| r.0 >= s.order);
                let fwd = s.refs.iter().any(|r| r.0 < s.order);
                if !self.inside(l, m) || back && fwd || s.refs.iter().any(|r| !self.inside(r.1, l))
                {
                    continue;
                }
                self.syms[i].anon = Some(AnonInfo {
                    name: String::new(),
                    plus: fwd,
                    minus: !fwd,
                    zone: 0,
                    named: false,
                    level: 1,
                });
                self.anons.push(i);
            }
            for b in 0..self.bodies.len() {
                self.bodies[b].labels = false;
            }
            for i in 0..self.syms.len() {
                if self.syms[i].kind == SK::Label && self.syms[i].anon.is_none() {
                    self.mark_labels(i);
                }
            }
        }
        self.anon_named();
        // named ones are labels like all others
        for i in self.anons.clone() {
            if self.syms[i].anon.as_ref().is_some_and(|a| a.named) {
                self.mark_labels(i);
            }
        }
        self.double_names();
        // names used outside of their target scope
        for i in 0..self.syms.len() {
            let s = &self.syms[i];
            if matches!(s.kind, SK::Param | SK::Func | SK::LoopVar | SK::Macro)
                || s.anon.as_ref().is_some_and(|a| !a.named)
            {
                continue;
            }
            let c = self.cont(if s.kind == SK::Var && dst == Dialect::Kick {
                s.def_bodies[0]
            } else {
                s.body
            });
            if c == 0 {
                continue;
            }
            let outside = s
                .refs
                .iter()
                .map(|r| r.1)
                .chain(s.def_bodies.iter().copied())
                .any(|b| !self.inside(b, c));
            if !outside {
                continue;
            }
            // the source may reach it by a path (a.b); then the scopes stay
            let holder_src = self.holder(s.body);
            let path_ok = self.is_cont(holder_src)
                && matches!(self.bodies[holder_src].kind, BK::Block | BK::Space)
                && c == holder_src;
            if path_ok && dst != Dialect::Acme {
                continue;
            }
            match dst {
                Dialect::Kick => {
                    self.syms[i].export = true;
                    self.syms[i].predeclare |= s_kind_var(self.syms[i].kind);
                }
                _ => {
                    if self.bodies[c].kind == BK::Macro {
                        if !self.name_call(i, c) {
                            self.bodies[c].open_macro = true;
                            self.syms[i].export = true;
                        }
                    } else {
                        let (f, l) = (self.syms[i].file, self.syms[i].line);
                        let n = self.syms[i].name.clone();
                        self.messages.push(Message {
                            level: Level::Warn,
                            file: f,
                            line: l,
                            de: format!("„{}“ steht in einer Schleife und wird von außen benutzt. Bitte prüfen.", n),
                            en: format!("\"{}\" is defined in a loop and used from outside. Please check.", n),
                        });
                    }
                }
            }
        }
        // assignments inside a 64tass macro to a variable outside need ::=
        let mut pool: HashSet<String> = HashSet::new();
        let mut local: HashMap<usize, HashSet<String>> = HashMap::new();
        let mut bases: HashMap<String, usize> = HashMap::new();
        for s in &self.syms {
            *bases.entry(self.plain(&s.name)).or_default() += 1;
        }
        // 1. everything visible at the top level, in source order, globals first
        let is_local_name = |s: &Sym| {
            s.name.starts_with('.')
                || s.name.starts_with('@')
                || s.name.starts_with('_') && self.src == Dialect::Tass
                || s.anon.is_some()
        };
        let mut order: Vec<Id> = (0..self.syms.len()).collect();
        order.sort_by_key(|&i| {
            let s = &self.syms[i];
            let root = s.export || self.cont(s.body) == 0;
            (!root, is_local_name(s), s.kind == SK::LoopVar, i)
        });
        let cheap = self.cheap_labels();
        for i in order {
            let s = &self.syms[i];
            if s.anon.as_ref().is_some_and(|a| !a.named) {
                continue;
            }
            let mut base = self.plain(
                s.name
                    .trim_start_matches('+')
                    .split('/')
                    .next()
                    .unwrap_or(""),
            );
            if let Some(a) = &s.anon {
                let back = s.refs.iter().any(|r| r.0 >= s.order);
                let fwd = s.refs.iter().any(|r| r.0 < s.order);
                let w = match (back, fwd) {
                    (true, false) => "back",
                    (false, true) => "skip",
                    _ => "mark",
                };
                base = if a.name.is_empty() || !a.name.starts_with(|c: char| c.is_alphabetic()) {
                    format!("{}_{}", w, s.line)
                } else {
                    format!("{}_{}", a.name, s.line)
                };
            }
            let c = if s.export { 0 } else { self.cont(s.body) };
            let in_macro =
                self.in_kind(c, BK::Macro).is_some() || self.in_kind(c, BK::Func).is_some();
            let mut prefix = "";
            let mut home = c;
            if dst == Dialect::Acme {
                let label = matches!(s.kind, SK::Label);
                if in_macro || (self.bodies[c].kind == BK::Loop && label) {
                    prefix = ".";
                } else {
                    home = 0;
                    if s.anon.is_some() {
                        prefix = ".";
                    }
                }
            }
            if cheap.contains(&i) {
                self.syms[i].out =
                    format!("{}{}", if dst == Dialect::Tass { "_" } else { "@" }, base);
                continue;
            }
            if s.kind == SK::Param && dst == Dialect::Tass && self.bodies[c].kind == BK::Macro {
                self.syms[i].out = format!("\\{}", base);
                continue;
            }
            if reserved(dst, &base) {
                if dst == Dialect::Kick
                    && matches!(s.kind, SK::Const)
                    && s.defs == 1
                    && s.expr.as_ref().and_then(|e| self.eval(e))
                        == lower_builtin(&base).map(|v| v as f64)
                    && lower_builtin(&base).is_some()
                {
                    self.syms[i].builtin = true;
                    self.syms[i].out = base;
                    continue;
                }
                base.push('_');
            }
            let local_name = is_local_name(s) && s.anon.is_none();
            if local_name
                && home == 0
                && bases.get(&base).copied().unwrap_or(0) > 1
                && !s.region.is_empty()
            {
                base = format!("{}_{}", sanitize(dst, &s.region), base);
            }
            // a loop variable may share its name with other loops, not with an outer one
            if s.kind == SK::LoopVar && home == 0 {
                let clash = self.syms.iter().enumerate().any(|(j, o)| {
                    j != i
                        && !o.out.is_empty()
                        && o.out == base
                        && (o.kind != SK::LoopVar
                            || self.inside(o.body, s.body)
                            || self.inside(s.body, o.body))
                });
                if !clash {
                    pool.insert(base.clone());
                    self.syms[i].out = format!("{}{}", prefix, base);
                    continue;
                }
            }
            let shadow_ok = self.src != Dialect::Acme && dst != Dialect::Acme;
            let set = if home == 0 { None } else { Some(home) };
            let mut n = 1;
            let mut name = base.clone();
            loop {
                let used = match set {
                    None => pool.contains(&name),
                    Some(h) => {
                        local.get(&h).is_some_and(|l| l.contains(&name))
                            || (!shadow_ok && prefix.is_empty() && pool.contains(&name))
                    }
                };
                if !used {
                    break;
                }
                n += 1;
                name = format!("{}_{}", base, n);
            }
            match set {
                None => pool.insert(name.clone()),
                Some(h) => local.entry(h).or_default().insert(name.clone()),
            };
            self.syms[i].out = format!("{}{}", prefix, name);
        }
    }

    /// 64tass: a label inside a macro is reached through the label of the call.
    /// Finds the only call whose arguments switch the definition on.
    fn name_call(&mut self, i: Id, body: usize) -> bool {
        let Some(m) = self
            .syms
            .iter()
            .position(|s| s.kind == SK::Macro && s.inner == Some(body))
        else {
            return false;
        };
        let calls: Vec<_> = self.calls.iter().filter(|c| c.0 == m).cloned().collect();
        if self.dst != Dialect::Tass || calls.len() < 2 {
            return false;
        }
        let params = self.param_ids(body);
        let hits: Vec<_> = calls
            .iter()
            .filter(|c| {
                let env: HashMap<Id, f64> = params
                    .iter()
                    .zip(&c.1)
                    .filter_map(|(p, a)| self.eval(a).map(|v| (*p, v)))
                    .collect();
                self.syms[i]
                    .conds
                    .iter()
                    .all(|(e, want)| self.eval_in(e, &env, 0).is_none_or(|v| (v != 0.0) == *want))
            })
            .collect();
        if hits.len() != 1 {
            return false;
        }
        if let Some(l) = hits[0].4 {
            self.syms[i].via = Some(Via::Sym(l));
            return true;
        }
        let key = (hits[0].2, hits[0].3);
        let base = sanitize(
            self.dst,
            self.syms[m]
                .name
                .trim_start_matches('+')
                .split('/')
                .next()
                .unwrap_or(""),
        );
        let name = self
            .call_names
            .entry(key)
            .or_insert_with(|| format!("{}_{}", base, key.1))
            .clone();
        self.syms[i].via = Some(Via::New(name));
        true
    }

    /// Local labels that can stay `_name` (64tass) or `@name` (ACME needs no
    /// special treatment, there they become normal names).
    fn cheap_labels(&self) -> HashSet<Id> {
        if !matches!(
            (self.src, self.dst),
            (Dialect::Acme, Dialect::Tass) | (Dialect::Tass, Dialect::Acme)
        ) {
            return HashSet::new();
        }
        let ok = |s: &Sym| {
            s.kind == SK::Label
                && self.cont(s.body) == 0
                && self.in_kind(s.body, BK::Macro).is_none()
                && s.defs == 1
        };
        let mut cand: HashSet<Id> = (0..self.syms.len())
            .filter(|&i| {
                let s = &self.syms[i];
                ok(s)
                    && (s.name.starts_with('.')
                        || s.name.starts_with('_') && self.src == Dialect::Tass
                        || s.name.starts_with('@')
                        || s.anon.as_ref().is_some_and(|a| a.named))
            })
            .collect();
        loop {
            // global labels end the range of local ones
            let mut g: Vec<usize> = self
                .syms
                .iter()
                .enumerate()
                .filter(|(i, s)| {
                    s.kind == SK::Label
                        && !cand.contains(i)
                        && s.anon.as_ref().is_none_or(|a| a.named)
                        && self.in_kind(s.body, BK::Macro).is_none()
                })
                .map(|(_, s)| s.order)
                .collect();
            g.sort();
            let region = |o: usize| g.partition_point(|x| *x <= o);
            let mut bad = vec![];
            let mut seen: HashSet<(usize, String)> = HashSet::new();
            let mut list: Vec<Id> = cand.iter().copied().collect();
            list.sort();
            for i in list {
                let s = &self.syms[i];
                let r = region(s.order);
                let n = if s.anon.is_some() {
                    format!("#{}", i)
                } else {
                    self.plain(&s.name)
                };
                if s.refs
                    .iter()
                    .any(|x| region(x.0) != r || self.in_kind(x.1, BK::Macro).is_some())
                    || !seen.insert((r, n))
                {
                    bad.push(i);
                }
            }
            if bad.is_empty() {
                return cand;
            }
            for b in bad {
                cand.remove(&b);
            }
        }
    }

    /// Direction and count of an anonymous reference in the target.
    fn distance(&self, i: Id, o: usize) -> (bool, usize) {
        let s = &self.syms[i];
        let fwd = s.order > o;
        if self.dst == Dialect::Acme {
            return (fwd, s.anon.as_ref().unwrap().level);
        }
        let c = self.cont(s.body);
        let n = self
            .anons
            .iter()
            .filter(|&&j| {
                let t = &self.syms[j];
                let a = t.anon.as_ref().unwrap();
                !a.named
                    && self.cont(t.body) == c
                    && (if fwd {
                        t.order > o && t.order <= s.order
                    } else {
                        t.order <= o && t.order >= s.order
                    })
                    && (self.dst == Dialect::Kick || (if fwd { a.plus } else { a.minus }))
            })
            .count();
        (fwd, n.max(1))
    }

    fn anon_named(&mut self) {
        let list = self.anons.clone();
        for &i in &list {
            let s = &self.syms[i];
            let c = self.cont(s.body);
            let back = s.refs.iter().any(|r| r.0 >= s.order);
            let fwd = s.refs.iter().any(|r| r.0 < s.order);
            let cross = s.refs.iter().any(|r| self.cont(r.1) != c);
            let two_way = back && fwd && self.dst != Dialect::Kick;
            let user_name = s
                .anon
                .as_ref()
                .unwrap()
                .name
                .starts_with(|c: char| c.is_alphabetic() || c == '_');
            let a = self.syms[i].anon.as_mut().unwrap();
            a.named = cross || two_way || user_name;
            if back || fwd {
                a.plus = fwd;
                a.minus = back;
            } else if a.plus && a.minus {
                a.plus = false;
            }
        }
        if self.dst == Dialect::Acme {
            // ACME: "-" finds the nearest "-", "--" the nearest "--"
            for level in 1..=9 {
                loop {
                    let mut changed = false;
                    for &i in &list {
                        let s = &self.syms[i];
                        let a = s.anon.as_ref().unwrap();
                        if a.named || a.level != level {
                            continue;
                        }
                        let c = self.cont(s.body);
                        let bad = s.refs.iter().any(|r| {
                            list.iter().any(|&j| {
                                let t = &self.syms[j];
                                let b = t.anon.as_ref().unwrap();
                                j != i
                                    && !b.named
                                    && b.level == level
                                    && self.cont(t.body) == c
                                    && b.plus == a.plus
                                    && (if a.plus {
                                        t.order > r.0 && t.order < s.order
                                    } else {
                                        t.order <= r.0 && t.order > s.order
                                    })
                            })
                        });
                        if bad {
                            let a = self.syms[i].anon.as_mut().unwrap();
                            if level >= 9 {
                                a.named = true;
                            } else {
                                a.level += 1;
                            }
                            changed = true;
                        }
                    }
                    if !changed {
                        break;
                    }
                }
            }
            return;
        }
        loop {
            let far: Vec<Id> = list
                .iter()
                .copied()
                .filter(|&i| {
                    let s = &self.syms[i];
                    !s.anon.as_ref().unwrap().named
                        && self.in_kind(s.body, BK::Loop).is_none()
                        && s.refs.iter().any(|r| self.distance(i, r.0).1 > 3)
                })
                .collect();
            if far.is_empty() {
                break;
            }
            for i in far {
                self.syms[i].anon.as_mut().unwrap().named = true;
            }
        }
    }
}

fn s_kind_var(k: SK) -> bool {
    k == SK::Var
}

fn has_defined(e: &Expr) -> bool {
    let mut r = false;
    e.walk(&mut |x| r |= matches!(x, Expr::Call(f, _) if f == "defined"));
    r
}
